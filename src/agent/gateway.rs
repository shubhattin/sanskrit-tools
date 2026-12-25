//! Responses-API model (`/v1/responses`) for aisdk's tool loop, through Vercel AI Gateway or
//! directly from OpenAI ([`AgentProvider`]).
//!
//! aisdk has no provider that keeps what this agent needs, so this is a small [`LanguageModel`]
//! of our own:
//! - Reasoning streams as reasoning-text / summary deltas; the finished reasoning items (Anthropic
//!   signatures, OpenAI encrypted content) are replayed as input, which the providers require
//!   between tool-call steps.
//! - Cost, whichever way the endpoint reports it ([`step_cost`]): inline in the finished response
//!   (the gateway's `provider_metadata.gateway.{gatewayCost, cost}`, or OpenRouter's
//!   `usage.cost`), else the gateway's generation record looked up by its id, else an estimate
//!   from the token counts at the model's list prices. OpenAI reports no cost and keeps no such
//!   record, so its calls are always priced from their token counts.
//!
//! What aisdk's stream chunks can't carry (cost, reasoning items) goes to a shared
//! [`ReplyMeter`]: one [`StepRecord`] per model call, in order.

use crate::agent::models::{AgentModel, AgentProvider};
use crate::gateway::{self, RESPONSES_URL};
use aisdk::core::capabilities::{ReasoningSupport, TextInputSupport, ToolCallSupport};
use aisdk::core::language_model::{
  LanguageModel, LanguageModelOptions, LanguageModelResponse, LanguageModelResponseContentType,
  LanguageModelStreamChunk, LanguageModelStreamChunkType, ProviderStream, ReasoningEffort, Usage,
};
use aisdk::core::messages::{AssistantMessage, Message};
use aisdk::core::tools::{ToolCallInfo, ToolDetails, ToolResultInfo};
use aisdk::{Error, Result};
use async_trait::async_trait;
use eventsource_stream::Eventsource;
use futures_util::StreamExt;
use serde_json::{Map, Value, json};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

pub const OPENAI_RESPONSES_URL: &str = "https://api.openai.com/v1/responses";

/// Longest `prompt_cache_key` OpenAI accepts.
const PROMPT_CACHE_KEY_MAX: usize = 64;

/// Identifies the model call (step) a reasoning / tool-call message came from, so the items of
/// one step are replayed together. 0 = untagged.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct StepTag(pub u64);

static NEXT_STEP_TAG: AtomicU64 = AtomicU64::new(1);

pub fn new_step_tag() -> StepTag {
  StepTag(NEXT_STEP_TAG.fetch_add(1, Ordering::Relaxed))
}

/// Finished Responses-API reasoning items of one step, replayed as input.
#[derive(Clone, Default, Debug)]
pub struct ReasoningItems(pub Vec<Value>);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StepUsage {
  pub input_tokens: u64,
  pub output_tokens: u64,
  pub cached_input_tokens: u64,
  /// Input tokens written to the provider's cache (Anthropic), part of `input_tokens`.
  pub cache_write_tokens: u64,
  pub reasoning_tokens: u64,
}

impl StepUsage {
  /// The `usage` object of a finished Responses-API response.
  pub fn from_responses(usage: &Value) -> Self {
    let n = |v: &Value| v.as_u64().unwrap_or(0);
    StepUsage {
      input_tokens: n(&usage["input_tokens"]),
      output_tokens: n(&usage["output_tokens"]),
      cached_input_tokens: n(&usage["input_tokens_details"]["cached_tokens"]),
      cache_write_tokens: n(&usage["input_tokens_details"]["cache_write_tokens"]),
      reasoning_tokens: n(&usage["output_tokens_details"]["reasoning_tokens"]),
    }
  }
}

/// What one model call reported besides its stream chunks.
#[derive(Debug, Default)]
pub struct StepRecord {
  /// USD for the call: what the endpoint reported inline, else the estimate.
  pub cost: f64,
  /// The gateway's charge for the call, still being looked up; replaces `cost` when it comes.
  pub cost_lookup: Option<JoinHandle<Option<f64>>>,
  pub usage: StepUsage,
  pub reasoning_items: Vec<Value>,
}

/// Step records of one reply, in call order; the UI stream drains them at step boundaries.
#[derive(Debug, Default)]
pub struct ReplyMeter {
  steps: VecDeque<StepRecord>,
}

pub type SharedMeter = Arc<Mutex<ReplyMeter>>;

impl ReplyMeter {
  pub fn pop(meter: &SharedMeter) -> Option<StepRecord> {
    meter
      .lock()
      .unwrap_or_else(|p| p.into_inner())
      .steps
      .pop_front()
  }

  pub(crate) fn push(meter: &SharedMeter, record: StepRecord) {
    meter
      .lock()
      .unwrap_or_else(|p| p.into_inner())
      .steps
      .push_back(record);
  }
}

/// One model with its tools, for one reply. `api_key` is the key of the provider that serves it.
#[derive(Clone, Debug)]
pub struct GatewayChat {
  http: reqwest::Client,
  api_key: Arc<str>,
  model: AgentModel,
  /// Serves the call instead of the model's own provider.
  provider_override: Option<AgentProvider>,
  /// Function tools in Responses format (aisdk keeps its tool list private).
  tools: Arc<Vec<Value>>,
  /// Function tool calls allowed per user turn; past it the model must answer.
  max_tool_calls: usize,
  cancel: CancellationToken,
  meter: SharedMeter,
  /// Cache-affinity key (the chat id): keeps a chat on the provider endpoint (gateway) or the
  /// machine (OpenAI) holding its cache.
  session: Option<Arc<str>>,
}

impl ToolCallSupport for GatewayChat {}
impl TextInputSupport for GatewayChat {}
impl ReasoningSupport for GatewayChat {}

