//! Better Auth-backed caller identity (agent and vidyut AI endpoints; everything else
//! is public).
//!
//! Same pattern as `tsc-links` (`src/auth.rs` there): forward the browser's
//! `Cookie` header to `${BETTER_AUTH_URL}/api/auth/get-session` (the tsc-users
//! auth server) and read the session it returns. The cookie reaches us because
//! the app is served on a subdomain of the auth cookie domain
//! (`crossSubdomainCookies`), or on `localhost` in dev.
//!
//! Two route layers, which both reject signed-out callers (401), block
//! cross-site writes, and insert [`AuthUser`] into request extensions so
//! handlers just take `auth: AuthUser`:
//! - [`require_user`]: anyone signed in (`/api/vidyut/ai/*`).
//! - [`require_admin`]: only admins, others get 403 (`/api/agent/*`, `/api/vidyut/texts/*`).
//!
//! And one for programs, which have an API key of tsc-users instead of a cookie: [`require_api_key`]
//! (`/api/mcp`), with the permissions the route asks of the key ([`ApiKeyGate`]).

use crate::routes::ApiError;
use crate::state::AppState;
use axum::extract::{FromRequestParts, Request, State};
use axum::http::request::Parts;
use axum::http::{HeaderMap, Method, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};
use std::ops::Deref;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// `user` part of the Better Auth `get-session` response (admin plugin adds `role`).
#[derive(Debug, Deserialize)]
struct SessionUser {
  id: String,
  email: Option<String>,
  role: Option<String>,
}

/// Better Auth `get-session` body; the endpoint returns JSON `null` when signed out.
#[derive(Debug, Deserialize)]
struct SessionResponse {
  user: SessionUser,
}

/// Authenticated user (one allocation per request, cheap `Arc` clone).
#[derive(Clone, Debug)]
pub struct AuthUserInner {
  /// Better Auth user id.
  pub user_id: String,
  pub email: Option<String>,
  /// Has the admin role.
  pub admin: bool,
  /// True when authenticated via an API key rather than a browser session cookie.
  pub via_api_key: bool,
}

/// Extractor for the authenticated user, inserted by the layers here.
#[derive(Clone, Debug)]
pub struct AuthUser(pub Arc<AuthUserInner>);

impl Deref for AuthUser {
  type Target = AuthUserInner;

  fn deref(&self) -> &Self::Target {
    &self.0
  }
}

impl<S> FromRequestParts<S> for AuthUser
where
  S: Send + Sync,
{
  type Rejection = Response;

  async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
    // Absence means the route is not wrapped in an auth layer (mis-wired).
    parts
      .extensions
      .get::<AuthUser>()
      .cloned()
      .ok_or_else(|| ApiError(StatusCode::UNAUTHORIZED, "not authenticated".into()).into_response())
  }
}

/// Better Auth's admin plugin stores roles as a comma-separated string.
fn has_admin_role(role: Option<&str>) -> bool {
  role.is_some_and(|r| r.split(',').any(|r| r.trim() == "admin"))
}

/// Cookie auth means the browser attaches credentials to cross-site requests
/// too (auth cookies are `SameSite=None`). Writes must come from our own page:
/// browsers send `Sec-Fetch-Site` on every fetch, so anything other than
/// `same-origin` on a mutating method is refused.
fn is_cross_site_write(method: &Method, headers: &HeaderMap) -> bool {
  if matches!(*method, Method::GET | Method::HEAD | Method::OPTIONS) {
    return false;
  }
  headers
    .get("sec-fetch-site")
    .and_then(|v| v.to_str().ok())
    .is_some_and(|site| site != "same-origin" && site != "none")
}

/// Look up the Better Auth session for a raw `Cookie` header.
async fn get_session_from_cookie(
  state: &AppState,
  cookie: &str,
) -> Result<Option<SessionUser>, reqwest::Error> {
  let res = state
    .http
    .get(format!("{}/api/auth/get-session", state.better_auth_url))
    .header(header::COOKIE, cookie)
    .send()
    .await?
    .error_for_status()?;
  let body = res.json::<Option<SessionResponse>>().await?;
  Ok(body.map(|s| s.user))
}

