//! `/api/vidyut/texts`: the texts an admin has read in Cheda, each user's own. [`crate::app::router`]
//! serves them behind [`crate::auth::require_admin`]; every query is held to the caller's rows.

use super::{ApiError, ApiResult};
use crate::ai::reading::GlossLang;
use crate::auth::AuthUser;
use crate::entities::cheda_texts::{ActiveModel, Column, Entity, Model};
use crate::state::AppState;
use crate::translit::has_devanagari;
use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use chrono::Utc;
use sea_orm::sea_query::OnConflict;
use sea_orm::{
  ActiveModelTrait, ActiveValue::Set, ColumnTrait, EntityTrait, IntoActiveModel, QueryFilter,
  QueryOrder, QuerySelect, Select, SqlErr,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use utoipa::ToSchema;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

pub fn openapi_router() -> OpenApiRouter<AppState> {
  OpenApiRouter::new()
    .routes(routes!(list, save))
    .routes(routes!(open, change, remove))
}

const MAX_CHARS: usize = 100_000;
const MAX_TITLE: usize = 120;
const MAX_CHOICES: usize = 5_000;
const LIST: u64 = 500;
/// Characters of a text shown in the list.
const PREVIEW: usize = 180;

#[derive(Serialize, ToSchema)]
pub struct ChedaTextSummary {
  id: String,
  title: String,
  /// The start of the text.
  preview: String,
  words: i32,
  lang: GlossLang,
  pinned: bool,
  created_at: String,
  /// Last saved again or changed.
  updated_at: String,
}

#[derive(Serialize, ToSchema)]
pub struct ChedaText {
  #[serde(flatten)]
  summary: ChedaTextSummary,
  text: String,
  /// The reader's own choices, by the page's keys (passage, chunk, word).
  choices: BTreeMap<String, String>,
}

fn lang_of(s: &str) -> GlossLang {
  serde_json::from_value(json!(s)).unwrap_or_default()
}

fn lang_id(lang: GlossLang) -> String {
  json!(lang).as_str().unwrap_or("en").to_string()
}

impl From<Model> for ChedaTextSummary {
  fn from(m: Model) -> Self {
    let preview: String = m.text.chars().take(PREVIEW).collect();
    ChedaTextSummary {
      id: m.id,
      title: m.title,
      preview: preview.split_whitespace().collect::<Vec<_>>().join(" "),
      words: m.words,
      lang: lang_of(&m.lang),
      pinned: m.pinned,
      created_at: m.created_at.to_rfc3339(),
      updated_at: m.updated_at.to_rfc3339(),
    }
  }
}

impl From<Model> for ChedaText {
  fn from(m: Model) -> Self {
    ChedaText {
      text: m.text.clone(),
      choices: serde_json::from_value(m.choices.clone()).unwrap_or_default(),
      summary: m.into(),
    }
  }
}

fn hash(text: &str) -> String {
  Sha256::digest(text)
    .iter()
    .map(|b| format!("{b:02x}"))
    .collect()
}

fn words(text: &str) -> i32 {
  text.split_whitespace().filter(|w| has_letter(w)).count() as i32
}

/// More than daṇḍas and verse numbers.
fn has_letter(word: &str) -> bool {
  word
    .chars()
    .any(|c| has_devanagari(&c.to_string()) && !matches!(c, '।' | '॥' | '०'..='९' | '॰'))
}

/// The text's first line, as a name.
fn title(text: &str) -> String {
  let line = text
    .lines()
    .map(|l| l.trim_matches(|c: char| c.is_whitespace() || matches!(c, '।' | '॥' | '|')))
    .find(|l| has_letter(l))
    .unwrap_or("Untitled");
  let mut out = String::new();
  for w in line.split_whitespace() {
    if !out.is_empty() && out.chars().count() + w.chars().count() > 60 {
      return out + " …";
    }
    if !out.is_empty() {
      out.push(' ');
    }
    out.push_str(w);
  }
  out.chars().take(MAX_TITLE).collect()
}

fn check_text(text: &str) -> Result<&str, ApiError> {
  let text = text.trim();
  if text.chars().count() > MAX_CHARS {
    return Err(ApiError::bad_request("The text is too long"));
  }
  if words(text) == 0 {
    return Err(ApiError::bad_request("Enter a text in Devanagari"));
  }
  Ok(text)
}

fn own(auth: &AuthUser) -> Select<Entity> {
  Entity::find().filter(Column::UserId.eq(&auth.user_id))
}

async fn find(state: &AppState, auth: &AuthUser, id: &str) -> Result<Model, ApiError> {
  own(auth)
    .filter(Column::Id.eq(id))
    .one(&state.db)
    .await?
    .ok_or_else(|| ApiError::not_found("Text not found"))
}

#[utoipa::path(
    get,
    path = "/api/vidyut/texts",
    operation_id = "vidyut.texts",
    tag = "vidyut",
    responses(
        (status = 200, description = "The caller's texts, pinned first, then the latest (max 500)", body = Vec<ChedaTextSummary>),
        (status = 401, description = "Not signed in", body = super::ErrorBody),
        (status = 403, description = "Not an admin", body = super::ErrorBody),
    )
)]
pub async fn list(
  State(state): State<AppState>,
  auth: AuthUser,
) -> ApiResult<Vec<ChedaTextSummary>> {
  let rows = own(&auth)
    .order_by_desc(Column::Pinned)
    .order_by_desc(Column::UpdatedAt)
    .limit(LIST)
    .all(&state.db)
    .await?;
  Ok(Json(rows.into_iter().map(Into::into).collect()))
}

