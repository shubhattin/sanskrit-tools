//! MCP server at `/api/mcp`: the dictionaries and grammar tools for AI clients elsewhere (Akshara,
//! Claude, Cursor …), behind an API key ([`crate::auth::require_api_key`]). Contract: `docs/api.md`.
//!
//! Read-only, and nothing paid: the agent's dictionary and vidyut tools
//! ([`crate::agent::tools::add_dictionary_tools`]), without its web search and poetry tools, plus the
//! word finder and the dictionary list.
//!
//! Stateless Streamable HTTP: each POST stands alone and is answered with one JSON body, no session
//! and no stream, so that any instance of a serverless function can take any request.

use crate::agent::tools::{ToolCtx, ToolSink, add_dictionary_tools, input_schema};
use crate::entities::enums::{DictKind, Lang};
use crate::routes;
use crate::routes::words::{FindWordsParams, FindWordsResponse, find_words};
use crate::state::AppState;
use axum::Router;
use futures_util::future::BoxFuture;
use rmcp::ServerHandler;
use rmcp::model::{
  CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, ErrorData, Implementation,
  ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerConfig, Tool, ToolAnnotations,
};
use rmcp::service::{RequestContext, RoleServer};
use rmcp::transport::streamable_http_server::session::never::NeverSessionManager;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService};
use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::future::Future;
use std::sync::Arc;

pub const PATH: &str = "/api/mcp";

const INSTRUCTIONS: &str = "Sanskrit dictionaries (Monier-Williams, Apte, Amarakośa …) and Pāṇinian \
   grammar. Look words up with search_dictionaries, then get_entry for a full article; \
   list_dictionaries gives the slugs. The vidyut_* tools generate and analyse forms by the grammar; \
   find_paradigms / get_paradigm have ready inflection tables. find_words_by_akshara finds common \
   words that show a letter or syllable, for teaching the script (pass Devanagari, IAST or SLP1 — \
   ASCII is read as SLP1 directly, not Harvard-Kyoto/ITRANS). Other tools accept Devanagari, IAST, \
   Harvard-Kyoto, ITRANS or SLP1; output is Devanagari. `page` links are paths on the dictionary's \
   site.";

/// The MCP routes, not yet behind their auth layer ([`crate::app::router`] adds it).
pub fn router(state: &AppState) -> Router<AppState> {
  let server = DictMcpServer::new(state);
  let service = StreamableHttpService::new(
    move || Ok(server.clone()),
    Arc::new(NeverSessionManager::default()),
    StreamableHttpServerConfig::default()
      .with_legacy_session_mode(false)
      .with_json_response(true)
      // The check of `Host` is against web pages that reach a local server without credentials
      // through DNS rebinding. Here each request needs a key, and the host depends on the deployment.
      .disable_allowed_hosts(),
  );
  Router::new().route_service(PATH, service)
}

type Run = dyn Fn(Value) -> BoxFuture<'static, Result<String, String>> + Send + Sync;

#[derive(Clone)]
struct McpTool {
  spec: Tool,
  run: Arc<Run>,
}

#[derive(Default)]
struct McpTools(Vec<McpTool>);

impl ToolSink for McpTools {
  fn add<I, O, Fut>(
    &mut self,
    ctx: &ToolCtx,
    name: &'static str,
    description: &'static str,
    run: fn(ToolCtx, I) -> Fut,
  ) where
    I: DeserializeOwned + JsonSchema + Send + 'static,
    O: Serialize + 'static,
    Fut: Future<Output = Result<O, String>> + Send + 'static,
  {
    let ctx = ctx.clone();
    self.0.push(McpTool {
      spec: Tool::new(name, description, Arc::new(input_schema::<I>())).with_annotations(
        ToolAnnotations::new()
          .read_only(true)
          .destructive(false)
          .idempotent(true)
          .open_world(false),
      ),
      run: Arc::new(move |input| {
        let ctx = ctx.clone();
        Box::pin(async move {
          let input: I =
            serde_json::from_value(input).map_err(|e| format!("invalid input: {e}"))?;
          let output = run(ctx, input).await?;
          serde_json::to_string(&output).map_err(|e| e.to_string())
        })
      }),
    });
  }
}

#[derive(Clone)]
pub struct DictMcpServer {
  tools: Arc<[McpTool]>,
}

