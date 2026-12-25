//! Live end-to-end tests for the Poetry & Chandas agent mode, direct OpenAI GPT-6.3 Astra High,
//! and cross-provider cost tracking. Ignored by default because they make real API calls.
//!
//! Run with:
//! `set -a && source .env.local && set +a && cargo test --test poetry_live -- --ignored --nocapture`

use futures_util::StreamExt;
use sans_dict::agent::history::UiMessage;
use sans_dict::agent::models::AgentModel;
use sans_dict::agent::poetry::AgentKind;
use sans_dict::agent::store;
use sans_dict::agent::turn::{self, TurnRequest};
use sans_dict::app::init_state;
use sans_dict::gateway::GatewayAuth;
use serde_json::{Value, json};
use uuid::Uuid;

fn user_msg(text: &str) -> UiMessage {
  UiMessage {
    id: format!("u_{}", Uuid::new_v4().simple()),
    role: "user".into(),
    parts: vec![json!({ "type": "text", "text": text })],
    metadata: None,
  }
}

async fn run_turn(
  state: &sans_dict::state::AppState,
  chat_id: &str,
  kind: AgentKind,
  model: AgentModel,
  gateway: GatewayAuth,
  prompt: &str,
) -> (Vec<Value>, Option<Value>) {
  let stream = turn::start(
    state.clone(),
    TurnRequest {
      chat_id: chat_id.into(),
      kind,
      message: user_msg(prompt),
      model,
      dicts: vec!["mw".into(), "apte".into(), "amarakosha".into()],
      gateway,
    },
  )
  .await
  .expect("turn::start should succeed");

  let mut stream = std::pin::pin!(stream);
  let mut frames = Vec::new();
  while let Some(frame) = stream.next().await {
    if let Some(data) = frame.trim().strip_prefix("data: ")
      && data != "[DONE]"
      && let Ok(v) = serde_json::from_str::<Value>(data)
    {
      if v["type"] == "error" {
        panic!("stream error: {}", v["errorText"]);
      }
      frames.push(v);
    }
  }
  let messages = store::load_messages(&state.db, chat_id)
    .await
    .expect("load_messages");
  let last = messages.last().expect("assistant message saved");
  assert_eq!(last.role, "assistant", "last message should be assistant");
  (last.parts.clone(), last.metadata.clone())
}

fn summarize_parts(label: &str, parts: &[Value], metadata: &Option<Value>) {
  println!("\n==================== {label} ====================");
  let mut tools = Vec::new();
  for p in parts {
    let ty = p["type"].as_str().unwrap_or("");
    if let Some(name) = ty.strip_prefix("tool-") {
      let state = p["state"].as_str().unwrap_or("");
      let ok = p["output"]["ok"].as_bool();
      tools.push(format!("{name}({state}, ok={ok:?})"));
    }
  }
  println!("Tool calls: {}", tools.join(" -> "));
  for p in parts {
    if p["type"] == "tool-propose_poetry" && p["output"]["ok"] == true {
      let o = &p["output"];
      println!(
        "Proposal [{}] ({}): pattern={:?}, meter={:?}",
        o["kind"].as_str().unwrap_or(""),
        o["title"].as_str().unwrap_or(""),
        o["target_pattern_pretty"].as_str(),
        o["target_meter"].as_str()
      );
      for (i, item) in o["items"].as_array().into_iter().flatten().enumerate() {
        let pats: Vec<&str> = item["lines"]
          .as_array()
          .into_iter()
          .flatten()
          .filter_map(|l| l["pattern"].as_str())
          .collect();
        println!(
          "  #{}: {} ({}) [{}] | {} | refs={}",
          i + 1,
          item["text"].as_str().unwrap_or(""),
          item["iast"].as_str().unwrap_or(""),
          pats.join(" / "),
          item["meaning"].as_str().unwrap_or(""),
          item["references"].as_array().map_or(0, Vec::len),
        );
        if let Some(line) = item["full_line"].as_str() {
          println!(
            "      full_line: {} | meter={:?}",
            line,
            item["meter"]["name"].as_str()
          );
        }
        if let Some(v) = item["vigraha"].as_str() {
          println!("      vigraha: {v}");
        }
      }
    }
    if p["type"] == "text" {
      println!("Text: {}", p["text"].as_str().unwrap_or("").trim());
    }
  }
  println!(
    "Metadata: {}",
    serde_json::to_string(metadata).unwrap_or_default()
  );
}