#[derive(Deserialize, ToSchema)]
pub struct SaveChedaText {
  text: String,
  #[serde(default)]
  lang: GlossLang,
}

#[utoipa::path(
    post,
    path = "/api/vidyut/texts",
    operation_id = "vidyut.saveText",
    tag = "vidyut",
    request_body = SaveChedaText,
    responses(
        (status = 200, description = "The text saved, or the same text saved before (moved to the top)", body = ChedaText),
        (status = 400, description = "Empty / not Devanagari / too long", body = super::ErrorBody),
        (status = 401, description = "Not signed in", body = super::ErrorBody),
        (status = 403, description = "Not an admin", body = super::ErrorBody),
    )
)]
pub async fn save(
  State(state): State<AppState>,
  auth: AuthUser,
  Json(r): Json<SaveChedaText>,
) -> ApiResult<ChedaText> {
  let text = check_text(&r.text)?;
  let hash = hash(text);
  let row = ActiveModel {
    id: Set(uuid::Uuid::new_v4().to_string()),
    user_id: Set(auth.user_id.clone()),
    title: Set(title(text)),
    text: Set(text.to_string()),
    hash: Set(hash.clone()),
    words: Set(words(text)),
    lang: Set(lang_id(r.lang)),
    updated_at: Set(Utc::now().into()),
    ..Default::default()
  };
  let again = OnConflict::columns([Column::UserId, Column::Hash])
    .update_column(Column::UpdatedAt)
    .to_owned();
  Entity::insert(row)
    .on_conflict(again)
    .exec_without_returning(&state.db)
    .await?;
  let saved = own(&auth)
    .filter(Column::Hash.eq(hash))
    .one(&state.db)
    .await?
    .ok_or_else(|| ApiError::internal("the text just saved is gone"))?;
  Ok(Json(saved.into()))
}

#[utoipa::path(
    get,
    path = "/api/vidyut/texts/{id}",
    operation_id = "vidyut.text",
    tag = "vidyut",
    params(("id" = String, Path, description = "Text id")),
    responses(
        (status = 200, description = "One text", body = ChedaText),
        (status = 401, description = "Not signed in", body = super::ErrorBody),
        (status = 403, description = "Not an admin", body = super::ErrorBody),
        (status = 404, description = "No such text of the caller's", body = super::ErrorBody),
    )
)]
pub async fn open(
  State(state): State<AppState>,
  auth: AuthUser,
  Path(id): Path<String>,
) -> ApiResult<ChedaText> {
  Ok(Json(find(&state, &auth, &id).await?.into()))
}

/// What to change; a field left out stays.
#[derive(Deserialize, ToSchema)]
pub struct ChangeChedaText {
  title: Option<String>,
  text: Option<String>,
  lang: Option<GlossLang>,
  pinned: Option<bool>,
  /// All the choices (they replace the saved ones).
  choices: Option<BTreeMap<String, String>>,
}