impl DictMcpServer {
  pub fn new(state: &AppState) -> Self {
    let ctx = ToolCtx {
      state: state.clone(),
      preferred_dicts: Arc::from([]),
      web_search: None,
    };
    let mut t = McpTools::default();
    t.add(
      &ctx,
      "find_words_by_akshara",
      "Find common, learner-friendly Sanskrit words that show a given varṇa, akṣara or syllable \
       (अ, ऐ, का, कृ, ङ, क्ष, कॢ): ranked by how many dictionaries have them and how often texts \
       use them, each with its nominative singular (प्रथमा एकवचनम्), gender and short glosses. By \
       default words that start with it, and when there are few (or for ङ ञ ण ळ, always) words that \
       have it anywhere.",
      find_words_by_akshara,
    );
    t.add(
      &ctx,
      "list_dictionaries",
      "All dictionaries and other works, with the slugs the other tools take: name, kind (lexicon, \
       thesaurus, dhatu_work, sutra_commentary, concordance), source and target language, number of \
       entries.",
      list_dictionaries,
    );
    add_dictionary_tools(&mut t, &ctx);
    DictMcpServer { tools: t.0.into() }
  }

  fn find(&self, name: &str) -> Option<&McpTool> {
    self.tools.iter().find(|t| t.spec.name == name)
  }
}

impl ServerHandler for DictMcpServer {
  fn get_info(&self) -> ServerConfig {
    ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
      .with_server_info(Implementation::new("sans-dict", env!("CARGO_PKG_VERSION")))
      .with_instructions(INSTRUCTIONS)
  }

  async fn list_tools(
    &self,
    _: Option<PaginatedRequestParams>,
    _: RequestContext<RoleServer>,
  ) -> Result<ListToolsResult, ErrorData> {
    let tools = self.tools.iter().map(|t| t.spec.clone()).collect();
    Ok(ListToolsResult::with_all_items(tools))
  }

  fn get_tool(&self, name: &str) -> Option<Tool> {
    self.find(name).map(|t| t.spec.clone())
  }

  /// What goes wrong in a tool (bad input, nothing found) is a result the model can read and act on;
  /// only an unknown tool is a protocol error.
  async fn call_tool(
    &self,
    request: CallToolRequestParams,
    _: RequestContext<RoleServer>,
  ) -> Result<CallToolResponse, ErrorData> {
    let tool = self
      .find(&request.name)
      .ok_or_else(|| ErrorData::invalid_params(format!("unknown tool: {}", request.name), None))?;
    let input = Value::Object(request.arguments.unwrap_or_default());
    let result = match (tool.run)(input).await {
      Ok(json) => CallToolResult::success(vec![ContentBlock::text(json)]),
      Err(e) => CallToolResult::error(vec![ContentBlock::text(e)]),
    };
    Ok(result.into())
  }
}

// --- Tools the agent does not have ---------------------------------------------------------------

async fn find_words_by_akshara(
  ctx: ToolCtx,
  input: FindWordsParams,
) -> Result<FindWordsResponse, String> {
  find_words(&ctx.state, input).await.map_err(|e| e.1)
}

#[derive(Deserialize, JsonSchema)]
struct ListDictionariesInput {}

#[derive(Serialize)]
struct DictionaryItem {
  slug: String,
  name: String,
  kind: DictKind,
  src_lang: Lang,
  tgt_lang: Lang,
  entry_count: i32,
}

#[derive(Serialize)]
struct DictionaryList {
  dictionaries: Vec<DictionaryItem>,
}

async fn list_dictionaries(
  ctx: ToolCtx,
  _: ListDictionariesInput,
) -> Result<DictionaryList, String> {
  let all = routes::all_dictionaries(&ctx.state).await.map_err(|e| {
    eprintln!("list_dictionaries: {e}");
    "database error".to_string()
  })?;
  let items = all.into_iter().map(|d| DictionaryItem {
    slug: d.slug,
    name: d.name,
    kind: d.kind,
    src_lang: d.src_lang,
    tgt_lang: d.tgt_lang,
    entry_count: d.entry_count,
  });
  Ok(DictionaryList {
    dictionaries: items.collect(),
  })
}

#[cfg(test)]
mod tests {
  use super::*;
  use axum::body::Body;
  use axum::http::{Request, StatusCode};
  use axum::routing::post;
  use serde_json::json;
  use tower::ServiceExt;

