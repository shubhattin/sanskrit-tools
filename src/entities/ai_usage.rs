//! What each model call of the vidyut AI used and cost (`ai_usage`, append-only).

use sea_orm::entity::prelude::*;

#[sea_orm::model]
#[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
#[sea_orm(table_name = "ai_usage")]
pub struct Model {
  #[sea_orm(primary_key)]
  pub id: i32,
  /// Better Auth user id.
  #[sea_orm(column_type = "Text")]
  pub user_id: String,
  /// `cheda` | `reword` | `translate` | `outline` | `meter` | `join`
  pub kind: String,
  #[sea_orm(column_type = "Text")]
  pub model: String,
  /// Reasoning effort.
  pub effort: String,
  /// Passages (or picks) asked about in the call.
  pub passages: i16,
  /// The gateway's id of the call.
  #[sea_orm(column_type = "Text", nullable)]
  pub generation_id: Option<String>,
  /// Tokens are 0 when the call ended before the gateway counted them.
  pub input_tokens: i32,
  /// Part of `input_tokens`.
  pub cached_input_tokens: i32,
  pub output_tokens: i32,
  /// Part of `output_tokens`.
  pub reasoning_tokens: i32,
  /// None: nobody could say in time (most calls whose reader left; `generation_id` finds them).
  #[sea_orm(column_type = "Double", nullable)]
  pub cost_usd: Option<f64>,
  /// `inline` | `generation` | `estimate`
  pub cost_source: Option<String>,
  /// False: the call failed under way, or the reader left.
  pub completed: bool,
  pub created_at: DateTimeWithTimeZone,
}

impl ActiveModelBehavior for ActiveModel {}