impl GatewayChat {
  pub fn new(http: reqwest::Client, api_key: Arc<str>, model: AgentModel) -> Self {
    GatewayChat {
      http,
      api_key,
      model,
      provider_override: None,
      tools: Arc::new(Vec::new()),
      max_tool_calls: 0,
      cancel: CancellationToken::new(),
      meter: SharedMeter::default(),
      session: None,
    }
  }

  /// Call `provider` whatever the model's own is; the API key must be that provider's. OpenAI
  /// serves only the `openai/` models.
  pub fn with_provider(mut self, provider: AgentProvider) -> Self {
    self.provider_override = Some(provider);
    self
  }

  fn provider(&self) -> AgentProvider {
    self
      .provider_override
      .unwrap_or_else(|| self.model.provider())
  }

  pub fn with_session(mut self, session: &str) -> Self {
    self.session = Some(session.chars().take(256).collect::<String>().into());
    self
  }

  /// Function tools (`{ type: 'function', name, description, parameters }`).
  pub fn with_tools(mut self, tools: Vec<Value>, max_tool_calls: usize) -> Self {
    self.tools = Arc::new(tools);
    self.max_tool_calls = max_tool_calls;
    self
  }

  pub fn with_cancel(mut self, cancel: CancellationToken) -> Self {
    self.cancel = cancel;
    self
  }

  pub fn meter(&self) -> SharedMeter {
    self.meter.clone()
  }

  fn request_body(&self, options: &LanguageModelOptions) -> Value {
    let messages = options.messages();
    let mut input = Vec::new();
    if let Some(system) = options.system.as_deref().filter(|s| !s.is_empty()) {
      input.push(json!({
        "type": "message",
        "role": "system",
        "content": [{ "type": "input_text", "text": system }],
      }));
    }
    input.extend(input_items(&messages));

    let mut body = Map::new();
    let model = self.model.provider_id();
    match self.provider() {
      AgentProvider::Gateway => {
        body.insert("model".into(), model.into());
        // Anthropic caches only when asked; the gateway's automatic caching marks the latest
        // input, so the cached prefix moves forward each step / turn. OpenAI and Google cache on
        // their own.
        if self.model.needs_cache_control() {
          body.insert(
            "providerOptions".into(),
            json!({ "gateway": { "caching": "auto" } }),
          );
        }
        if let Some(session) = &self.session {
          body.insert("session_id".into(), session.as_ref().into());
        }
      }
      AgentProvider::OpenAi => {
        let model = model.strip_prefix("openai/").unwrap_or(model);
        body.insert("model".into(), model.into());
        // Nothing is kept on OpenAI's side, so the reasoning comes back encrypted for us to replay
        // between tool-call steps.
        body.insert("store".into(), false.into());
        body.insert("include".into(), json!(["reasoning.encrypted_content"]));
        if let Some(session) = &self.session {
          let key: String = session.chars().take(PROMPT_CACHE_KEY_MAX).collect();
          body.insert("prompt_cache_key".into(), key.into());
        }
        drop_past_reasoning(&mut input);
      }
    }
    body.insert("input".into(), Value::Array(input));
    body.insert("stream".into(), true.into());
    let tools = self.tools.as_ref().clone();
    if !tools.is_empty() {
      let budget_left = tool_calls_this_turn(&messages) < self.max_tool_calls;
      body.insert("tools".into(), Value::Array(tools));
      body.insert(
        "tool_choice".into(),
        if budget_left { "auto" } else { "none" }.into(),
      );
    }
    // An explicit effort (chat titles) comes first, then the model's own; else the provider's
    // default applies. OpenAI's models stream no reasoning text unless asked for a summary.
    let effort = options
      .reasoning_effort
      .or_else(|| self.model.default_reasoning_effort());
    let mut reasoning = Map::new();
    if let Some(effort) = effort {
      reasoning.insert("effort".into(), effort_name(effort).into());
    }
    if self.model.wants_reasoning_summary() && !matches!(effort, Some(ReasoningEffort::None)) {
      reasoning.insert("summary".into(), "auto".into());
    }
    if !reasoning.is_empty() {
      body.insert("reasoning".into(), Value::Object(reasoning));
    }
    if let Some(max) = options.max_output_tokens {
      body.insert("max_output_tokens".into(), max.into());
    }
    Value::Object(body)
  }

  /// Where a call's charge is looked up; OpenAI has no such record.
  fn cost_lookup(&self) -> Option<CostLookup> {
    (self.provider() == AgentProvider::Gateway).then(|| CostLookup {
      http: self.http.clone(),
      token: self.api_key.clone(),
    })
  }

  /// POST with a short retry on rate limits, 5xx and connection errors.
  async fn send(&self, body: &Value) -> Result<reqwest::Response> {
    let provider = self.provider();
    let label = provider_label(provider);
    let mut attempt = 0u32;
    loop {
      let request = match provider {
        AgentProvider::Gateway => self
          .http
          .post(RESPONSES_URL)
          .header("X-Title", "Sanskrit Dictionary Agent"),
        AgentProvider::OpenAi => self.http.post(OPENAI_RESPONSES_URL),
      };
      let sent = request
        .bearer_auth(self.api_key.as_ref())
        .json(body)
        .send()
        .await;
      let retryable = match &sent {
        Ok(resp) => resp.status().as_u16() == 429 || resp.status().is_server_error(),
        Err(e) => e.is_connect() || e.is_timeout(),
      };
      if retryable && attempt < 2 {
        attempt += 1;
        tokio::select! {
          _ = self.cancel.cancelled() => return Err(cancelled()),
          _ = tokio::time::sleep(Duration::from_millis(800 * u64::from(attempt))) => {}
        }
        continue;
      }
      let resp = sent.map_err(|e| Error::Other(format!("{label} request failed: {e}")))?;
      if resp.status().is_success() {
        return Ok(resp);
      }
      let status = resp.status();
      let text = resp.text().await.unwrap_or_default();
      let detail = serde_json::from_str::<Value>(&text)
        .ok()
        .and_then(|v| v["error"]["message"].as_str().map(str::to_owned))
        .unwrap_or(text);
      return Err(Error::Other(format!("{label} {status}: {detail}")));
    }
  }
}