#[utoipa::path(
    patch,
    path = "/api/vidyut/texts/{id}",
    operation_id = "vidyut.changeText",
    tag = "vidyut",
    params(("id" = String, Path, description = "Text id")),
    request_body = ChangeChedaText,
    responses(
        (status = 200, description = "The text as it is now", body = ChedaText),
        (status = 400, description = "Bad title or text", body = super::ErrorBody),
        (status = 401, description = "Not signed in", body = super::ErrorBody),
        (status = 403, description = "Not an admin", body = super::ErrorBody),
        (status = 404, description = "No such text of the caller's", body = super::ErrorBody),
        (status = 409, description = "Another saved text already reads the same", body = super::ErrorBody),
    )
)]
pub async fn change(
  State(state): State<AppState>,
  auth: AuthUser,
  Path(id): Path<String>,
  Json(r): Json<ChangeChedaText>,
) -> ApiResult<ChedaText> {
  let model = find(&state, &auth, &id).await?;
  // A title taken from the text follows it.
  let follows = model.title == title(&model.text);
  let mut row = model.into_active_model();
  if let Some(text) = &r.text {
    let text = check_text(text)?;
    row.text = Set(text.to_string());
    row.hash = Set(hash(text));
    row.words = Set(words(text));
    if follows {
      row.title = Set(title(text));
    }
    row.updated_at = Set(Utc::now().into());
  }
  if let Some(t) = &r.title {
    let t = t.trim();
    if t.is_empty() || t.chars().count() > MAX_TITLE {
      return Err(ApiError::bad_request("A title has 1–120 characters"));
    }
    row.title = Set(t.to_string());
  }
  if let Some(lang) = r.lang {
    row.lang = Set(lang_id(lang));
  }
  if let Some(pinned) = r.pinned {
    row.pinned = Set(pinned);
  }
  if let Some(choices) = r.choices {
    let long = |s: &str| s.len() > 600;
    if choices.len() > MAX_CHOICES || choices.iter().any(|(k, v)| long(k) || long(v)) {
      return Err(ApiError::bad_request("Too many choices"));
    }
    row.choices = Set(json!(choices));
  }
  if !row.is_changed() {
    return Ok(Json(find(&state, &auth, &id).await?.into()));
  }
  match row.update(&state.db).await {
    Ok(m) => Ok(Json(m.into())),
    Err(e) if matches!(e.sql_err(), Some(SqlErr::UniqueConstraintViolation(_))) => Err(ApiError(
      StatusCode::CONFLICT,
      "You already have this text saved".into(),
    )),
    Err(e) => Err(e.into()),
  }
}

#[utoipa::path(
    delete,
    path = "/api/vidyut/texts/{id}",
    operation_id = "vidyut.removeText",
    tag = "vidyut",
    params(("id" = String, Path, description = "Text id")),
    responses(
        (status = 200, description = "Deleted", body = Value),
        (status = 401, description = "Not signed in", body = super::ErrorBody),
        (status = 403, description = "Not an admin", body = super::ErrorBody),
        (status = 404, description = "No such text of the caller's", body = super::ErrorBody),
    )
)]
pub async fn remove(
  State(state): State<AppState>,
  auth: AuthUser,
  Path(id): Path<String>,
) -> ApiResult<Value> {
  let gone = Entity::delete_many()
    .filter(Column::UserId.eq(&auth.user_id))
    .filter(Column::Id.eq(&id))
    .exec(&state.db)
    .await?;
  if gone.rows_affected == 0 {
    return Err(ApiError::not_found("Text not found"));
  }
  Ok(Json(json!({ "deleted": id })))
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn titles_come_from_the_first_line() {
    assert_eq!(
      title("॥ १ ॥\n विद्या ददाति विनयं ।\nपात्र"),
      "विद्या ददाति विनयं"
    );
    let long = "विद्या ".repeat(30);
    let t = title(&long);
    assert!(t.ends_with(" …") && t.chars().count() < 70, "{t}");
    assert_eq!(title(&"क".repeat(500)).chars().count(), MAX_TITLE);
  }

  #[test]
  fn counts_words_and_refuses_the_rest() {
    assert_eq!(words("विद्या ददाति । विनयं ॥ १२ ॥ abc"), 3);
    assert!(check_text("॥ १ ॥").is_err());
    assert!(check_text("hello").is_err());
    assert_eq!(check_text(" रामः ").ok(), Some("रामः"));
  }

  #[test]
  fn languages_survive_the_database() {
    for l in GlossLang::ALL {
      assert_eq!(lang_of(&lang_id(l)), l);
    }
    assert_eq!(lang_of("xx"), GlossLang::En);
  }
}
