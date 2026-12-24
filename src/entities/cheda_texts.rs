//! Texts an admin reads in Cheda (`cheda_texts`), each user's own.

use sea_orm::entity::prelude::*;

#[sea_orm::model]
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Eq)]
#[sea_orm(table_name = "cheda_texts")]
pub struct Model {
  #[sea_orm(primary_key, auto_increment = false, column_type = "Text")]
  pub id: String,
  /// Better Auth user id.
  #[sea_orm(column_type = "Text")]
  pub user_id: String,
  #[sea_orm(column_type = "Text")]
  pub title: String,
  #[sea_orm(column_type = "Text")]
  pub text: String,
  /// sha256 of the text.
  pub hash: String,
  pub words: i32,
  /// Language of the meanings.
  pub lang: String,
  /// The reader's own choices of split and analysis.
  #[sea_orm(column_type = "JsonBinary")]
  pub choices: Json,
  pub pinned: bool,
  pub created_at: DateTimeWithTimeZone,
  /// Last saved again or changed.
  pub updated_at: DateTimeWithTimeZone,
}

impl ActiveModelBehavior for ActiveModel {}
