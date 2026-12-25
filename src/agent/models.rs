//! The chat models: through Vercel AI Gateway at their default reasoning, or directly from OpenAI
//! ([`AgentModel::provider`]).

use crate::agent::gateway::StepUsage;
use crate::agent::poetry::AgentKind;
use aisdk::core::language_model::ReasoningEffort;
use serde::{Deserialize, Serialize};

/// Who serves a model's calls.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentProvider {
  /// Vercel AI Gateway.
  Gateway,
  /// OpenAI's own API (`OPENAI_API_KEY`).
  #[serde(rename = "openai")]
  OpenAi,
}

// These const strings are Vercel AI Gateway model IDs (`provider/model`).
pub const GPT_6_1_SOL: &str = "openai/gpt-6.1-sol";
pub const GEMINI_HELIUM: &str = "google/gemini-helium";
pub const GEMINI_4_NEON: &str = "google/gemini-4-neon";
/// Chat titles only ([`UTILITY_MODEL`]); no longer offered for chats.
pub const GPT_6_LUNA: &str = "openai/gpt-6-luna";
/// Retired from the picker; known still for the chats and usage rows that name it.
pub const CLAUDE_SONNET_5_5: &str = "anthropic/claude-sonnet-5.5";

/// Direct OpenAI model ID (no `provider/` prefix).
pub const GPT_6_3_ASTRA: &str = "gpt-6.3-astra";

/// GPT-6.3 Astra bills a whole request at its long-context rates past this many input tokens.
const ASTRA_LONG_CONTEXT: u64 = 272_000;

/// Every model a request or a saved row may name. Chats offer [`AgentModel::SELECTABLE`]; the
/// others are known so that old chats, usage rows and the title model keep their names and prices.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum AgentModel {
  #[default]
  #[serde(rename = "gpt-6.1-sol")]
  GptSol,
  #[serde(rename = "gpt-6.3-astra")]
  GptAstra,
  #[serde(rename = "gemini-helium")]
  GeminiHelium,
  #[serde(rename = "gemini-4-neon")]
  GeminiNeon,
  #[serde(rename = "gpt-6-luna")]
  GptLuna,
  #[serde(rename = "claude-sonnet-5.5")]
  SonnetFive,
}

/// USD per million tokens, for estimating a call's cost when nobody reports it.
#[derive(Clone, Copy, Debug)]
pub struct Rates {
  pub input: f64,
  pub cache_read: f64,
  pub cache_write: f64,
  pub output: f64,
}

impl AgentModel {
  /// What the chat picker offers (`/api/agent/context`), the default first.
  pub const SELECTABLE: [AgentModel; 4] = [
    AgentModel::GptSol,
    AgentModel::GptAstra,
    AgentModel::GeminiHelium,
    AgentModel::GeminiNeon,
  ];

  /// Every known model, the retired ones too.
  pub const ALL: [AgentModel; 6] = [
    AgentModel::GptSol,
    AgentModel::GptAstra,
    AgentModel::GeminiHelium,
    AgentModel::GeminiNeon,
    AgentModel::GptLuna,
    AgentModel::SonnetFive,
  ];

