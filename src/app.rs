//! App initialisation + router composition.
//!
//! - `/api/*`: read-only JSON API ([`crate::routes`], contract in `docs/api.md`), plus the
//!   dictionary agent under `/api/agent/*` (`docs/agent.md`) and the saved Cheda texts under
//!   `/api/vidyut/texts` (both admin-only via [`crate::auth::require_admin`]), and the AI readings
//!   under `/api/vidyut/ai/*` (signed-in users, [`crate::auth::require_user`]).
//! - `/api/mcp`: the same dictionaries and grammar as an MCP server ([`crate::mcp`]), for programs
//!   with an API key ([`crate::auth::require_api_key`]).
//! - Everything else: the built frontend from `STATIC_DIR` (SPA fallback to
//!   its shell HTML) when set; otherwise 404. In dev Vite serves the frontend
//!   and proxies `/api` here.

use crate::auth::ApiKeyGate;
use crate::state::AppState;
use axum::Router;
use axum::http::{StatusCode, Uri};
use axum::middleware;
use axum::response::IntoResponse;
use sea_orm::{ConnectOptions, Database};
use std::time::Duration;
use tower_http::compression::CompressionLayer;
use tower_http::services::{ServeDir, ServeFile};
use utoipa::OpenApi;
use utoipa_axum::router::OpenApiRouter;

pub async fn init_state() -> Result<AppState, String> {
  let _ = dotenvy::from_filename(".env.local");
  let _ = dotenvy::dotenv();
  let database_url = std::env::var("PG_DATABASE_URL")
    .map_err(|_| "PG_DATABASE_URL must be set: missing environment variable".to_string())?;
  // Production goes through PgBouncer (pooler port 6432), which multiplexes
  // server connections, so per-instance pools can be generous: parallel
  // handler queries each hold a connection. Direct connections (local dev,
  // import) use the same default; override with DB_MAX_CONNECTIONS.
  let max_connections = std::env::var("DB_MAX_CONNECTIONS")
    .ok()
    .and_then(|v| v.parse().ok())
    .unwrap_or(10);
  let mut opts = ConnectOptions::new(crate::db_url::normalize(&database_url));
  opts
    .max_connections(max_connections)
    .acquire_timeout(Duration::from_secs(10))
    .sqlx_logging(false);
  if let Some(schema) = std::env::var("DATABASE_SCHEMA")
    .ok()
    .filter(|s| !s.trim().is_empty())
  {
    opts.set_schema_search_path(schema);
  }
  let db = Database::connect(opts)
    .await
    .map_err(|e| format!("failed to connect to database: {e}"))?;
  // Better Auth server origin: the Rust API forwards the request cookie to its
  // `get-session`, and the frontend's auth client talks to it directly. The
  // same name the frontend reads (`VITE_BETTER_AUTH_URL`); `tsc-links` calls it
  // `PUBLIC_BETTER_AUTH_URL`, which still works here as a fallback.
  let better_auth_url = [
    "VITE_BETTER_AUTH_URL",
    "PUBLIC_BETTER_AUTH_URL",
    "BETTER_AUTH_URL",
  ]
  .iter()
  .filter_map(|k| std::env::var(k).ok())
  .map(|v| v.trim().trim_end_matches('/').to_string())
  .find(|v| !v.is_empty())
  .ok_or("VITE_BETTER_AUTH_URL must be set: missing environment variable".to_string())?;
  if !better_auth_url.starts_with("http://") && !better_auth_url.starts_with("https://") {
    return Err("VITE_BETTER_AUTH_URL must be set: expected an http(s) URL".to_string());
  }
  // Optional: only the routes behind an API key (`/api/mcp`) need it.
  let internal_api_verify_secret = std::env::var("INTERNAL_API_VERIFY_SECRET")
    .ok()
    .map(|v| v.trim().to_string())
    .filter(|v| !v.is_empty());
  let http = reqwest::Client::builder()
    .timeout(Duration::from_secs(10))
    .build()
    .map_err(|e| format!("failed to build HTTP client: {e}"))?;
  // Caches the 29-row dictionary list (refreshed with a TTL on read).
  AppState::new(db, http, better_auth_url, internal_api_verify_secret)
    .await
    .map_err(|e| format!("failed to load dictionaries: {e}"))
}

