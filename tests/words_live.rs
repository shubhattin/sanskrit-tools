//! `/api/words/find` and the MCP tools on the real dictionaries (`PG_DATABASE_URL`), read-only:
//! `cargo test --test words_live -- --ignored --nocapture`.

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::routing::post;
use sans_dict::app::{init_state, router};
use sans_dict::routes::words::{FindWordsParams, FindWordsResponse, find_words};
use sans_dict::state::AppState;
use serde_json::{Value, json};
use std::time::{Duration, Instant};
use tower::ServiceExt;

async fn find(state: &AppState, p: FindWordsParams) -> FindWordsResponse {
  let at = Instant::now();
  let q = p.q.clone();
  let r = find_words(state, p)
    .await
    .unwrap_or_else(|e| panic!("{q}: {}", e.1));
  let took = at.elapsed();
  println!(
    "\n{q} [{}] {} {} of {} in {took:?}",
    r.slp1, r.effective_mode, r.tier_used, r.total_candidates
  );
  for w in &r.words {
    let forms: Vec<String> = w
      .nominatives
      .iter()
      .map(|n| {
        let linga = n.linga.as_deref().unwrap_or("-");
        format!("{} ({linga} {} {})", n.form, n.vacana, n.source)
      })
      .collect();
    let gloss = w
      .glosses
      .first()
      .map(|g| {
        format!(
          "{}: {}",
          g.dict,
          g.gloss.chars().take(50).collect::<String>()
        )
      })
      .unwrap_or_default();
    println!(
      "  {:5.2} {:.2} {}{} {} → {} | {gloss}",
      w.score,
      w.commonness,
      w.dict_count,
      if w.in_ashtadhyayi_shabda { "*" } else { " " },
      w.stem,
      forms.join(", ")
    );
  }
  // Generous: a debug build, on a machine that may be busy.
  assert!(took < Duration::from_secs(2), "{q}: {took:?}");
  r
}

fn params(q: &str) -> FindWordsParams {
  FindWordsParams {
    q: q.into(),
    ..Default::default()
  }
}

fn stems(r: &FindWordsResponse) -> Vec<&str> {
  r.words.iter().map(|w| w.stem.as_str()).collect()
}

#[tokio::test]
#[ignore = "reads the local Postgres"]
async fn live_words_for_every_kind_of_akshara() {
  let state = init_state().await.expect("init_state");
  // Loads the embedded kosha, once per process.
  sans_dict::vidyut::kosha::load();

  for (q, needle) in [
    ("अ", "a"),
    ("ऐ", "E"),
    ("क", "ka"),
    ("का", "kA"),
    ("कि", "ki"),
    ("कृ", "kf"),
    ("क्ष", "kza"),
    ("ज्ञ", "jYa"),
    ("कॢ", "kx"),
    ("ऌ", "x"),
    ("ङ", "N"),
    ("ञ", "Y"),
    ("ण", "R"),
    ("ळ", "L"),
  ] {
    let r = find(&state, params(q)).await;
    assert!(r.words.len() >= 5, "{q}");
    let mut seen = std::collections::HashSet::new();
    for w in &r.words {
      assert!(w.slp1.contains(needle), "{q}: {}", w.slp1);
      assert!(seen.insert(w.slp1.clone()), "{q}: {} twice", w.slp1);
      assert!(!w.glosses.is_empty(), "{q}: {} has no gloss", w.stem);
    }
    let named = r.words.iter().filter(|w| !w.nominatives.is_empty()).count();
    // Hardly any word has ऌ but कॢप् and its compounds.
    let enough = if q == "ऌ" { 2 } else { 3 };
    assert!(
      named * 4 >= r.words.len() * enough,
      "{q}: only {named} nominatives of {}",
      r.words.len()
    );
    match q {
      "क" | "का" | "कि" | "अ" | "ऐ" | "कृ" => {
        assert_eq!(r.effective_mode, "prefix", "{q}");
        assert!(r.words.iter().all(|w| w.slp1.starts_with(needle)), "{q}");
      }
      "कॢ" => {
        assert_eq!(r.words[0].slp1.get(..4), Some("kxpt"), "{:?}", stems(&r));
      }
      "ङ" => {
        assert_eq!(r.effective_mode, "contains");
        assert!(r.words.iter().all(|w| w.stem.contains('ङ')));
        // Forms show it too, not an anusvāra.
        let forms = r.words.iter().flat_map(|w| &w.nominatives);
        assert!(forms.clone().all(|n| n.form.contains('ङ')));
      }
      "ञ" => {
        assert!(r.words.iter().all(|w| w.stem.contains('ञ')));
        let visible = |s: &str| s.replace("ज्ञ", "").contains('ञ');
        assert!(r.words.iter().all(|w| visible(&w.stem)), "{:?}", stems(&r));
      }
      _ => {}
    }
  }

  let with_jnya = FindWordsParams {
    exclude_jnya: Some(false),
    ..params("ञ")
  };
  let r = find(&state, with_jnya).await;
  assert!(r.words.iter().any(|w| w.slp1.contains("jY")));

  let one_work = FindWordsParams {
    dicts: Some("amarakosha".into()),
    limit: Some(5),
    with_nominative: Some(false),
    ..params("क")
  };
  let r = find(&state, one_work).await;
  assert_eq!(r.tier_used, "custom");
  assert_eq!(r.words.len(), 5);
  assert!(r.words.iter().all(|w| w.dicts == ["amarakosha"]));
  assert!(r.words.iter().all(|w| w.nominatives.is_empty()));
}