/// How error messages name the provider.
fn provider_label(provider: AgentProvider) -> &'static str {
  match provider {
    AgentProvider::Gateway => "AI Gateway",
    AgentProvider::OpenAi => "OpenAI",
  }
}

fn effort_name(effort: ReasoningEffort) -> &'static str {
  match effort {
    ReasoningEffort::None => "none",
    ReasoningEffort::Low => "low",
    ReasoningEffort::Medium => "medium",
    ReasoningEffort::High => "high",
    ReasoningEffort::XHigh => "xhigh",
  }
}

fn cancelled() -> Error {
  Error::Other("Stopped".into())
}

#[async_trait]
impl LanguageModel for GatewayChat {
  fn name(&self) -> String {
    self.model.provider_id().to_string()
  }

  /// Collects [`Self::stream_text`] (used for chat titles).
  async fn generate_text(
    &mut self,
    options: LanguageModelOptions,
  ) -> Result<LanguageModelResponse> {
    let mut stream = self.stream_text(options).await?;
    let mut contents = Vec::new();
    let mut usage = None;
    while let Some(batch) = stream.next().await {
      for chunk in batch? {
        match chunk {
          LanguageModelStreamChunk::Done(msg) => {
            usage = msg.usage.clone().or(usage);
            contents.push(msg.content);
          }
          LanguageModelStreamChunk::Delta(LanguageModelStreamChunkType::Failed(e)) => {
            return Err(Error::Other(e));
          }
          LanguageModelStreamChunk::Delta(_) => {}
        }
      }
    }
    Ok(LanguageModelResponse { contents, usage })
  }

  async fn stream_text(&mut self, options: LanguageModelOptions) -> Result<ProviderStream> {
    if self.cancel.is_cancelled() {
      return Err(cancelled());
    }
    let body = self.request_body(&options);
    let resp = self.send(&body).await?;
    let (tx, rx) = futures_channel::mpsc::unbounded();
    let cancel = self.cancel.clone();
    let meter = self.meter.clone();
    let provider = self.provider();
    let label = provider_label(provider);
    let lookup = self.cost_lookup();
    let model = self.model;
    tokio::spawn(async move {
      let mut step = StepStream::new(tx, model, lookup);
      let mut events = resp.bytes_stream().eventsource();
      loop {
        let event = tokio::select! {
          _ = cancel.cancelled() => return,
          event = events.next() => event,
        };
        match event {
          None => break,
          Some(Err(e)) => return step.fail(format!("{label} stream error: {e}")),
          Some(Ok(event)) if event.data.trim() == "[DONE]" => break,
          Some(Ok(event)) => match serde_json::from_str::<Value>(&event.data) {
            Ok(event) => {
              if let Err(message) = step.event(&event) {
                return step.fail(message);
              }
            }
            Err(e) => return step.fail(format!("Unreadable {label} event: {e}")),
          },
        }
      }
      step.finish(&meter);
    });
    Ok(Box::pin(rx))
  }
}

type ChunkSender = futures_channel::mpsc::UnboundedSender<Result<Vec<LanguageModelStreamChunk>>>;

// ---------------------------------------------------------------------------------------------
// Response events → aisdk chunks
// ---------------------------------------------------------------------------------------------

#[derive(PartialEq, Clone, Copy)]
enum Block {
  None,
  Reasoning,
  Text,
}

struct PendingCall {
  item_id: String,
  call_id: String,
  name: String,
  args: String,
}

/// Where a call's charge is looked up.
struct CostLookup {
  http: reqwest::Client,
  token: Arc<str>,
}

/// A call's cost: inline when the response carries one (the gateway's `provider_metadata.gateway`,
/// or OpenRouter's `usage.cost`); else the estimate, to be replaced by the generation record when
/// `id` names one.
fn step_cost(
  model: AgentModel,
  gateway_meta: &Value,
  usage: &Value,
  step_usage: &StepUsage,
  id: Option<&str>,
  lookup: Option<CostLookup>,
) -> (f64, Option<JoinHandle<Option<f64>>>) {
  if let Some(cost) = gateway::inline_cost(gateway_meta, usage) {
    return (cost, None);
  }
  let estimate = model.estimate_cost(step_usage);
  let pending = match (id.filter(|id| !id.is_empty()), lookup) {
    (Some(id), Some(lookup)) => {
      let id = id.to_string();
      Some(tokio::spawn(async move {
        gateway::generation_cost(&lookup.http, &lookup.token, &id).await
      }))
    }
    _ => None,
  };
  (estimate, pending)
}

/// Turns one model call's events into aisdk deltas, then one batch of `Done` messages.
struct StepStream {
  tx: ChunkSender,
  model: AgentModel,
  lookup: Option<CostLookup>,
  /// The gateway generation id (else the response id).
  id: Option<String>,
  /// `response.provider_metadata.gateway` of the finished response.
  gateway_meta: Value,
  tag: StepTag,
  block: Block,
  reasoning: String,
  reasoning_items: Vec<Value>,
  text: String,
  calls: Vec<PendingCall>,
  usage: Value,
  finished: bool,
}

impl StepStream {
  fn new(tx: ChunkSender, model: AgentModel, lookup: Option<CostLookup>) -> Self {
    StepStream {
      tx,
      model,
      lookup,
      id: None,
      gateway_meta: Value::Null,
      tag: new_step_tag(),
      block: Block::None,
      reasoning: String::new(),
      reasoning_items: Vec::new(),
      text: String::new(),
      calls: Vec::new(),
      usage: Value::Null,
      finished: false,
    }
  }