async fn api_not_found(uri: Uri) -> impl IntoResponse {
  (
    StatusCode::NOT_FOUND,
    axum::Json(serde_json::json!({ "error": format!("Not found: {}", uri.path()) })),
  )
}

/// Every documented route, for the OpenAPI document only: it has no auth layers. [`router`] serves
/// the same routes with them.
pub fn openapi_router() -> OpenApiRouter<AppState> {
  OpenApiRouter::with_openapi(crate::openapi::ApiDoc::openapi())
    .merge(crate::routes::openapi_router())
    .merge(crate::routes::user_openapi_router())
    .merge(crate::routes::cheda_texts::openapi_router())
}

pub fn router(state: AppState) -> Router {
  let api: Router<AppState> = crate::routes::openapi_router().into();
  // Paid model calls: any signed-in user.
  let vidyut_ai = Router::from(crate::routes::user_openapi_router()).route_layer(
    middleware::from_fn_with_state(state.clone(), crate::auth::require_user),
  );
  // The agent searches paid chat models on every turn: admin-only, like tsc-links. So is the store
  // of texts read in Cheda.
  let admin = crate::routes::agent::router()
    .merge(Router::from(crate::routes::cheda_texts::openapi_router()))
    .route_layer(middleware::from_fn_with_state(
      state.clone(),
      crate::auth::require_admin,
    ));
  // For AI clients elsewhere: an API key with the permission `dict: ["mcp"]`.
  let mcp = crate::mcp::router(&state).route_layer(middleware::from_fn_with_state(
    ApiKeyGate::new(&state, "dict", "mcp"),
    crate::auth::require_api_key,
  ));
  let api = api
    .merge(vidyut_ai)
    .merge(admin)
    .merge(mcp)
    .route("/api/{*rest}", axum::routing::any(api_not_found))
    .with_state(state);
  let app = match std::env::var("STATIC_DIR").ok().filter(|s| !s.is_empty()) {
    Some(dir) => {
      let shell = ["_shell.html", "index.html"]
        .iter()
        .map(|f| std::path::Path::new(&dir).join(f))
        .find(|p| p.exists())
        .unwrap_or_else(|| std::path::Path::new(&dir).join("index.html"));
      api.fallback_service(ServeDir::new(&dir).fallback(ServeFile::new(shell)))
    }
    None => api,
  };
  app.layer(CompressionLayer::new())
}

#[cfg(test)]
mod tests {
  use super::*;

  /// The routes that need an account are documented, but not among those served without one.
  #[test]
  fn account_routes_are_not_public() {
    let guarded = |p: &str| {
      p.starts_with("/api/vidyut/ai/")
        || p == "/api/vidyut/texts"
        || p.starts_with("/api/vidyut/texts/")
    };
    let (_, all) = openapi_router().split_for_parts();
    let (_, public) = crate::routes::openapi_router().split_for_parts();
    // meter, join, cheda, translate, outline; texts, texts/{id}.
    assert_eq!(all.paths.paths.keys().filter(|p| guarded(p)).count(), 7);
    assert_eq!(public.paths.paths.keys().filter(|p| guarded(p)).count(), 0);
    assert_eq!(all.paths.paths.len(), public.paths.paths.len() + 7);
  }

  /// `/api/mcp` answers nobody without an API key, whatever the method, and is not a documented
  /// (public) route.
  #[tokio::test]
  async fn mcp_needs_an_api_key() {
    use axum::body::Body;
    use axum::http::Request;
    use tower::ServiceExt;
    let app = router(AppState::offline("http://127.0.0.1:1", Some("s3cret")));
    for method in ["POST", "GET", "DELETE"] {
      let req = Request::builder()
        .method(method)
        .uri("/api/mcp")
        // A signed-in browser is not enough.
        .header("cookie", "better-auth.session_token=x")
        .header("content-type", "application/json")
        .header("accept", "application/json, text/event-stream")
        .body(Body::from(
          r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#,
        ))
        .unwrap();
      let status = app.clone().oneshot(req).await.unwrap().status();
      assert_eq!(status, StatusCode::UNAUTHORIZED, "{method}");
    }
    let (_, all) = openapi_router().split_for_parts();
    assert!(!all.paths.paths.contains_key("/api/mcp"));
    assert!(all.paths.paths.contains_key("/api/words/find"));
  }
}
