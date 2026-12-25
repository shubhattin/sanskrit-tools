//! The chat models, all through Vercel AI Gateway at their default reasoning.

use crate::agent::gateway::StepUsage;
use serde::{Deserialize, Serialize};

// These const strings are Vercel AI Gateway model IDs (`provider/model`).
pub const GPT_6_1_SOL: &str = "openai/gpt-6.1-sol";
pub const GEMINI_HELIUM: &str = "google/gemini-helium";
pub const GEMINI_4_NEON: &str = "google/gemini-4-neon";
/// Chat titles only ([`UTILITY_MODEL`]); no longer offered for chats.
pub const GPT_6_LUNA: &str = "openai/gpt-6-luna";
/// Retired from the picker; known still for the chats and usage rows that name it.
pub const CLAUDE_SONNET_5_5: &str = "anthropic/claude-sonnet-5.5";

/// Every model a request or a saved row may name. Chats offer [`AgentModel::SELECTABLE`]; the
/// others are known so that old chats, usage rows and the title model keep their names and prices.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum AgentModel {
  #[default]
  #[serde(rename = "gpt-6.1-sol")]
  GptSol,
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
  pub const SELECTABLE: [AgentModel; 3] = [
    AgentModel::GptSol,
    AgentModel::GeminiHelium,
    AgentModel::GeminiNeon,
  ];

  /// Every known model, the retired ones too.
  pub const ALL: [AgentModel; 5] = [
    AgentModel::GptSol,
    AgentModel::GeminiHelium,
    AgentModel::GeminiNeon,
    AgentModel::GptLuna,
    AgentModel::SonnetFive,
  ];

  pub fn id(self) -> &'static str {
    match self {
      AgentModel::GptSol => "gpt-6.1-sol",
      AgentModel::GeminiHelium => "gemini-helium",
      AgentModel::GeminiNeon => "gemini-4-neon",
      AgentModel::GptLuna => "gpt-6-luna",
      AgentModel::SonnetFive => "claude-sonnet-5.5",
    }
  }

  pub fn from_id(id: &str) -> Option<Self> {
    Self::ALL.into_iter().find(|m| m.id() == id)
  }

  /// Vercel AI Gateway model ID.
  pub fn provider_id(self) -> &'static str {
    match self {
      AgentModel::GptSol => GPT_6_1_SOL,
      AgentModel::GeminiHelium => GEMINI_HELIUM,
      AgentModel::GeminiNeon => GEMINI_4_NEON,
      AgentModel::GptLuna => GPT_6_LUNA,
      AgentModel::SonnetFive => CLAUDE_SONNET_5_5,
    }
  }

  pub fn from_provider_id(id: &str) -> Option<Self> {
    Self::ALL.into_iter().find(|m| m.provider_id() == id)
  }

  pub fn selectable(self) -> bool {
    Self::SELECTABLE.contains(&self)
  }

  /// The model a new turn runs on: a retired one (a chat started on it, an old tab) gets the
  /// default, as the picker shows.
  pub fn for_chat(self) -> Self {
    if self.selectable() {
      self
    } else {
      Self::default()
    }
  }

  /// OpenAI's models stream reasoning only as summaries, and only when asked for them (GPT-6.1
  /// Sol sends empty summary parts unasked; measured on the gateway, 2026-12-25).
  pub fn wants_reasoning_summary(self) -> bool {
    matches!(self, AgentModel::GptSol | AgentModel::GptLuna)
  }

  /// Anthropic caches only when the request asks (OpenAI and Google cache on their own).
  pub fn needs_cache_control(self) -> bool {
    matches!(self, AgentModel::SonnetFive)
  }

  /// List prices (the gateway's `/v1/models`, base tier, December 2026). Only a fallback: the
  /// cost the gateway reports comes first.
  pub fn rates(self) -> Rates {
    match self {
      AgentModel::GptSol => Rates {
        input: 2.00,
        cache_read: 0.10,
        cache_write: 2.50,
        output: 10.00,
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

  /// What a call with this usage costs at list prices. `input_tokens` counts cache reads and
  /// writes too; reasoning tokens are part of `output_tokens`.
  pub fn estimate_cost(self, usage: &StepUsage) -> f64 {
    let r = self.rates();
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
  fn offers_three_models_and_knows_the_retired() {
    assert_eq!(AgentModel::default(), AgentModel::GptSol);
    assert_eq!(AgentModel::SELECTABLE[0], AgentModel::default());
    let ids: Vec<_> = AgentModel::SELECTABLE.iter().map(|m| m.id()).collect();
    assert_eq!(ids, ["gpt-6.1-sol", "gemini-helium", "gemini-4-neon"]);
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