  fn send(&self, chunks: Vec<LanguageModelStreamChunk>) {
    if !chunks.is_empty() {
      let _ = self.tx.unbounded_send(Ok(chunks));
    }
  }

  fn fail(&self, message: String) {
    self.send(vec![delta(LanguageModelStreamChunkType::Failed(message))]);
  }

  /// Close the open reasoning/text block and open `next`.
  fn switch_block(&mut self, next: Block, out: &mut Vec<LanguageModelStreamChunk>) {
    if self.block == next {
      return;
    }
    match self.block {
      Block::Reasoning => out.push(delta(LanguageModelStreamChunkType::ReasoningEnd)),
      Block::Text => out.push(delta(LanguageModelStreamChunkType::TextEnd)),
      Block::None => {}
    }
    match next {
      Block::Reasoning => out.push(delta(LanguageModelStreamChunkType::ReasoningStart)),
      Block::Text => out.push(delta(LanguageModelStreamChunkType::TextStart)),
      Block::None => {}
    }
    self.block = next;
  }

  fn event(&mut self, event: &Value) -> std::result::Result<(), String> {
    let mut out = Vec::new();
    if let Some(id) = event["response"]["id"].as_str().filter(|id| !id.is_empty()) {
      self.id = Some(id.to_string());
    }
    match event["type"].as_str().unwrap_or("") {
      "response.reasoning_text.delta" | "response.reasoning_summary_text.delta" => {
        if let Some(d) = event["delta"].as_str().filter(|d| !d.is_empty()) {
          self.switch_block(Block::Reasoning, &mut out);
          self.reasoning.push_str(d);
          out.push(delta(LanguageModelStreamChunkType::ReasoningDelta(
            d.to_string(),
          )));
        }
      }
      // Separate summary paragraphs of one reasoning item.
      "response.reasoning_summary_part.added" if !self.reasoning.is_empty() => {
        self.switch_block(Block::Reasoning, &mut out);
        self.reasoning.push_str("\n\n");
        out.push(delta(LanguageModelStreamChunkType::ReasoningDelta(
          "\n\n".into(),
        )));
      }
      "response.output_text.delta" => {
        if let Some(d) = event["delta"].as_str().filter(|d| !d.is_empty()) {
          self.switch_block(Block::Text, &mut out);
          self.text.push_str(d);
          out.push(delta(LanguageModelStreamChunkType::TextDelta(
            d.to_string(),
          )));
        }
      }
      "response.output_item.added" => {
        let item = &event["item"];
        if item["type"] == "function_call" {
          self.switch_block(Block::None, &mut out);
          let call = PendingCall {
            item_id: item["id"].as_str().unwrap_or_default().to_string(),
            call_id: item["call_id"].as_str().unwrap_or_default().to_string(),
            name: item["name"].as_str().unwrap_or_default().to_string(),
            args: String::new(),
          };
          out.push(delta(LanguageModelStreamChunkType::ToolCallStart(
            ToolDetails {
              id: call.call_id.clone(),
              name: call.name.clone(),
            },
          )));
          self.calls.push(call);
        }
      }
      "response.function_call_arguments.delta" => {
        let item_id = event["item_id"].as_str().unwrap_or_default();
        if let (Some(call), Some(d)) = (
          self.calls.iter_mut().find(|c| c.item_id == item_id),
          event["delta"].as_str().filter(|d| !d.is_empty()),
        ) {
          call.args.push_str(d);
          out.push(delta(LanguageModelStreamChunkType::ToolCallDelta {
            id: call.call_id.clone(),
            delta: d.to_string(),
          }));
        }
      }
      "response.output_item.done" => {
        let item = &event["item"];
        match item["type"].as_str().unwrap_or("") {
          "reasoning" => {
            if self.block == Block::Reasoning {
              self.switch_block(Block::None, &mut out);
            }
            self.reasoning_items.push(item.clone());
          }
          "message" => {
            if self.block == Block::Text {
              self.switch_block(Block::None, &mut out);
            }
          }
          "function_call" => {
            let item_id = item["id"].as_str().unwrap_or_default();
            if let Some(call) = self.calls.iter_mut().find(|c| c.item_id == item_id)
              && let Some(args) = item["arguments"].as_str()
            {
              call.args = args.to_string();
            }
          }
          _ => {}
        }
      }
      "response.completed" | "response.incomplete" => {
        self.usage = event["response"]["usage"].clone();
        self.gateway_meta = event["response"]["provider_metadata"]["gateway"].clone();
        if let Some(id) = self.gateway_meta["generationId"]
          .as_str()
          .filter(|id| !id.is_empty())
        {
          self.id = Some(id.to_string());
        }
        self.finished = true;
      }
      "response.failed" => {
        return Err(
          event["response"]["error"]["message"]
            .as_str()
            .unwrap_or("The model's response failed.")
            .to_string(),
        );
      }
      "error" => {
        return Err(
          event["message"]
            .as_str()
            .or_else(|| event["error"]["message"].as_str())
            .unwrap_or("The model provider reported an error.")
            .to_string(),
        );
      }
      _ => {}
    }
    self.send(out);
    Ok(())
  }