#[tokio::test]
#[ignore = "makes live OpenAI + Postgres calls"]
async fn live_poetry_vishnu_pattern_replacement_and_sloka() {
  let state = init_state().await.expect("init_state");

  // 0. Verify `/api/agent/context` shape for both modes.
  let gen_ctx = turn::context(&state, vec!["mw".into()], AgentKind::General)
    .await
    .unwrap();
  let poet_ctx = turn::context(&state, vec!["mw".into()], AgentKind::Poetry)
    .await
    .unwrap();
  assert_eq!(gen_ctx["kind"], "general");
  assert_eq!(poet_ctx["kind"], "poetry");
  assert_eq!(gen_ctx["max_tool_calls"], 24);
  assert_eq!(poet_ctx["max_tool_calls"], 48);
  let poet_tools: Vec<&str> = poet_ctx["tools"]
    .as_array()
    .unwrap()
    .iter()
    .filter_map(|t| t["name"].as_str())
    .collect();
  assert!(poet_tools.contains(&"vidyut_scan"));
  assert!(poet_tools.contains(&"find_words_by_pattern"));
  assert!(poet_tools.contains(&"propose_poetry"));
  let astra_meta = poet_ctx["models"]
    .as_array()
    .unwrap()
    .iter()
    .find(|m| m["id"] == "gpt-6.3-astra")
    .expect("gpt-6.3-astra in context models");
  assert_eq!(astra_meta["provider"], "openai");
  assert_eq!(astra_meta["effort"], "high");

  // 1. Shubham's Viṣṇu `_ _ . _ _ .` prompt — direct OpenAI ONLY (empty GatewayAuth!).
  let chat1 = format!("test-poetry-vishnu-{}", Uuid::new_v4().simple());
  let (parts1, meta1) = run_turn(
    &state,
    &chat1,
    AgentKind::Poetry,
    AgentModel::GptAstra,
    GatewayAuth::default(),
    "Give me 5 poetic Sanskrit words or compounds for Viṣṇu matching the laghu-guru pattern _ _ . _ _ .",
  )
  .await;
  summarize_parts(
    "1. Viṣṇu _ _ . _ _ . (Astra direct, no gateway auth)",
    &parts1,
    &meta1,
  );
  let chat1_row = store::find_chat(&state.db, &chat1).await.unwrap().unwrap();
  assert_eq!(chat1_row.kind, "poetry");
  assert_eq!(chat1_row.model, "gpt-6.3-astra");
  let _ = store::delete_chat(&state.db, &chat1).await;

  let prop1 = parts1
    .iter()
    .rfind(|p| p["type"] == "tool-propose_poetry" && p["output"]["ok"] == true)
    .expect("expected a passing propose_poetry call for Viṣṇu");
  let items1 = prop1["output"]["items"].as_array().unwrap();
  assert!(
    items1.len() >= 4,
    "expected at least 4 verified Viṣṇu items"
  );
  for item in items1 {
    let pat = item["lines"][0]["pattern"].as_str().unwrap();
    assert_eq!(pat, "GGLGGL", "every Viṣṇu item must scan GGLGGL: {item}");
  }
  let m1 = meta1.as_ref().unwrap();
  assert_eq!(m1["model"], "gpt-6.3-astra");
  assert!(m1["cost"].as_f64().unwrap() > 0.0);
  assert!(m1["usage"]["inputTokens"].as_u64().unwrap() > 0);
  assert!(m1["usage"]["outputTokens"].as_u64().unwrap() > 0);
  // Reasoning metadata must be keyed under `openai`, never `gateway`.
  for p in &parts1 {
    if p["type"] == "reasoning" && p["providerMetadata"].is_object() {
      assert!(p["providerMetadata"].get("gateway").is_none());
    }
  }

  // 2. Context-aware Indravajrā replacement.
  let chat2 = format!("test-poetry-replace-{}", Uuid::new_v4().simple());
  let (parts2, meta2) = run_turn(
    &state,
    &chat2,
    AgentKind::Poetry,
    AgentModel::GptAstra,
    GatewayAuth::default(),
    "In the Indravajrā pāda 'गोविन्द पद्माक्ष नमो नमस्ते', replace पद्माक्ष with 4 poetic epithets for Viṣṇu while keeping the Indravajrā meter, grammar, and sandhi intact.",
  )
  .await;
  summarize_parts("2. Indravajrā replacement (Astra direct)", &parts2, &meta2);
  let _ = store::delete_chat(&state.db, &chat2).await;

  let prop2 = parts2
    .iter()
    .rfind(|p| p["type"] == "tool-propose_poetry" && p["output"]["ok"] == true)
    .expect("expected a passing propose_poetry call for Indravajrā replacement");
  assert_eq!(prop2["output"]["kind"], "replacements");
  for item in prop2["output"]["items"].as_array().unwrap() {
    assert_eq!(item["meter"]["name"], "इन्द्रवज्रा");
    assert_eq!(item["full_line_scansion"]["pattern"], "GGLGGLLGLGG");
  }

  // 3. Full śloka refinement on Astra, then switch mid-chat to Gateway GPT-6.1 Sol!
  let chat3 = format!("test-poetry-sloka-{}", Uuid::new_v4().simple());
  let (parts3, meta3) = run_turn(
    &state,
    &chat3,
    AgentKind::Poetry,
    AgentModel::GptAstra,
    GatewayAuth::default(),
    "Here is a simple Anuṣṭubh śloka:\nहरिं वन्दे जगन्नाथं शङ्खचक्रगदाधरम्।\nपीताम्बरधरं देवं भक्तानां भयनाशनम्॥\nGive me 2 poetic variations in Anuṣṭubh meter that elevate the imagery.",
  )
  .await;
  summarize_parts(
    "3a. Full Anuṣṭubh śloka polish (Astra direct)",
    &parts3,
    &meta3,
  );

  let prop3 = parts3
    .iter()
    .rfind(|p| p["type"] == "tool-propose_poetry" && p["output"]["ok"] == true)
    .expect("expected a passing propose_poetry call for śloka");
  assert_eq!(prop3["output"]["kind"], "verses");
  for item in prop3["output"]["items"].as_array().unwrap() {
    assert_eq!(item["meter"]["name"], "अनुष्टुप्");
    assert_eq!(item["meter"]["fit"], "full");
  }

  let gateway = GatewayAuth::resolve(None);
  if gateway.configured() {
    let (parts3b, meta3b) = run_turn(
      &state,
      &chat3,
      AgentKind::Poetry,
      AgentModel::GptSol,
      gateway,
      "In 2 brief sentences (no need for a new proposal card), explain the samāsa भयनाशनम् from the original śloka.",
    )
    .await;
    summarize_parts(
      "3b. Mid-chat switch Astra -> Gateway GPT-6.1 Sol",
      &parts3b,
      &meta3b,
    );
    let m3b = meta3b.as_ref().unwrap();
    assert_eq!(m3b["model"], "gpt-6.1-sol");
    assert!(m3b["cost"].as_f64().unwrap() > 0.0);
  }
  let _ = store::delete_chat(&state.db, &chat3).await;
}
