//! What the model calls of a request used and cost, kept in `ai_usage`: a log, only ever added to.
//!
//! A call is on the books from the moment the gateway takes it ([`Ledger::open`]), and stays there
//! however it ends: read to the end, cut off by a failure, or dropped because the reader left.
//! [`Ledger::settle`] finds out what each cost and writes the rows. It must be awaited before the
//! request's last byte: Vercel freezes a function that has answered.

use super::{Effort, HTTP};
use crate::agent::gateway::StepUsage;
use crate::agent::models::AgentModel;
use crate::auth::AuthUserInner;
use crate::entities::ai_usage;
use crate::gateway::{self, GatewayAuth};
use futures_util::future::join_all;
use sea_orm::{ActiveValue, DatabaseConnection, EntityTrait};
use serde_json::Value;
use std::sync::{Arc, Mutex, PoisonError};

/// One model call, as far as the gateway has told us of it.
#[derive(Clone, Debug)]
struct Call {
  /// What it was for.
  kind: &'static str,
  model: String,
  effort: Effort,
  passages: usize,
  generation_id: Option<String>,
  /// None until the gateway has counted the tokens (at the end).
  tokens: Option<StepUsage>,
  /// USD, when the reply says so.
  cost: Option<f64>,
  completed: bool,
}

/// The model calls of one request.
#[derive(Clone)]
pub struct Ledger {
  user_id: String,
  calls: Arc<Mutex<Vec<Call>>>,
}

impl Ledger {
  pub fn of(user: &AuthUserInner) -> Self {
    Ledger {
      user_id: user.user_id.clone(),
      calls: Arc::default(),
    }
  }

  /// A call the gateway has taken.
  pub(super) fn open(
    &self,
    kind: &'static str,
    model: &str,
    effort: Effort,
    passages: usize,
  ) -> Meter {
    Meter {
      call: Call {
        kind,
        model: model.to_string(),
        effort,
        passages,
        generation_id: None,
        tokens: None,
        cost: None,
        completed: false,
      },
      calls: self.calls.clone(),
    }
  }

  fn take(&self) -> Vec<Call> {
    let mut calls = self.calls.lock().unwrap_or_else(PoisonError::into_inner);
    std::mem::take(&mut calls)
  }

  /// The calls that are over, taken off the books, with what each cost.
  pub(super) async fn rows(&self, gateway: &GatewayAuth) -> Vec<ai_usage::ActiveModel> {
    let calls = self.take().into_iter().map(|c| async {
      let cost = c.charge(gateway).await;
      c.row(&self.user_id, cost)
    });
    join_all(calls).await
  }

  /// Writes a row for every call that is over. A failed write only loses the record.
  pub async fn settle(&self, db: &DatabaseConnection, gateway: &GatewayAuth) {
    let rows = self.rows(gateway).await;
    if rows.is_empty() {
      return;
    }
    if let Err(e) = ai_usage::Entity::insert_many(rows)
      .exec_without_returning(db)
      .await
    {
      eprintln!("ai usage write: {e}");
    }
  }
}

/// Reads along with a call; dropping it closes the call in the [`Ledger`].
pub(super) struct Meter {
  call: Call,
  calls: Arc<Mutex<Vec<Call>>>,
}

impl Meter {
  /// Takes in a whole reply, or an event of a streamed one (the last has the tokens and the cost).
  pub(super) fn read(&mut self, reply: &Value) {
    let call = &mut self.call;
    if call.generation_id.is_none() {
      let id = reply["id"].as_str().filter(|id| !id.is_empty());
      call.generation_id = id.map(str::to_string);
    }
    let usage = &reply["usage"];
    if usage.is_object() {
      let n = |v: &Value| v.as_u64().unwrap_or(0);
      call.tokens = Some(StepUsage {
        input_tokens: n(&usage["prompt_tokens"]),
        output_tokens: n(&usage["completion_tokens"]),
        cached_input_tokens: n(&usage["prompt_tokens_details"]["cached_tokens"]),
        cache_write_tokens: n(&usage["cache_creation_input_tokens"]),
        reasoning_tokens: n(&usage["completion_tokens_details"]["reasoning_tokens"]),
      });
    }
    let choice = &reply["choices"][0];
    let metadata = ["delta", "message"]
      .iter()
      .map(|part| &choice[part]["provider_metadata"]["gateway"])
      .find(|m| m.is_object())
      .unwrap_or(&Value::Null);
    call.cost = gateway::inline_cost(metadata, usage).or(call.cost);
  }