/// The signed-in user behind a request, or the response that refuses it.
async fn authenticate(
  state: &AppState,
  method: &Method,
  headers: &HeaderMap,
) -> Result<SessionUser, ApiError> {
  if is_cross_site_write(method, headers) {
    return Err(ApiError(
      StatusCode::FORBIDDEN,
      "cross-site request refused".into(),
    ));
  }
  let not_authenticated = || ApiError(StatusCode::UNAUTHORIZED, "not authenticated".into());
  let cookie = headers
    .get(header::COOKIE)
    .and_then(|v| v.to_str().ok())
    .filter(|v| !v.is_empty())
    .ok_or_else(not_authenticated)?;
  match get_session_from_cookie(state, cookie).await {
    Ok(user) => user.ok_or_else(not_authenticated),
    Err(e) => {
      eprintln!("better auth get-session failed: {e}");
      Err(ApiError(
        StatusCode::BAD_GATEWAY,
        "auth service unavailable".into(),
      ))
    }
  }
}

impl SessionUser {
  fn into_auth_user(self, via_api_key: bool) -> AuthUser {
    AuthUser(Arc::new(AuthUserInner {
      admin: has_admin_role(self.role.as_deref()),
      user_id: self.id,
      email: self.email,
      via_api_key,
    }))
  }
}

async fn run_as(user: AuthUser, mut req: Request, next: Next) -> Response {
  req.extensions_mut().insert(user);
  next.run(req).await
}

/// Route layer: any signed-in user, by the Better Auth session cookie.
pub async fn require_user(State(state): State<AppState>, req: Request, next: Next) -> Response {
  match authenticate(&state, req.method(), req.headers()).await {
    Ok(user) => run_as(user.into_auth_user(false), req, next).await,
    Err(e) => e.into_response(),
  }
}

/// Route layer: admin-only access via the Better Auth session cookie.
pub async fn require_admin(State(state): State<AppState>, req: Request, next: Next) -> Response {
  match authenticate(&state, req.method(), req.headers()).await {
    Ok(user) if has_admin_role(user.role.as_deref()) => {
      run_as(user.into_auth_user(false), req, next).await
    }
    Ok(_) => ApiError(StatusCode::FORBIDDEN, "admin access required".into()).into_response(),
    Err(e) => e.into_response(),
  }
}

// --- API keys ------------------------------------------------------------------------------------

/// How long a verified key is trusted without asking again: a revoked key works at most this long.
const API_KEY_TTL: Duration = Duration::from_secs(60);
const API_KEY_CACHE_MAX: usize = 1024;
/// Per-instance local limit while a key is served from cache (matches tsc-users' 300/min default).
const API_KEY_LOCAL_LIMIT: u32 = 300;

/// SHA-256 of a key and the permissions it was verified for; the key itself is not kept.
type ApiKeyHash = [u8; 32];

struct CachedApiKey {
  at: Instant,
  user: AuthUser,
  hits: u32,
}

enum CacheHit {
  Allowed(AuthUser),
  RateLimited,
}

/// Keys that were found valid lately. Refusals are not kept: a new key, or one whose rate limit has
/// passed, works at once.
#[derive(Default)]
pub struct ApiKeyCache(HashMap<ApiKeyHash, CachedApiKey>);

impl ApiKeyCache {
  fn take(&mut self, hash: &ApiKeyHash, now: Instant) -> Option<CacheHit> {
    let entry = self.0.get_mut(hash)?;
    if now.duration_since(entry.at) >= API_KEY_TTL {
      self.0.remove(hash);
      return None;
    }
    if entry.hits >= API_KEY_LOCAL_LIMIT {
      return Some(CacheHit::RateLimited);
    }
    entry.hits += 1;
    Some(CacheHit::Allowed(entry.user.clone()))
  }

  fn insert(&mut self, hash: ApiKeyHash, user: AuthUser, now: Instant) {
    if self.0.len() >= API_KEY_CACHE_MAX && !self.0.contains_key(&hash) {
      self
        .0
        .retain(|_, entry| now.duration_since(entry.at) < API_KEY_TTL);
      if self.0.len() >= API_KEY_CACHE_MAX {
        let oldest = self.0.iter().min_by_key(|(_, entry)| entry.at);
        if let Some(oldest) = oldest.map(|(h, _)| *h) {
          self.0.remove(&oldest);
        }
      }
    }
    self.0.insert(
      hash,
      CachedApiKey {
        at: now,
        user,
        hits: 1,
      },
    );
  }
}

