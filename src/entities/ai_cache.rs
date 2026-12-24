//! AI replies cached by request hash (`ai_cache`).

use sea_orm::entity::prelude::*;

#[sea_orm::model]
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Eq)]
#[sea_orm(table_name = "ai_cache")]
pub struct Model {
  #[sea_orm(primary_key, auto_increment = false, column_type = "Text")]
  pub key: String,
  /// What the reply is for.
  pub kind: String,
  /// Model that produced the reply.
  #[sea_orm(column_type = "Text")]
  pub model: String,
  #[sea_orm(column_type = "JsonBinary")]
  pub response: Json,
  pub created_at: DateTimeWithTimeZone,
}

impl ActiveModelBehavior for ActiveModel {}