  /// Whether the model came to its end.
  pub(super) fn complete(&mut self, completed: bool) {
    self.call.completed = completed;
  }
}

impl Drop for Meter {
  fn drop(&mut self) {
    let mut calls = self.calls.lock().unwrap_or_else(PoisonError::into_inner);
    calls.push(self.call.clone());
  }
}

impl Call {
  /// USD and where the figure is from: the reply itself, else the gateway's record of the call
  /// (only for completed calls — abandoned or failed streams skip the lookup so they write before
  /// Vercel freezes the function and never stall `done`), else list prices.
  async fn charge(&self, gateway: &GatewayAuth) -> Option<(f64, &'static str)> {
    if let Some(cost) = self.cost {
      return Some((cost, "inline"));
    }
    if self.completed
      && let (Some(id), Some(token)) = (&self.generation_id, gateway.token())
      && let Some(cost) = gateway::generation_cost(&HTTP, token, id).await
    {
      return Some((cost, "generation"));
    }
    Some((self.estimate()?, "estimate"))
  }

  /// At list prices; none for a model we have no prices of, or without a count of the tokens.
  fn estimate(&self) -> Option<f64> {
    let model = AgentModel::from_provider_id(&self.model)?;
    Some(model.estimate_cost(self.tokens.as_ref()?))
  }