/// Resource → actions (`{ "dict": ["mcp"] }`), as Better Auth's API-key plugin has them. Sorted, so
/// that equal permissions are equal JSON.
pub type Permissions = BTreeMap<String, Vec<String>>;

/// State of [`require_api_key`]: what a route asks of the key. To put a router behind it:
/// `.route_layer(from_fn_with_state(ApiKeyGate::new(&state, "dict", "mcp"), require_api_key))`.
#[derive(Clone)]
pub struct ApiKeyGate {
  state: AppState,
  permissions: Arc<Permissions>,
}

impl ApiKeyGate {
  pub fn new(state: &AppState, resource: &str, action: &str) -> Self {
    ApiKeyGate {
      state: state.clone(),
      permissions: Arc::new([(resource.to_string(), vec![action.to_string()])].into()),
    }
  }

  fn hash(&self, key: &str) -> ApiKeyHash {
    let permissions = serde_json::to_vec(&*self.permissions).unwrap_or_default();
    let mut h = Sha256::new();
    // The length keeps the two parts apart.
    h.update((key.len() as u64).to_le_bytes());
    h.update(key);
    h.update(permissions);
    h.finalize().into()
  }
}

#[derive(Serialize)]
struct VerifyRequest<'a> {
  key: &'a str,
  permissions: &'a Permissions,
}

/// Body of a 200 from tsc-users' `/api/api-key/verify`.
#[derive(Deserialize)]
struct VerifyResponse {
  valid: bool,
  user: Option<SessionUser>,
  code: Option<String>,
  message: Option<String>,
}

/// `Authorization: Bearer <key>`, else `X-API-Key: <key>`.
fn presented_key(headers: &HeaderMap) -> Option<&str> {
  let value = |name: &str| headers.get(name).and_then(|v| v.to_str().ok());
  let bearer = value("authorization").and_then(|v| {
    let (scheme, key) = v.trim().split_once(' ')?;
    scheme.eq_ignore_ascii_case("bearer").then_some(key.trim())
  });
  bearer
    .filter(|k| !k.is_empty())
    .or_else(|| value("x-api-key").map(str::trim))
    .filter(|k| !k.is_empty())
}

fn refused(code: Option<&str>, message: Option<String>) -> ApiError {
  let (status, default) = match code {
    Some("RATE_LIMITED") => (StatusCode::TOO_MANY_REQUESTS, "api key rate limit exceeded"),
    Some("INSUFFICIENT_PERMISSIONS") => (
      StatusCode::FORBIDDEN,
      "api key lacks the required permission",
    ),
    _ => (StatusCode::UNAUTHORIZED, "invalid api key"),
  };
  let message = message.filter(|m| !m.trim().is_empty());
  ApiError(status, message.unwrap_or_else(|| default.into()))
}

/// Asks tsc-users whether the key is valid and has the permissions.
async fn verify_api_key(gate: &ApiKeyGate, secret: &str, key: &str) -> Result<AuthUser, ApiError> {
  let unavailable = |e: String| {
    eprintln!("api key verification failed: {e}");
    ApiError(StatusCode::BAD_GATEWAY, "auth service unavailable".into())
  };
  let res = gate
    .state
    .http
    .post(format!("{}/api/api-key/verify", gate.state.better_auth_url))
    .header("X-Internal-Secret", secret)
    .json(&VerifyRequest {
      key,
      permissions: &gate.permissions,
    })
    .send()
    .await
    .map_err(|e| unavailable(e.to_string()))?;
  match res.status() {
    StatusCode::OK => {}
    StatusCode::SERVICE_UNAVAILABLE => {
      let body = res.json::<VerifyResponse>().await.ok();
      if body.as_ref().and_then(|b| b.code.as_deref()) == Some("NOT_CONFIGURED") {
        eprintln!("api key verification failed: tsc-users has no INTERNAL_API_VERIFY_SECRET");
        return Err(ApiError(
          StatusCode::SERVICE_UNAVAILABLE,
          "auth service not configured".into(),
        ));
      }
      return Err(unavailable("status 503".into()));
    }
    // 401: our secret is not the one tsc-users has. Not the caller's fault.
    status => return Err(unavailable(format!("status {status}"))),
  }
  let body: VerifyResponse = res.json().await.map_err(|e| unavailable(e.to_string()))?;
  if !body.valid {
    return Err(refused(body.code.as_deref(), body.message));
  }
  let user = body
    .user
    .ok_or_else(|| unavailable("a valid key without a user".into()))?;
  Ok(user.into_auth_user(true))
}