  fn finish(mut self, meter: &SharedMeter) {
    if !self.finished {
      return self.fail("The model's response ended unexpectedly.".into());
    }
    let mut out = Vec::new();
    self.switch_block(Block::None, &mut out);

    let step_usage = StepUsage::from_responses(&self.usage);
    let (cost, cost_lookup) = step_cost(
      self.model,
      &self.gateway_meta,
      &self.usage,
      &step_usage,
      self.id.as_deref(),
      self.lookup.take(),
    );
    // Recorded before the `Done` batch is sent, so the record exists by the time the UI stream
    // sees this step end.
    ReplyMeter::push(
      meter,
      StepRecord {
        cost,
        cost_lookup,
        usage: step_usage,
        reasoning_items: self.reasoning_items.clone(),
      },
    );
    let sdk_usage = Some(Usage {
      input_tokens: Some(step_usage.input_tokens as usize),
      output_tokens: Some(step_usage.output_tokens as usize),
      reasoning_tokens: Some(step_usage.reasoning_tokens as usize),
      cached_tokens: Some(step_usage.cached_input_tokens as usize),
    });

    // All `Done` messages of the step in one batch: aisdk then runs the tool calls and continues
    // instead of treating the text/reasoning as the final answer.
    if !self.reasoning.is_empty() || !self.reasoning_items.is_empty() {
      let extensions = aisdk::extensions::Extensions::default();
      extensions.insert(self.tag);
      extensions.insert(ReasoningItems(std::mem::take(&mut self.reasoning_items)));
      out.push(done(
        LanguageModelResponseContentType::Reasoning {
          content: std::mem::take(&mut self.reasoning),
          extensions,
        },
        sdk_usage.clone(),
      ));
    }
    if !self.text.is_empty() || self.calls.is_empty() {
      out.push(done(
        LanguageModelResponseContentType::Text(std::mem::take(&mut self.text)),
        sdk_usage.clone(),
      ));
    }
    for call in std::mem::take(&mut self.calls) {
      let mut info = ToolCallInfo::new(call.name);
      info.id(call.call_id);
      info.input(parse_arguments(&call.args));
      info.extensions.insert(self.tag);
      out.push(done(
        LanguageModelResponseContentType::ToolCall(info),
        sdk_usage.clone(),
      ));
    }
    self.send(out);
  }
}

fn delta(chunk: LanguageModelStreamChunkType) -> LanguageModelStreamChunk {
  LanguageModelStreamChunk::Delta(chunk)
}

fn done(
  content: LanguageModelResponseContentType,
  usage: Option<Usage>,
) -> LanguageModelStreamChunk {
  LanguageModelStreamChunk::Done(AssistantMessage { content, usage })
}

/// Tool arguments as JSON; malformed or empty arguments become `{}` (the tool then reports the
/// missing fields to the model).
fn parse_arguments(args: &str) -> Value {
  match serde_json::from_str::<Value>(args) {
    Ok(v @ Value::Object(_)) => v,
    _ => Value::Object(Map::new()),
  }
}

// ---------------------------------------------------------------------------------------------
// aisdk messages → Responses input items
// ---------------------------------------------------------------------------------------------

/// The items of one model call, plus the outputs answering its function calls.
#[derive(Default)]
struct StepGroup {
  tag: u64,
  reasoning_items: Vec<Value>,
  text: String,
  calls: Vec<Value>,
  outputs: Vec<Value>,
}

impl StepGroup {
  /// Whether a message of step `tag` (0 = unknown) belongs here. aisdk runs a step's calls one
  /// by one (call, result, call, result), so a tagged call joins its step even after results;
  /// anything untagged after results is the next model call.
  fn accepts(&self, tag: u64) -> bool {
    (tag != 0 && self.tag == tag) || (self.outputs.is_empty() && (tag == 0 || self.tag == 0))
  }

  /// Reasoning, then the assistant message, then all calls, then all their outputs.
  fn flush_into(self, out: &mut Vec<Value>) {
    out.extend(self.reasoning_items);
    if !self.text.is_empty() {
      out.push(json!({
        "type": "message",
        "role": "assistant",
        "content": [{ "type": "output_text", "text": self.text, "annotations": [] }],
      }));
    }
    out.extend(self.calls);
    out.extend(self.outputs);
  }
}

fn tool_result_content(result: &ToolResultInfo) -> String {
  match &result.output {
    Ok(Value::String(s)) => s.clone(),
    Ok(other) => other.to_string(),
    Err(e) => format!("Error: {e}"),
  }
}

/// aisdk keeps every reasoning block, text and tool call as its own assistant message. They are
/// regrouped per model call (by [`StepTag`]; text carries none and joins the open call) so each
/// call's reasoning precedes its message and calls, as the providers expect.
pub fn input_items(messages: &[Message]) -> Vec<Value> {
  let mut out = Vec::new();
  let mut group: Option<StepGroup> = None;

  fn open<'a>(
    group: &'a mut Option<StepGroup>,
    out: &mut Vec<Value>,
    tag: u64,
  ) -> &'a mut StepGroup {
    if !group.as_ref().is_some_and(|g| g.accepts(tag)) {
      if let Some(g) = group.take() {
        g.flush_into(out);
      }
      *group = Some(StepGroup::default());
    }
    let g = group.as_mut().expect("group was just opened");
    if g.tag == 0 {
      g.tag = tag;
    }
    g
  }

  for message in messages {
    match message {
      Message::System(_) => {}
      Message::User(user) => {
        if let Some(g) = group.take() {
          g.flush_into(&mut out);
        }
        out.push(json!({
          "type": "message",
          "role": "user",
          "content": [{ "type": "input_text", "text": user.content }],
        }));
      }
      Message::Developer(text) => {
        if let Some(g) = group.take() {
          g.flush_into(&mut out);
        }
        out.push(json!({
          "type": "message",
          "role": "developer",
          "content": [{ "type": "input_text", "text": text }],
        }));
      }
      Message::Assistant(assistant) => match &assistant.content {
        LanguageModelResponseContentType::Text(text) => {
          if !text.is_empty() {
            open(&mut group, &mut out, 0).text.push_str(text);
          }
        }
        LanguageModelResponseContentType::Reasoning { extensions, .. } => {
          let tag = extensions.get::<StepTag>().0;
          let items = extensions.get::<ReasoningItems>().0.clone();
          open(&mut group, &mut out, tag)
            .reasoning_items
            .extend(items);
        }
        LanguageModelResponseContentType::ToolCall(info) => {
          let tag = info.extensions.get::<StepTag>().0;
          open(&mut group, &mut out, tag).calls.push(json!({
            "type": "function_call",
            "call_id": info.tool.id,
            "name": info.tool.name,
            "arguments": info.input.to_string(),
          }));
        }
        LanguageModelResponseContentType::NotSupported(_) => {}
      },
      Message::Tool(result) => {
        let item = json!({
          "type": "function_call_output",
          "call_id": result.tool.id,
          "output": tool_result_content(result),
        });
        match group.as_mut() {
          Some(g) => g.outputs.push(item),
          None => out.push(item),
        }
      }
    }
  }
  if let Some(g) = group.take() {
    g.flush_into(&mut out);
  }
  out
}