#[tokio::test]
#[ignore = "reads the local Postgres"]
async fn live_mcp_tools_and_rest() {
  let auth = Router::new().route(
    "/api/api-key/verify",
    post(|| async { axum::Json(json!({ "valid": true, "user": { "id": "u1" } })) }),
  );
  let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
  let mut state = init_state().await.expect("init_state");
  state.better_auth_url = format!("http://{}", listener.local_addr().unwrap());
  state.internal_api_verify_secret = Some("s3cret".into());
  tokio::spawn(async move { axum::serve(listener, auth).await.unwrap() });
  let app = router(state);

  let call = async |name: &str, arguments: Value| -> Value {
    let body = json!({
      "jsonrpc": "2.0", "id": 1, "method": "tools/call",
      "params": { "name": name, "arguments": arguments },
    });
    let req = Request::post("/api/mcp")
      .header("host", "dict.example.com")
      .header("x-api-key", "k")
      .header("content-type", "application/json")
      .header("accept", "application/json, text/event-stream")
      .body(Body::from(body.to_string()))
      .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK, "{name}");
    let bytes = axum::body::to_bytes(res.into_body(), 4_000_000)
      .await
      .unwrap();
    let body: Value = serde_json::from_slice(&bytes).unwrap();
    assert_ne!(body["result"]["isError"], true, "{name}: {body}");
    let text = body["result"]["content"][0]["text"].as_str().unwrap();
    serde_json::from_str(text).unwrap()
  };

  let found = call("find_words_by_akshara", json!({ "q": "ङ", "limit": 3 })).await;
  assert_eq!(found["words"].as_array().unwrap().len(), 3);
  let dicts = call("list_dictionaries", json!({})).await;
  assert!(dicts["dictionaries"].as_array().unwrap().len() > 20);
  let hits = call(
    "search_dictionaries",
    json!({ "query": "कमल", "dicts": ["mw"] }),
  )
  .await;
  let id = &hits["results"][0]["entries"][0]["id"];
  let entry = call("get_entry", json!({ "id": id })).await;
  assert_eq!(entry["dict"], "mw");
  let suggested = call("suggest_headwords", json!({ "prefix": "कमल" })).await;
  assert!(!suggested["items"].as_array().unwrap().is_empty());
  call(
    "browse_dictionary",
    json!({ "dict": "mw", "headword": "कमल" }),
  )
  .await;
  let paradigms = call("find_paradigms", json!({ "query": "राम" })).await;
  let id = &paradigms["paradigms"][0]["id"];
  call("get_paradigm", json!({ "id": id })).await;
  let dhatus = call("search_dhatus", json!({ "query": "गम्" })).await;
  call("get_dhatu", json!({ "id": dhatus["dhatus"][0]["id"] })).await;
  call("search_sutras", json!({ "query": "1.1.1" })).await;
  let sutra = call("get_sutra", json!({ "id": "1.1.1" })).await;
  assert_eq!(sutra["sutra"]["id"], "1.1.001");
  call("vidyut_analyze", json!({ "text": "रामो गच्छति" })).await;

  let get = async |uri: &str| {
    let req = Request::get(uri).body(Body::empty()).unwrap();
    app.clone().oneshot(req).await.unwrap().status()
  };
  // Public: no key. `q` = का, then nothing, then a work there is not.
  assert_eq!(
    get("/api/words/find?q=%E0%A4%95%E0%A4%BE").await,
    StatusCode::OK
  );
  assert_eq!(get("/api/words/find?q=").await, StatusCode::BAD_REQUEST);
  assert_eq!(
    get("/api/words/find?q=ka&dicts=nope").await,
    StatusCode::BAD_REQUEST
  );
}
