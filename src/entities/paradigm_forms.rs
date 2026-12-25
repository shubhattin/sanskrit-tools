//! Inflected form → paradigm cells (`paradigm_forms`).

use sea_orm::entity::prelude::*;

/// Primary key `(form_slp1, paradigm_id)`, form first (it serves the lookups
/// by form); `paradigm_id` has an index of its own. Columns in the table come
/// in the order `paradigm_id, form_slp1, cells`.
#[sea_orm::model]
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Eq)]
#[sea_orm(table_name = "paradigm_forms")]
pub struct Model {
  #[sea_orm(primary_key, auto_increment = false, column_type = "Text")]
  pub form_slp1: String,
  #[sea_orm(primary_key, auto_increment = false)]
  pub paradigm_id: i32,
  pub cells: Vec<i16>,
}

impl ActiveModelBehavior for ActiveModel {}
