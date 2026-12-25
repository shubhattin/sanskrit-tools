//! Vercel AI Gateway: the endpoints, who we call them as, and what a call cost.
//!
//! Both model callers go through it: the dictionary agent ([`crate::agent::gateway`], Responses
//! API) and the vidyut AI readings ([`crate::ai`], Chat Completions).
//!
//! Auth, first found wins:
//! 1. `AI_GATEWAY_API_KEY` (local dev, self-hosting);
//! 2. the request's `x-vercel-oidc-token` header, which Vercel adds to every function request in
//!    production and preview, so a deployment needs no key;
//! 3. `VERCEL_OIDC_TOKEN` (`vercel env pull` writes it to `.env.local`).

use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use serde_json::Value;
use std::convert::Infallible;
use std::sync::Arc;
use std::time::Duration;

pub const RESPONSES_URL: &str = "https://ai-gateway.vercel.sh/v1/responses";
pub const CHAT_COMPLETIONS_URL: &str = "https://ai-gateway.vercel.sh/v1/chat/completions";
/// `GET ?id=<generation id>`: what a call cost (`data.total_cost`).
pub const GENERATION_URL: &str = "https://ai-gateway.vercel.sh/v1/generation";
/// The per-request OIDC token Vercel adds on its functions.
pub const OIDC_HEADER: &str = "x-vercel-oidc-token";

/// How long one generation (cost) lookup may take.
const LOOKUP_TIMEOUT: Duration = Duration::from_secs(3);
/// Waits before each try: the generation can take a moment to be recorded.
const LOOKUP_TRIES: [Duration; 3] = [
  Duration::ZERO,
  Duration::from_millis(500),
  Duration::from_millis(1500),
];

/// The bearer token for this request's gateway calls; none when nothing is configured.
#[derive(Clone, Default)]
pub struct GatewayAuth(Option<Arc<str>>);

impl std::fmt::Debug for GatewayAuth {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    let shown = if self.0.is_some() { "set" } else { "none" };
    f.debug_tuple("GatewayAuth").field(&shown).finish()
  }
}

fn non_empty(v: Option<&str>) -> Option<Arc<str>> {
  v.map(str::trim).filter(|v| !v.is_empty()).map(Arc::from)
}

impl GatewayAuth {
  /// The token in priority order (see the module docs).
  fn pick(api_key: Option<&str>, oidc_header: Option<&str>, oidc_env: Option<&str>) -> Self {
    GatewayAuth(
      non_empty(api_key)
        .or_else(|| non_empty(oidc_header))
        .or_else(|| non_empty(oidc_env)),
    )
  }

  /// From the environment and, if given, the request's OIDC header.
  pub fn resolve(oidc_header: Option<&str>) -> Self {
    let env = |name| std::env::var(name).ok();
    Self::pick(
      env("AI_GATEWAY_API_KEY").as_deref(),
      oidc_header,
      env("VERCEL_OIDC_TOKEN").as_deref(),
    )
  }

  pub fn token(&self) -> Option<&Arc<str>> {
    self.0.as_ref()
  }

  pub fn configured(&self) -> bool {
    self.0.is_some()
  }
}

impl<S: Send + Sync> FromRequestParts<S> for GatewayAuth {
  type Rejection = Infallible;

  async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
    let header = parts.headers.get(OIDC_HEADER).and_then(|v| v.to_str().ok());
    Ok(GatewayAuth::resolve(header))
  }
}

/// A JSON number, or a string holding one (some providers send costs as strings).
pub fn number(v: &Value) -> Option<f64> {
  match v {
    Value::Number(n) => n.as_f64(),
    Value::String(s) => s.trim().parse().ok(),
    _ => None,
  }
  .filter(|n: &f64| n.is_finite() && *n >= 0.0)
}

/// USD a response says it cost: the gateway's own metadata (`provider_metadata.gateway`), else
/// `usage.cost`.
pub fn inline_cost(metadata: &Value, usage: &Value) -> Option<f64> {
  number(&metadata["gatewayCost"])
    .or_else(|| number(&metadata["cost"]))
    .or_else(|| number(&usage["cost"]))
}

/// USD the gateway charged for generation `id`; `None` when it cannot say in time.
pub async fn generation_cost(http: &reqwest::Client, token: &str, id: &str) -> Option<f64> {
  for wait in LOOKUP_TRIES {
    tokio::time::sleep(wait).await;
    let sent = http
      .get(GENERATION_URL)
      .query(&[("id", id)])
      .bearer_auth(token)
      .timeout(LOOKUP_TIMEOUT)
      .send()
      .await;
    let Ok(resp) = sent else { continue };
    if !resp.status().is_success() {
      continue;
    }
    let Ok(body) = resp.json::<Value>().await else {
      continue;
    };
    let data = &body["data"];
    if let Some(cost) = number(&data["total_cost"]).or_else(|| number(&data["gateway_cost"])) {
      return Some(cost);
    }
  }
  None
}

#[cfg(test)]
mod tests {
  use super::*;
  use serde_json::json;

  #[test]
  fn picks_the_token_in_order() {
    let token = |a: &GatewayAuth| a.token().map(|t| t.to_string());
    let some = |s: &str| Some(s.to_string());
    assert_eq!(
      token(&GatewayAuth::pick(Some("key"), Some("hdr"), Some("env"))),
      some("key")
    );
    assert_eq!(
      token(&GatewayAuth::pick(Some("  "), Some("hdr"), Some("env"))),
      some("hdr")
    );
    assert_eq!(
      token(&GatewayAuth::pick(None, Some(""), Some(" env "))),
      some("env")
    );
    assert!(!GatewayAuth::pick(None, None, Some("")).configured());
    assert_eq!(
      format!("{:?}", GatewayAuth::pick(Some("secret"), None, None)),
      "GatewayAuth(\"set\")"
    );
  }

  #[test]
  fn reads_numbers_and_numeric_strings() {
    assert_eq!(number(&json!(0.5)), Some(0.5));
    assert_eq!(number(&json!("0.000068")), Some(0.000068));
    assert_eq!(number(&json!("n/a")), None);
    assert_eq!(number(&json!(-1)), None);
    assert_eq!(number(&Value::Null), None);
  }

  #[test]
  fn reads_the_cost_of_a_response() {
    let metadata = json!({ "cost": "0.002", "gatewayCost": "0.001" });
    let usage = json!({ "cost": 0.003 });
    assert_eq!(inline_cost(&metadata, &usage), Some(0.001));
    assert_eq!(
      inline_cost(&json!({ "cost": "0.002" }), &usage),
      Some(0.002)
    );
    assert_eq!(inline_cost(&Value::Null, &usage), Some(0.003));
    assert_eq!(inline_cost(&Value::Null, &Value::Null), None);
  }
}