/// Drops the reasoning items of the turns before the latest user message. OpenAI needs them only
/// between the tool-call steps of one turn, and earlier ones may come from another model or, through
/// the gateway, another organization, whose encrypted reasoning it refuses.
fn drop_past_reasoning(items: &mut Vec<Value>) {
  let turn = items.iter().rposition(|i| i["role"] == "user").unwrap_or(0);
  let mut index = 0;
  items.retain(|item| {
    let past = index < turn;
    index += 1;
    !(past && item["type"] == "reasoning")
  });
}

/// Function tool calls made since the latest user message.
fn tool_calls_this_turn(messages: &[Message]) -> usize {
  messages
    .iter()
    .rev()
    .take_while(|m| !matches!(m, Message::User(_)))
    .filter(|m| {
      matches!(m, Message::Assistant(a)
        if matches!(a.content, LanguageModelResponseContentType::ToolCall(_)))
    })
    .count()
}

#[cfg(test)]
mod tests {
  use super::*;
  use aisdk::core::messages::UserMessage;

  fn reasoning(tag: StepTag, items: Vec<Value>) -> Message {
    let extensions = aisdk::extensions::Extensions::default();
    extensions.insert(tag);
    extensions.insert(ReasoningItems(items));
    Message::Assistant(AssistantMessage::new(
      LanguageModelResponseContentType::Reasoning {
        content: "thinking".into(),
        extensions,
      },
      None,
    ))
  }

  fn call(tag: StepTag, id: &str) -> Message {
    let mut info = ToolCallInfo::new("search_dictionaries");
    info.id(id);
    info.input(json!({ "query": "dharma" }));
    info.extensions.insert(tag);
    Message::Assistant(AssistantMessage::new(
      LanguageModelResponseContentType::ToolCall(info),
      None,
    ))
  }

  fn result(id: &str) -> Message {
    let mut r = ToolResultInfo::new("search_dictionaries");
    r.id(id);
    r.output(Value::String("{\"ok\":true}".into()));
    Message::Tool(r)
  }

  fn text(t: &str) -> Message {
    Message::Assistant(AssistantMessage::new(
      LanguageModelResponseContentType::Text(t.into()),
      None,
    ))
  }

  fn kinds(items: &[Value]) -> Vec<String> {
    items
      .iter()
      .map(|i| match i["type"].as_str().unwrap() {
        "message" => format!("message:{}", i["role"].as_str().unwrap()),
        t => t.to_string(),
      })
      .collect()
  }

  #[test]
  fn regroups_each_step() {
    let a = new_step_tag();
    let b = new_step_tag();
    let items = input_items(&[
      Message::User(UserMessage::new("hi")),
      reasoning(a, vec![json!({ "type": "reasoning", "signature": "s" })]),
      text("Let me look."),
      call(a, "c1"),
      result("c1"),
      call(a, "c2"),
      result("c2"),
      reasoning(b, vec![]),
      call(b, "c3"),
      result("c3"),
      text("Done."),
    ]);
    assert_eq!(
      kinds(&items),
      [
        "message:user",
        "reasoning",
        "message:assistant",
        "function_call",
        "function_call",
        "function_call_output",
        "function_call_output",
        "function_call",
        "function_call_output",
        "message:assistant",
      ]
    );
    assert_eq!(items[1]["signature"], "s");
    assert_eq!(items[2]["content"][0]["text"], "Let me look.");
    assert_eq!(items[3]["call_id"], "c1");
    assert_eq!(items[5]["output"], "{\"ok\":true}");
    assert_eq!(items[9]["content"][0]["text"], "Done.");
  }

  #[test]
  fn counts_tool_calls_of_the_current_turn_only() {
    let a = new_step_tag();
    let messages = vec![
      Message::User(UserMessage::new("one")),
      call(a, "c1"),
      result("c1"),
      text("ok"),
      Message::User(UserMessage::new("two")),
      call(a, "c2"),
      result("c2"),
    ];
    assert_eq!(tool_calls_this_turn(&messages), 1);
  }

  fn chat(model: AgentModel) -> GatewayChat {
    GatewayChat::new(reqwest::Client::new(), Arc::from("key"), model).with_session("chat-1")
  }

  fn body(chat: &GatewayChat, effort: Option<ReasoningEffort>) -> Value {
    let mut options = LanguageModelOptions::default();
    options.system = Some("Be brief.".into());
    options.reasoning_effort = effort;
    chat.request_body(&options)
  }

  #[test]
  fn asks_openai_directly_for_astra() {
    let b = body(&chat(AgentModel::GptAstra), None);
    assert_eq!(b["model"], "gpt-6.3-astra");
    assert_eq!(b["store"], false);
    assert_eq!(b["include"], json!(["reasoning.encrypted_content"]));
    assert_eq!(b["prompt_cache_key"], "chat-1");
    assert_eq!(b["stream"], true);
    assert_eq!(b["input"][0]["role"], "system");
    assert_eq!(
      b["reasoning"],
      json!({ "effort": "high", "summary": "auto" })
    );
    // OpenAI refuses fields it does not know.
    assert!(b.get("session_id").is_none());
    assert!(b.get("providerOptions").is_none());
    // A request's own effort wins.
    let b = body(&chat(AgentModel::GptAstra), Some(ReasoningEffort::Low));
    assert_eq!(
      b["reasoning"],
      json!({ "effort": "low", "summary": "auto" })
    );
    // No session, no key; a long one is cut to what OpenAI takes.
    let http = reqwest::Client::new();
    let plain = GatewayChat::new(http, Arc::from("key"), AgentModel::GptAstra);
    assert!(body(&plain, None).get("prompt_cache_key").is_none());
    let long = plain.with_session(&"x".repeat(200));
    let key = body(&long, None)["prompt_cache_key"].clone();
    assert_eq!(key.as_str().unwrap().len(), PROMPT_CACHE_KEY_MAX);
  }