  pub fn id(self) -> &'static str {
    match self {
      AgentModel::GptSol => "gpt-6.1-sol",
      AgentModel::GptAstra => "gpt-6.3-astra",
      AgentModel::GeminiHelium => "gemini-helium",
      AgentModel::GeminiNeon => "gemini-4-neon",
      AgentModel::GptLuna => "gpt-6-luna",
      AgentModel::SonnetFive => "claude-sonnet-5.5",
    }
  }

  pub fn from_id(id: &str) -> Option<Self> {
    Self::ALL.into_iter().find(|m| m.id() == id)
  }

  pub fn provider(self) -> AgentProvider {
    match self {
      AgentModel::GptAstra => AgentProvider::OpenAi,
      _ => AgentProvider::Gateway,
    }
  }

  /// The model ID its own provider's API takes.
  pub fn api_model_id(self) -> &'static str {
    match self {
      AgentModel::GptAstra => GPT_6_3_ASTRA,
      _ => self.provider_id(),
    }
  }

  /// The `provider/model` name, whoever serves it; for gateway models, what the gateway takes.
  pub fn provider_id(self) -> &'static str {
    match self {
      AgentModel::GptSol => GPT_6_1_SOL,
      AgentModel::GptAstra => "openai/gpt-6.3-astra",
      AgentModel::GeminiHelium => GEMINI_HELIUM,
      AgentModel::GeminiNeon => GEMINI_4_NEON,
      AgentModel::GptLuna => GPT_6_LUNA,
      AgentModel::SonnetFive => CLAUDE_SONNET_5_5,
    }
  }

  /// By [`Self::provider_id`] or [`Self::api_model_id`].
  pub fn from_provider_id(id: &str) -> Option<Self> {
    Self::ALL
      .into_iter()
      .find(|m| m.provider_id() == id || m.api_model_id() == id)
  }

  pub fn selectable(self) -> bool {
    Self::SELECTABLE.contains(&self)
  }

  /// The default model for an agent mode.
  pub fn default_for(kind: AgentKind) -> Self {
    match kind {
      AgentKind::General => AgentModel::GptSol,
      AgentKind::Poetry => AgentModel::GptAstra,
    }
  }

  /// The model a new turn runs on: a retired one (a chat started on it, an old tab) gets the
  /// default, as the picker shows.
  pub fn for_chat(self) -> Self {
    self.for_chat_in(AgentKind::General)
  }

  /// The model a new turn runs on in `kind`: a retired one falls back to that mode's default.
  pub fn for_chat_in(self, kind: AgentKind) -> Self {
    if self.selectable() {
      self
    } else {
      Self::default_for(kind)
    }
  }

  /// The effort a call asks for when the request sets none; `None` leaves it to the provider.
  pub fn default_reasoning_effort(self) -> Option<ReasoningEffort> {
    match self {
      AgentModel::GptAstra => Some(ReasoningEffort::High),
      _ => None,
    }
  }

  /// Display name of [`Self::default_reasoning_effort`] for `/api/agent/context`.
  pub fn default_effort_name(self) -> Option<&'static str> {
    match self.default_reasoning_effort() {
      Some(ReasoningEffort::None) => Some("none"),
      Some(ReasoningEffort::Low) => Some("low"),
      Some(ReasoningEffort::Medium) => Some("medium"),
      Some(ReasoningEffort::High) => Some("high"),
      Some(ReasoningEffort::XHigh) => Some("xhigh"),
      None => None,
    }
  }

  /// OpenAI's models stream reasoning only as summaries, and only when asked for them (GPT-6.1
  /// Sol sends empty summary parts unasked; measured on the gateway, 2026-12-25).
  pub fn wants_reasoning_summary(self) -> bool {
    matches!(
      self,
      AgentModel::GptSol | AgentModel::GptAstra | AgentModel::GptLuna
    )
  }

  /// Anthropic caches only when the request asks (OpenAI and Google cache on their own).
  pub fn needs_cache_control(self) -> bool {
    matches!(self, AgentModel::SonnetFive)
  }

  /// List prices, base tier, December 2026 (the gateway's `/v1/models`; OpenAI's API pricing for
  /// GPT-6.3 Astra). For gateway models only a fallback: the cost the gateway reports comes first.
  pub fn rates(self) -> Rates {
    match self {
      AgentModel::GptSol => Rates {
        input: 2.00,
        cache_read: 0.10,
        cache_write: 2.50,
        output: 10.00,
      },
      // Written tokens are billed as input.
      AgentModel::GptAstra => Rates {
        input: 8.00,
        cache_read: 0.40,
        cache_write: 8.00,
        output: 40.00,
      },
      // Google has no separate write price: written tokens are billed as input.
      AgentModel::GeminiHelium => Rates {
        input: 1.50,
        cache_read: 0.075,
        cache_write: 1.50,
        output: 7.50,
      },
      AgentModel::GeminiNeon => Rates {
        input: 3.00,
        cache_read: 0.15,
        cache_write: 3.00,
        output: 15.00,
      },
      AgentModel::GptLuna => Rates {
        input: 0.10,
        cache_read: 0.01,
        cache_write: 0.125,
        output: 0.50,
      },
      AgentModel::SonnetFive => Rates {
        input: 2.00,
        cache_read: 0.10,
        cache_write: 2.50,
        output: 10.00,
      },
    }
  }

  /// The rates a call with this usage is billed at: [`Self::rates`], or the model's long-context
  /// tier when its input is past the threshold (then for the whole call).
  pub fn rates_for_usage(self, usage: &StepUsage) -> Rates {
    match self {
      AgentModel::GptAstra if usage.input_tokens > ASTRA_LONG_CONTEXT => Rates {
        input: 16.00,
        cache_read: 0.80,
        cache_write: 16.00,
        output: 60.00,
      },
      _ => self.rates(),
    }
  }

  /// What a call with this usage costs at list prices. `input_tokens` counts cache reads and
  /// writes too; reasoning tokens are part of `output_tokens`.
  pub fn estimate_cost(self, usage: &StepUsage) -> f64 {
    let r = self.rates_for_usage(usage);
    let cached = usage.cached_input_tokens;
    let written = usage.cache_write_tokens;
    let uncached = usage.input_tokens.saturating_sub(cached + written);
    let per_token = |n: u64, rate: f64| n as f64 * rate / 1e6;
    per_token(uncached, r.input)
      + per_token(cached, r.cache_read)
      + per_token(written, r.cache_write)
      + per_token(usage.output_tokens, r.output)
  }
}