  fn row(self, user_id: &str, cost: Option<(f64, &'static str)>) -> ai_usage::ActiveModel {
    let tokens = self.tokens.unwrap_or_default();
    let count = |n: u64| ActiveValue::Set(i32::try_from(n).unwrap_or(i32::MAX));
    ai_usage::ActiveModel {
      id: ActiveValue::NotSet,
      user_id: ActiveValue::Set(user_id.to_string()),
      kind: ActiveValue::Set(self.kind.to_string()),
      model: ActiveValue::Set(self.model),
      effort: ActiveValue::Set(self.effort.level().to_string()),
      passages: ActiveValue::Set(i16::try_from(self.passages).unwrap_or(i16::MAX)),
      generation_id: ActiveValue::Set(self.generation_id),
      input_tokens: count(tokens.input_tokens),
      cached_input_tokens: count(tokens.cached_input_tokens),
      output_tokens: count(tokens.output_tokens),
      reasoning_tokens: count(tokens.reasoning_tokens),
      cost_usd: ActiveValue::Set(cost.map(|c| c.0)),
      cost_source: ActiveValue::Set(cost.map(|c| c.1.to_string())),
      completed: ActiveValue::Set(self.completed),
      created_at: ActiveValue::NotSet,
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::ai::{GEMINI_4_NEON, GEMINI_HELIUM, GPT_6_1_SOL};
  use sea_orm::ActiveValue::Set;
  use serde_json::json;

  async fn read(model: &str, replies: &[Value], completed: bool) -> ai_usage::ActiveModel {
    let ledger = Ledger::of(&AuthUserInner {
      user_id: "u1".into(),
      email: None,
      admin: false,
      via_api_key: false,
    });
    // Without a key nothing is looked up.
    let gateway = GatewayAuth::default();
    let mut meter = ledger.open("cheda", model, Effort::High, 3);
    replies.iter().for_each(|r| meter.read(r));
    meter.complete(completed);
    assert!(ledger.rows(&gateway).await.is_empty(), "not over yet");
    drop(meter);
    let mut rows = ledger.rows(&gateway).await;
    assert_eq!(rows.len(), 1);
    assert!(ledger.rows(&gateway).await.is_empty(), "written once");
    rows.remove(0)
  }

  /// As the gateway answers (December 2026).
  fn usage() -> Value {
    json!({
      "prompt_tokens": 1000,
      "completion_tokens": 200,
      "cost": 0.003,
      "prompt_tokens_details": { "cached_tokens": 400 },
      "completion_tokens_details": { "reasoning_tokens": 120 },
      "cache_creation_input_tokens": 0,
    })
  }

  #[tokio::test]
  async fn reads_a_whole_reply() {
    let gateway = json!({ "gateway": { "cost": "0.002", "gatewayCost": "0.0025" } });
    let reply = json!({
      "id": "gen_1",
      "choices": [{ "message": { "content": "x", "provider_metadata": gateway } }],
      "usage": usage(),
    });
    let row = read(GEMINI_HELIUM, &[reply], true).await;
    assert_eq!(row.user_id, Set("u1".into()));
    assert_eq!(row.kind, Set("cheda".into()));
    assert_eq!(row.model, Set(GEMINI_HELIUM.into()));
    assert_eq!(row.effort, Set("high".into()));
    assert_eq!(row.passages, Set(3));
    assert_eq!(row.generation_id, Set(Some("gen_1".into())));
    assert_eq!(row.input_tokens, Set(1000));
    assert_eq!(row.cached_input_tokens, Set(400));
    assert_eq!(row.output_tokens, Set(200));
    assert_eq!(row.reasoning_tokens, Set(120));
    assert_eq!(row.cost_usd, Set(Some(0.0025)));
    assert_eq!(row.cost_source, Set(Some("inline".into())));
    assert_eq!(row.completed, Set(true));
  }

  #[tokio::test]
  async fn reads_a_stream() {
    let delta = |delta: Value| json!({ "id": "gen_2", "choices": [{ "delta": delta }] });
    // The cost and the tokens come in the last event, or (OpenAI) after it, without a choice.
    let events = [
      delta(json!({ "content": "a" })),
      delta(json!({ "provider_metadata": { "gateway": { "gatewayCost": "0.001" } } })),
      json!({ "id": "gen_2", "choices": [], "usage": { "prompt_tokens": 7 } }),
    ];
    let row = read("some/model", &events, true).await;
    assert_eq!(row.generation_id, Set(Some("gen_2".into())));
    assert_eq!(row.input_tokens, Set(7));
    assert_eq!(row.cost_usd, Set(Some(0.001)));
  }

  #[tokio::test]
  async fn estimates_only_what_it_can() {
    let mut usage = usage();
    usage.as_object_mut().unwrap().remove("cost");
    let reply = json!({ "id": "gen_3", "usage": usage });
    // 600 × $1.50 + 400 × $0.075 + 200 × $7.50, per million.
    let row = read(GEMINI_HELIUM, std::slice::from_ref(&reply), true).await;
    let Set(Some(cost)) = row.cost_usd else {
      panic!("{row:?}")
    };
    assert!((cost - 0.00243).abs() < 1e-9, "{cost}");
    assert_eq!(row.cost_source, Set(Some("estimate".into())));
    // The other models a reader can choose, and those of older rows (`VIDYUT_AI_MODEL`).
    for (model, expected) in [
      (GPT_6_1_SOL, 0.00324),
      (GEMINI_4_NEON, 0.00486),
      ("openai/gpt-6-luna", 0.000164),
      ("anthropic/claude-sonnet-5.5", 0.00324),
    ] {
      let row = read(model, std::slice::from_ref(&reply), true).await;
      let Set(Some(cost)) = row.cost_usd else {
        panic!("{model}: {row:?}")
      };
      assert!((cost - expected).abs() < 1e-9, "{model}: {cost}");
    }
    // No prices for the model; no tokens counted, as the reader left.
    for row in [
      read("some/model", &[reply], true).await,
      read(GEMINI_HELIUM, &[json!({ "id": "gen_4" })], false).await,
    ] {
      assert_eq!(row.cost_usd, Set(None));
      assert_eq!(row.cost_source, Set(None));
    }
  }
}