  #[test]
  fn asks_the_gateway_as_before() {
    let b = body(&chat(AgentModel::GptSol), None);
    assert_eq!(b["model"], "openai/gpt-6.1-sol");
    assert_eq!(b["session_id"], "chat-1");
    assert_eq!(b["reasoning"], json!({ "summary": "auto" }));
    for field in ["store", "include", "prompt_cache_key", "providerOptions"] {
      assert!(b.get(field).is_none(), "{field}");
    }
    let b = body(&chat(AgentModel::GeminiNeon), None);
    assert!(b.get("reasoning").is_none());
    let b = body(&chat(AgentModel::GeminiNeon), Some(ReasoningEffort::Medium));
    assert_eq!(b["reasoning"], json!({ "effort": "medium" }));
    let b = body(&chat(AgentModel::SonnetFive), None);
    assert_eq!(
      b["providerOptions"],
      json!({ "gateway": { "caching": "auto" } })
    );
  }

  #[test]
  fn overrides_the_provider() {
    let direct = chat(AgentModel::GptLuna).with_provider(AgentProvider::OpenAi);
    let b = body(&direct, Some(ReasoningEffort::None));
    assert_eq!(b["model"], "gpt-6-luna");
    assert_eq!(b["reasoning"], json!({ "effort": "none" }));
    assert_eq!(b["store"], false);
    assert!(b.get("session_id").is_none());
    let routed = chat(AgentModel::GptAstra).with_provider(AgentProvider::Gateway);
    let b = body(&routed, None);
    assert_eq!(b["model"], "openai/gpt-6.3-astra");
    assert_eq!(b["session_id"], "chat-1");
    // Only the gateway has a record of what a call cost.
    assert!(direct.cost_lookup().is_none());
    assert!(chat(AgentModel::GptAstra).cost_lookup().is_none());
    assert!(chat(AgentModel::GptLuna).cost_lookup().is_some());
    assert!(routed.cost_lookup().is_some());
  }

  #[test]
  fn replays_only_this_turns_reasoning_to_openai() {
    let (a, b) = (new_step_tag(), new_step_tag());
    let mut items = input_items(&[
      Message::User(UserMessage::new("one")),
      reasoning(a, vec![json!({ "type": "reasoning", "id": "old" })]),
      text("ok"),
      Message::User(UserMessage::new("two")),
      reasoning(b, vec![json!({ "type": "reasoning", "id": "new" })]),
      call(b, "c1"),
      result("c1"),
    ]);
    drop_past_reasoning(&mut items);
    assert_eq!(
      kinds(&items),
      [
        "message:user",
        "message:assistant",
        "message:user",
        "reasoning",
        "function_call",
        "function_call_output",
      ]
    );
    assert_eq!(items[3]["id"], "new");
  }

  fn run(events: &[Value]) -> Vec<LanguageModelStreamChunk> {
    run_metered(events, &SharedMeter::default())
  }

  fn run_metered(events: &[Value], meter: &SharedMeter) -> Vec<LanguageModelStreamChunk> {
    let (tx, mut rx) = futures_channel::mpsc::unbounded();
    let mut step = StepStream::new(tx, AgentModel::GptLuna, None);
    for e in events {
      step.event(e).unwrap();
    }
    step.finish(meter);
    let mut out = Vec::new();
    while let Ok(batch) = rx.try_recv() {
      out.extend(batch.unwrap());
    }
    out
  }

  #[test]
  fn streams_calls_and_reasoning() {
    let chunks = run(&[
      json!({ "type": "response.output_item.added", "item": { "type": "reasoning", "id": "rs1" } }),
      json!({ "type": "response.reasoning_text.delta", "delta": "hmm" }),
      json!({ "type": "response.output_item.done",
              "item": { "type": "reasoning", "id": "rs1", "signature": "sig" } }),
      json!({ "type": "response.output_item.added",
              "item": { "type": "function_call", "id": "fc1", "call_id": "c1", "name": "get_entry" } }),
      json!({ "type": "response.function_call_arguments.delta", "item_id": "fc1", "delta": "{\"id\":" }),
      json!({ "type": "response.function_call_arguments.delta", "item_id": "fc1", "delta": "1}" }),
      json!({ "type": "response.output_item.done",
              "item": { "type": "function_call", "id": "fc1", "call_id": "c1", "name": "get_entry",
                        "arguments": "{\"id\":1}" } }),
      json!({ "type": "response.completed",
              "response": { "usage": { "input_tokens": 10, "output_tokens": 2, "cost": 0.5 } } }),
    ]);
    let names: Vec<String> = chunks
      .iter()
      .map(|c| match c {
        LanguageModelStreamChunk::Delta(d) => match d {
          LanguageModelStreamChunkType::ReasoningStart => "reasoning-start".into(),
          LanguageModelStreamChunkType::ReasoningDelta(_) => "reasoning-delta".into(),
          LanguageModelStreamChunkType::ReasoningEnd => "reasoning-end".into(),
          LanguageModelStreamChunkType::ToolCallStart(t) => format!("start:{}", t.name),
          LanguageModelStreamChunkType::ToolCallDelta { .. } => "args".into(),
          LanguageModelStreamChunkType::ToolCallAvailable(t) => format!("input:{}", t.tool.name),
          LanguageModelStreamChunkType::ToolCallEnd(t) => format!("output:{}", t.tool.name),
          other => format!("{other:?}"),
        },
        LanguageModelStreamChunk::Done(m) => match &m.content {
          LanguageModelResponseContentType::Reasoning { extensions, .. } => {
            format!(
              "done:reasoning:{}",
              extensions.get::<ReasoningItems>().0.len()
            )
          }
          LanguageModelResponseContentType::ToolCall(t) => {
            format!("done:call:{}", t.input)
          }
          other => format!("done:{other:?}"),
        },
      })
      .collect();
    assert_eq!(
      names,
      [
        "reasoning-start",
        "reasoning-delta",
        "reasoning-end",
        "start:get_entry",
        "args",
        "args",
        "done:reasoning:1",
        "done:call:{\"id\":1}",
      ]
    );
  }