async fn authenticate_key(gate: &ApiKeyGate, headers: &HeaderMap) -> Result<AuthUser, ApiError> {
  let key = presented_key(headers)
    .ok_or_else(|| ApiError(StatusCode::UNAUTHORIZED, "api key required".into()))?;
  let Some(secret) = gate.state.internal_api_verify_secret.as_deref() else {
    return Err(ApiError(
      StatusCode::SERVICE_UNAVAILABLE,
      "api key verification not configured".into(),
    ));
  };
  let hash = gate.hash(key);
  let now = Instant::now();
  if let Some(hit) = gate.state.api_keys.write().await.take(&hash, now) {
    return match hit {
      CacheHit::Allowed(user) => Ok(user),
      CacheHit::RateLimited => Err(ApiError(
        StatusCode::TOO_MANY_REQUESTS,
        "api key rate limit exceeded".into(),
      )),
    };
  }
  let user = verify_api_key(gate, secret, key).await?;
  let mut cache = gate.state.api_keys.write().await;
  cache.insert(hash, user.clone(), Instant::now());
  Ok(user)
}

/// Route layer: an API key of tsc-users with the gate's permissions. Its owner is the [`AuthUser`].
/// No cookie is read, so there is no cross-site check: a page cannot make a browser send the key.
pub async fn require_api_key(State(gate): State<ApiKeyGate>, req: Request, next: Next) -> Response {
  match authenticate_key(&gate, req.headers()).await {
    Ok(user) => run_as(user, req, next).await,
    Err(e) => {
      let unauthorized = e.0 == StatusCode::UNAUTHORIZED;
      let mut res = e.into_response();
      if unauthorized {
        res
          .headers_mut()
          .insert(header::WWW_AUTHENTICATE, "Bearer".parse().unwrap());
      }
      res
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn admin_role_parsing() {
    assert!(has_admin_role(Some("admin")));
    assert!(has_admin_role(Some("user, admin")));
    assert!(!has_admin_role(Some("user")));
    assert!(!has_admin_role(Some("administrator")));
    assert!(!has_admin_role(None));
  }

  #[test]
  fn cross_site_writes_are_refused() {
    let mut headers = HeaderMap::new();
    assert!(!is_cross_site_write(&Method::POST, &headers));
    headers.insert("sec-fetch-site", "same-origin".parse().unwrap());
    assert!(!is_cross_site_write(&Method::POST, &headers));
    headers.insert("sec-fetch-site", "cross-site".parse().unwrap());
    assert!(is_cross_site_write(&Method::DELETE, &headers));
    assert!(!is_cross_site_write(&Method::GET, &headers));
    headers.insert("sec-fetch-site", "same-site".parse().unwrap());
    assert!(is_cross_site_write(&Method::PATCH, &headers));
  }

  #[test]
  fn session_bodies() {
    // Signed out: JSON `null`. A user without the admin plugin's role is still a user.
    let parse = |s: &str| serde_json::from_str::<Option<SessionResponse>>(s).unwrap();
    assert!(parse("null").is_none());
    let user = parse(r#"{"session":{},"user":{"id":"u1","email":"a@example.com"}}"#)
      .unwrap()
      .user;
    assert_eq!(user.id, "u1");
    assert!(!has_admin_role(user.role.as_deref()));
  }

  fn headers(pairs: &[(&'static str, &str)]) -> HeaderMap {
    pairs
      .iter()
      .map(|(k, v)| (k.parse().unwrap(), v.parse().unwrap()))
      .collect::<HeaderMap>()
  }

  #[test]
  fn keys_in_headers() {
    let key = |pairs: &[(&'static str, &str)]| presented_key(&headers(pairs)).map(str::to_string);
    let k = Some("k1".to_string());
    assert_eq!(key(&[("authorization", "Bearer k1")]), k);
    assert_eq!(key(&[("authorization", "bearer  k1 ")]), k);
    assert_eq!(key(&[("x-api-key", "k1")]), k);
    assert_eq!(
      key(&[("authorization", "Bearer k1"), ("x-api-key", "k2")]),
      k
    );
    assert_eq!(key(&[("authorization", "Basic x"), ("x-api-key", "k1")]), k);
    assert_eq!(key(&[("authorization", "Bearer "), ("x-api-key", "k1")]), k);
    for none in [
      &[][..],
      &[("authorization", "Bearer ")],
      &[("x-api-key", " ")],
    ] {
      assert_eq!(key(none), None);
    }
  }

  fn user(id: &str) -> AuthUser {
    SessionUser {
      id: id.into(),
      email: None,
      role: None,
    }
    .into_auth_user(true)
  }

  #[test]
  fn cached_keys_expire_and_are_bounded() {
    let hash = |i: usize| {
      let mut h = [0u8; 32];
      h[..8].copy_from_slice(&i.to_le_bytes());
      h
    };
    let start = Instant::now();
    let mut cache = ApiKeyCache::default();
    cache.insert(hash(0), user("u0"), start);
    assert!(matches!(
      cache.take(&hash(0), start + API_KEY_TTL / 2),
      Some(CacheHit::Allowed(_))
    ));
    assert!(cache.take(&hash(0), start + API_KEY_TTL).is_none());
    // Local rate limit trips on the 301st hit in one TTL window.
    cache.insert(hash(77), user("u77"), start);
    for _ in 1..API_KEY_LOCAL_LIMIT {
      assert!(matches!(
        cache.take(&hash(77), start + Duration::from_secs(1)),
        Some(CacheHit::Allowed(_))
      ));
    }
    assert!(matches!(
      cache.take(&hash(77), start + Duration::from_secs(2)),
      Some(CacheHit::RateLimited)
    ));
    cache.0.remove(&hash(77));
    // Full of keys still valid: the oldest goes.
    cache.insert(hash(0), user("u0"), start);
    for i in 1..=API_KEY_CACHE_MAX {
      cache.insert(hash(i), user("u"), start + Duration::from_millis(i as u64));
    }
    assert_eq!(cache.0.len(), API_KEY_CACHE_MAX);
    assert!(!cache.0.contains_key(&hash(0)));
    assert!(cache.0.contains_key(&hash(1)));
    // Full of old ones: they all go.
    cache.insert(hash(9999), user("u"), start + API_KEY_TTL * 3);
    assert_eq!(cache.0.len(), 1);
  }

  /// A tsc-users that answers by the key's name, and counts what it is asked.
  async fn auth_server() -> (String, Arc<std::sync::Mutex<Vec<serde_json::Value>>>) {
    use axum::Json;
    use serde_json::{Value, json};
    let asked = Arc::new(std::sync::Mutex::new(Vec::new()));
    let log = asked.clone();
    let verify = move |headers: HeaderMap, Json(body): Json<Value>| {
      let log = log.clone();
      async move {
        let refuse = |code: &str| Json(json!({ "valid": false, "code": code, "message": code }));
        let key = body["key"].as_str().unwrap_or_default().to_string();
        log.lock().unwrap().push(body);
        if headers
          .get("x-internal-secret")
          .is_none_or(|v| v != "s3cret")
        {
          return (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "unauthorized" })),
          );
        }
        match key.as_str() {
          "good" => (
            StatusCode::OK,
            Json(json!({
              "valid": true,
              "user": { "id": "u1", "email": "a@example.com", "role": "admin" },
              "key": { "id": "k", "name": null, "prefix": "tsc_", "permissions": { "dict": ["mcp"] } },
            })),
          ),
          "limited" => (StatusCode::OK, refuse("RATE_LIMITED")),
          "weak" => (StatusCode::OK, refuse("INSUFFICIENT_PERMISSIONS")),
          "banned" => (StatusCode::OK, refuse("USER_BANNED")),
          "unset" => (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({ "valid": false, "code": "NOT_CONFIGURED", "message": "not configured" })),
          ),
          "outage" => (StatusCode::SERVICE_UNAVAILABLE, Json(json!({}))),
          "broken" => (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({}))),
          _ => (StatusCode::OK, refuse("INVALID_API_KEY")),
        }
      }
    };
    let app = axum::Router::new().route("/api/api-key/verify", axum::routing::post(verify));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (url, asked)
  }

  /// Status and `error` (or the body) of a request to a route behind the gate.
  async fn call(state: &AppState, action: &str, key: Option<&str>) -> (StatusCode, String) {
    use tower::ServiceExt;
    let whoami = |user: AuthUser| async move { format!("{} {}", user.user_id, user.admin) };
    let app: axum::Router = axum::Router::new()
      .route("/", axum::routing::get(whoami))
      .route_layer(axum::middleware::from_fn_with_state(
        ApiKeyGate::new(state, "dict", action),
        require_api_key,
      ));
    let mut req = Request::get("/");
    if let Some(key) = key {
      req = req.header("authorization", format!("Bearer {key}"));
    }
    let res = app
      .oneshot(req.body(axum::body::Body::empty()).unwrap())
      .await
      .unwrap();
    let status = res.status();
    let body = axum::body::to_bytes(res.into_body(), 10_000).await.unwrap();
    let text = String::from_utf8(body.to_vec()).unwrap();
    let error = serde_json::from_str::<serde_json::Value>(&text)
      .ok()
      .and_then(|v| Some(v["error"].as_str()?.to_string()));
    (status, error.unwrap_or(text))
  }

  #[tokio::test]
  async fn api_keys_are_verified_and_cached() {
    let (url, asked) = auth_server().await;
    let state = AppState::offline(&url, Some("s3cret"));
    let count = || asked.lock().unwrap().len();

    let missing = call(&state, "mcp", None).await;
    assert_eq!(
      missing,
      (StatusCode::UNAUTHORIZED, "api key required".into())
    );
    assert_eq!(count(), 0);

    for _ in 0..3 {
      let ok = call(&state, "mcp", Some("good")).await;
      assert_eq!(ok, (StatusCode::OK, "u1 true".into()));
    }
    assert_eq!(count(), 1);
    assert_eq!(
      asked.lock().unwrap()[0],
      serde_json::json!({ "key": "good", "permissions": { "dict": ["mcp"] } })
    );
    // What was verified for one permission is not for another.
    call(&state, "search", Some("good")).await;
    assert_eq!(count(), 2);

    for (key, status) in [
      ("limited", StatusCode::TOO_MANY_REQUESTS),
      ("weak", StatusCode::FORBIDDEN),
      ("banned", StatusCode::UNAUTHORIZED),
      ("nonsense", StatusCode::UNAUTHORIZED),
      ("unset", StatusCode::SERVICE_UNAVAILABLE),
      ("outage", StatusCode::BAD_GATEWAY),
      ("broken", StatusCode::BAD_GATEWAY),
    ] {
      let before = count();
      assert_eq!(call(&state, "mcp", Some(key)).await.0, status, "{key}");
      assert_eq!(call(&state, "mcp", Some(key)).await.0, status, "{key}");
      assert_eq!(count(), before + 2, "{key} must not be cached");
    }
  }

  #[tokio::test]
  async fn api_keys_need_a_working_auth_service() {
    let (url, _) = auth_server().await;
    let without = AppState::offline(&url, None);
    let got = call(&without, "mcp", Some("good")).await;
    assert_eq!(
      got,
      (
        StatusCode::SERVICE_UNAVAILABLE,
        "api key verification not configured".into()
      )
    );
    let unavailable = (StatusCode::BAD_GATEWAY, "auth service unavailable".into());
    let wrong = AppState::offline(&url, Some("wrong"));
    assert_eq!(call(&wrong, "mcp", Some("good")).await, unavailable);
    let down = AppState::offline("http://127.0.0.1:1", Some("s3cret"));
    assert_eq!(call(&down, "mcp", Some("good")).await, unavailable);
  }
}