  /// The whole app, with a tsc-users that takes only the key `good`.
  async fn app() -> Router {
    let verify = |axum::Json(body): axum::Json<Value>| async move {
      assert_eq!(body["permissions"], json!({ "dict": ["mcp"] }));
      axum::Json(if body["key"] == "good" {
        json!({ "valid": true, "user": { "id": "u1", "email": null, "role": "user" }, "key": {} })
      } else {
        json!({ "valid": false, "code": "INVALID_API_KEY", "message": "Invalid API key" })
      })
    };
    let auth = Router::new().route("/api/api-key/verify", post(verify));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, auth).await.unwrap() });
    crate::app::router(AppState::offline(&url, Some("s3cret")))
  }

  async fn send(app: &Router, key: &str, body: Value) -> (StatusCode, Value) {
    let req = Request::post(PATH)
      // Not a loopback host, as deployed.
      .header("host", "dict.example.com")
      .header("authorization", format!("Bearer {key}"))
      .header("content-type", "application/json")
      .header("accept", "application/json, text/event-stream")
      .body(Body::from(body.to_string()))
      .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    assert!(res.headers().get("mcp-session-id").is_none());
    let bytes = axum::body::to_bytes(res.into_body(), 1_000_000)
      .await
      .unwrap();
    (
      status,
      serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
  }

  fn rpc(method: &str, params: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": 7, "method": method, "params": params })
  }

  async fn call(app: &Router, name: &str, arguments: Value) -> Value {
    let params = json!({ "name": name, "arguments": arguments });
    let (status, body) = send(app, "good", rpc("tools/call", params)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    body
  }

  #[tokio::test]
  async fn a_client_can_start_list_and_call() {
    let app = app().await;
    let hello = json!({
      "protocolVersion": "2025-06-18", "capabilities": {},
      "clientInfo": { "name": "test", "version": "1" },
    });
    let (status, body) = send(&app, "good", rpc("initialize", hello)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(body["result"]["serverInfo"]["name"], "sans-dict");
    assert!(body["result"]["capabilities"]["tools"].is_object());

    let ready = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" });
    assert_eq!(send(&app, "good", ready).await.0, StatusCode::ACCEPTED);

    let (status, body) = send(&app, "good", rpc("tools/list", json!({}))).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let tools = body["result"]["tools"].as_array().unwrap();
    let mut names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
    names.sort_unstable();
    assert_eq!(
      names,
      [
        "browse_dictionary",
        "find_paradigms",
        "find_words_by_akshara",
        "get_dhatu",
        "get_entry",
        "get_paradigm",
        "get_sutra",
        "list_dictionaries",
        "search_dhatus",
        "search_dictionaries",
        "search_sutras",
        "suggest_headwords",
        "vidyut_analyze",
        "vidyut_conjugate",
        "vidyut_decline",
        "vidyut_derivation",
        "vidyut_krdantas",
        "vidyut_meter",
        "vidyut_sandhi",
      ]
    );
    for t in tools {
      assert_eq!(t["inputSchema"]["type"], "object", "{t}");
      assert_eq!(t["annotations"]["readOnlyHint"], true, "{t}");
    }

    let body = call(
      &app,
      "vidyut_decline",
      json!({ "stem": "राम", "linga": "pum" }),
    )
    .await;
    let text = body["result"]["content"][0]["text"].as_str().unwrap();
    let table: Value = serde_json::from_str(text).unwrap();
    assert_eq!(table["rows"][0], "प्रथमा: रामः | रामौ | रामाः");
    assert_ne!(body["result"]["isError"], true);
    // No arguments at all.
    let body = call(&app, "list_dictionaries", json!({})).await;
    assert_eq!(
      body["result"]["content"][0]["text"],
      r#"{"dictionaries":[]}"#
    );
  }

  #[tokio::test]
  async fn tool_errors_are_for_the_model() {
    let app = app().await;
    let bad_input = call(&app, "vidyut_decline", json!({ "stem": "राम" })).await;
    assert_eq!(bad_input["result"]["isError"], true);
    let text = bad_input["result"]["content"][0]["text"].as_str().unwrap();
    assert!(text.contains("linga"), "{text}");
    let bad_query = call(&app, "find_words_by_akshara", json!({ "q": "" })).await;
    assert_eq!(bad_query["result"]["isError"], true);
    let unknown = call(&app, "web_search", json!({ "query": "x" })).await;
    assert_eq!(unknown["error"]["code"], -32602);
  }

  #[tokio::test]
  async fn other_keys_get_nothing() {
    let app = app().await;
    let (status, body) = send(&app, "bad", rpc("tools/list", json!({}))).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["error"], "Invalid API key");
  }
}