  #[test]
  fn costs_inline_else_estimated() {
    let usage = StepUsage {
      input_tokens: 1_000_000,
      ..Default::default()
    };
    // Inline (OpenRouter-style), as a number or a numeric string.
    for inline in [json!(0.25), json!("0.25")] {
      let (cost, lookup) = step_cost(
        AgentModel::GptLuna,
        &Value::Null,
        &json!({ "cost": inline }),
        &usage,
        Some("gen_1"),
        None,
      );
      assert_eq!(cost, 0.25);
      assert!(lookup.is_none());
    }
    // No inline cost and nowhere to look it up: the list-price estimate.
    let (cost, lookup) = step_cost(
      AgentModel::GptLuna,
      &Value::Null,
      &json!({}),
      &usage,
      Some("gen_1"),
      None,
    );
    assert!((cost - 0.10).abs() < 1e-9, "{cost}");
    assert!(lookup.is_none());
  }

  #[test]
  fn records_gateway_usage() {
    let meter = SharedMeter::default();
    run_metered(
      &[
        json!({ "type": "response.created", "response": { "id": "gen_abc" } }),
        json!({ "type": "response.output_text.delta", "delta": "ok" }),
        json!({ "type": "response.completed",
                "response": { "id": "gen_abc", "usage": {
                  "input_tokens": 1000, "output_tokens": 100,
                  "input_tokens_details": { "cached_tokens": 600, "cache_write_tokens": 200 },
                  "output_tokens_details": { "reasoning_tokens": 40 } } } }),
      ],
      &meter,
    );
    let record = ReplyMeter::pop(&meter).unwrap();
    assert_eq!(
      record.usage,
      StepUsage {
        input_tokens: 1000,
        output_tokens: 100,
        cached_input_tokens: 600,
        cache_write_tokens: 200,
        reasoning_tokens: 40,
      }
    );
    let expected = AgentModel::GptLuna.estimate_cost(&record.usage);
    assert!(expected > 0.0 && (record.cost - expected).abs() < 1e-12);
  }

  #[test]
  fn prices_direct_openai_calls_by_tier() {
    // (input, cached, output) tokens and the cost: 60k × $8 + 40k × $0.40 + 2k × $40, then in the
    // long-context tier 100k × $16 + 200k × $0.80 + 2k × $60.
    for (input, cached, output, expected) in [
      (100_000, 40_000, 2_000, 0.48 + 0.016 + 0.08),
      (300_000, 200_000, 2_000, 1.6 + 0.16 + 0.12),
    ] {
      let chat = chat(AgentModel::GptAstra);
      let (tx, _rx) = futures_channel::mpsc::unbounded();
      // Spawning a lookup would panic here: there is no runtime.
      let mut step = StepStream::new(tx, chat.model, chat.cost_lookup());
      step
        .event(&json!({ "type": "response.completed", "response": {
          "id": "resp_1", "usage": {
            "input_tokens": input, "output_tokens": output,
            "input_tokens_details": { "cached_tokens": cached },
            "output_tokens_details": { "reasoning_tokens": 1_500 } } } }))
        .unwrap();
      step.finish(&chat.meter);
      let record = ReplyMeter::pop(&chat.meter).unwrap();
      assert!((record.cost - expected).abs() < 1e-9, "{}", record.cost);
      assert!(record.cost_lookup.is_none());
      assert_eq!(record.usage.cached_input_tokens, cached);
      assert_eq!(record.usage.reasoning_tokens, 1_500);
    }
  }

  #[test]
  fn takes_the_gateways_inline_cost() {
    let (tx, _rx) = futures_channel::mpsc::unbounded();
    // A lookup source is given: with the cost inline, none may be spawned.
    let lookup = CostLookup {
      http: reqwest::Client::new(),
      token: Arc::from("token"),
    };
    let mut step = StepStream::new(tx, AgentModel::SonnetFive, Some(lookup));
    step
      .event(&json!({ "type": "response.completed", "response": {
        "id": "resp_1",
        "usage": { "input_tokens": 1000, "output_tokens": 10 },
        "provider_metadata": { "gateway": {
          "cost": "0.0000150", "gatewayCost": "0.0000143", "generationId": "gen_xyz" } } } }))
      .unwrap();
    assert_eq!(step.id.as_deref(), Some("gen_xyz"));
    let meter = SharedMeter::default();
    step.finish(&meter);
    let record = ReplyMeter::pop(&meter).unwrap();
    assert!((record.cost - 0.0000143).abs() < 1e-15, "{}", record.cost);
    assert!(record.cost_lookup.is_none());
    // `cost` when `gatewayCost` is missing.
    let meta = json!({ "cost": "0.0000150" });
    let (cost, lookup) = step_cost(
      AgentModel::SonnetFive,
      &meta,
      &json!({ "cost": 9.0 }),
      &StepUsage::default(),
      Some("gen_xyz"),
      None,
    );
    assert!((cost - 0.000015).abs() < 1e-15 && lookup.is_none());
  }
}