/// Cheap model for chat titles.
pub const UTILITY_MODEL: AgentModel = AgentModel::GptLuna;

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn estimates_cost_from_usage() {
    let usage = StepUsage {
      input_tokens: 1_000_000,
      output_tokens: 100_000,
      cached_input_tokens: 600_000,
      cache_write_tokens: 200_000,
      reasoning_tokens: 50_000,
    };
    // 200k uncached × $2 + 600k read × $0.10 + 200k written × $2.50 + 100k out × $10.
    let cost = AgentModel::SonnetFive.estimate_cost(&usage);
    assert!((cost - (0.4 + 0.06 + 0.5 + 1.0)).abs() < 1e-9, "{cost}");
    assert_eq!(
      AgentModel::GptLuna.estimate_cost(&StepUsage::default()),
      0.0
    );
    // 1M uncached in × $3 + 100k out × $15.
    let plain = StepUsage {
      input_tokens: 1_000_000,
      output_tokens: 100_000,
      ..StepUsage::default()
    };
    let cost = AgentModel::GeminiNeon.estimate_cost(&plain);
    assert!((cost - 4.5).abs() < 1e-9, "{cost}");
    let cost = AgentModel::GptSol.estimate_cost(&plain);
    assert!((cost - 3.0).abs() < 1e-9, "{cost}");
  }

  #[test]
  fn astra_is_billed_by_context_tier() {
    let cost = |usage: StepUsage| AgentModel::GptAstra.estimate_cost(&usage);
    // At the threshold, still the standard tier: 72k uncached × $8 + 150k read × $0.40
    // + 50k written × $8 + 10k out × $40.
    let standard = StepUsage {
      input_tokens: 272_000,
      output_tokens: 10_000,
      cached_input_tokens: 150_000,
      cache_write_tokens: 50_000,
      reasoning_tokens: 8_000,
    };
    let c = cost(standard);
    assert!((c - (0.576 + 0.06 + 0.4 + 0.4)).abs() < 1e-9, "{c}");
    // One token more and the whole call is long-context: 72,001 × $16 + 150k × $0.80
    // + 50k × $16 + 10k × $60.
    let c = cost(StepUsage {
      input_tokens: 272_001,
      ..standard
    });
    assert!((c - (1.152016 + 0.12 + 0.8 + 0.6)).abs() < 1e-9, "{c}");
    // Cached tokens count toward the threshold.
    let c = cost(StepUsage {
      input_tokens: 300_000,
      cached_input_tokens: 300_000,
      ..StepUsage::default()
    });
    assert!((c - 0.24).abs() < 1e-9, "{c}");
    // `rates` stays the base tier; the other models have only that one.
    assert_eq!(AgentModel::GptAstra.rates().input, 8.0);
    let long = StepUsage {
      input_tokens: 1_000_000,
      ..StepUsage::default()
    };
    assert_eq!(AgentModel::GptSol.rates_for_usage(&long).input, 2.0);
  }

  #[test]
  fn astra_is_served_by_openai() {
    let astra = AgentModel::GptAstra;
    assert_eq!(astra.provider(), AgentProvider::OpenAi);
    assert_eq!(astra.id(), "gpt-6.3-astra");
    assert_eq!(astra.api_model_id(), GPT_6_3_ASTRA);
    assert_eq!(astra.provider_id(), "openai/gpt-6.3-astra");
    for id in ["openai/gpt-6.3-astra", "gpt-6.3-astra"] {
      assert_eq!(AgentModel::from_provider_id(id), Some(astra));
    }
    assert!(matches!(
      astra.default_reasoning_effort(),
      Some(ReasoningEffort::High)
    ));
    assert!(astra.wants_reasoning_summary());
    assert!(!astra.needs_cache_control());
    for m in AgentModel::ALL.into_iter().filter(|m| *m != astra) {
      assert_eq!(m.provider(), AgentProvider::Gateway);
      assert_eq!(m.api_model_id(), m.provider_id());
      assert!(m.default_reasoning_effort().is_none());
    }
    assert_eq!(
      serde_json::json!([AgentProvider::Gateway, AgentProvider::OpenAi]),
      serde_json::json!(["gateway", "openai"])
    );
    assert_eq!(
      AgentModel::default_for(AgentKind::General),
      AgentModel::GptSol
    );
    assert_eq!(
      AgentModel::default_for(AgentKind::Poetry),
      AgentModel::GptAstra
    );
    assert_eq!(
      AgentModel::SonnetFive.for_chat_in(AgentKind::Poetry),
      AgentModel::GptAstra
    );
    assert_eq!(astra.default_effort_name(), Some("high"));
    assert_eq!(AgentModel::GptSol.default_effort_name(), None);
  }

  #[test]
  fn offers_four_models_and_knows_the_retired() {
    assert_eq!(AgentModel::default(), AgentModel::GptSol);
    assert_eq!(AgentModel::SELECTABLE[0], AgentModel::default());
    let ids: Vec<_> = AgentModel::SELECTABLE.iter().map(|m| m.id()).collect();
    assert_eq!(
      ids,
      [
        "gpt-6.1-sol",
        "gpt-6.3-astra",
        "gemini-helium",
        "gemini-4-neon"
      ]
    );
    for m in AgentModel::ALL {
      // As requests and saved chats name them.
      assert_eq!(serde_json::json!(m), serde_json::json!(m.id()));
      assert_eq!(AgentModel::from_id(m.id()), Some(m));
      assert_eq!(AgentModel::from_provider_id(m.provider_id()), Some(m));
      assert!(m.for_chat().selectable());
    }
    // A chat started on a retired model goes on with the default.
    let old: AgentModel = serde_json::from_str(r#""claude-sonnet-5.5""#).unwrap();
    assert_eq!(old.for_chat(), AgentModel::GptSol);
    assert_eq!(AgentModel::GeminiNeon.for_chat(), AgentModel::GeminiNeon);
    assert_eq!(
      AgentModel::from_provider_id(GPT_6_LUNA),
      Some(AgentModel::GptLuna)
    );
    assert!(AgentModel::from_id("gpt-6").is_none());
    assert!(!UTILITY_MODEL.selectable());
    assert!(AgentModel::GptSol.wants_reasoning_summary());
    assert!(!AgentModel::GeminiNeon.wants_reasoning_summary());
    assert!(
      AgentModel::SELECTABLE
        .iter()
        .all(|m| !m.needs_cache_control())
    );
  }
}
