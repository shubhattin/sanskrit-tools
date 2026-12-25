//! The chat models, all through Vercel AI Gateway at their default reasoning.

use crate::agent::gateway::StepUsage;
use serde::{Deserialize, Serialize};

// These const strings are Vercel AI Gateway model IDs (`provider/model`).
pub const GEMINI_HELIUM: &str = "google/gemini-helium";
pub const GPT_6_LUNA: &str = "openai/gpt-6-luna";
pub const CLAUDE_SONNET_5_5: &str = "anthropic/claude-sonnet-5.5";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum AgentModel {
  #[default]
  #[serde(rename = "gemini-helium")]
  GeminiHelium,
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
  pub const ALL: [AgentModel; 3] = [
    AgentModel::GeminiHelium,
    AgentModel::GptLuna,
    AgentModel::SonnetFive,
  ];

  pub fn id(self) -> &'static str {
    match self {
      AgentModel::GeminiHelium => "gemini-helium",
      AgentModel::GptLuna => "gpt-6-luna",
      AgentModel::SonnetFive => "claude-sonnet-5.5",
    }
  }

  pub fn from_id(id: &str) -> Option<Self> {
    match id {
      "gemini-helium" => Some(AgentModel::GeminiHelium),
      "gpt-6-luna" => Some(AgentModel::GptLuna),
      "claude-sonnet-5.5" => Some(AgentModel::SonnetFive),
      _ => None,
    }
  }

  /// Vercel AI Gateway model ID.
  pub fn provider_id(self) -> &'static str {
    match self {
      AgentModel::GeminiHelium => GEMINI_HELIUM,
      AgentModel::GptLuna => GPT_6_LUNA,
      AgentModel::SonnetFive => CLAUDE_SONNET_5_5,
    }
  }

  pub fn from_provider_id(id: &str) -> Option<Self> {
    Self::ALL.into_iter().find(|m| m.provider_id() == id)
  }

  /// GPT-6 Luna streams reasoning only as summaries, and only when asked for them.
  pub fn wants_reasoning_summary(self) -> bool {
    matches!(self, AgentModel::GptLuna)
  }

  /// Anthropic caches only when the request asks (OpenAI and Google cache on their own).
  pub fn needs_cache_control(self) -> bool {
    matches!(self, AgentModel::SonnetFive)
  }

  /// List prices (the gateway's `/v1/models`, base tier, December 2026). Only a fallback: the
  /// cost the gateway reports comes first.
  pub fn rates(self) -> Rates {
    match self {
      AgentModel::GeminiHelium => Rates {
        input: 1.50,
        cache_read: 0.075,
        // No separate write price: written tokens are billed as input.
        cache_write: 1.50,
        output: 7.50,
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
  }
}
