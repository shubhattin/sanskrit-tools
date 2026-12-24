//! Dictionary list, single entry, and book-order browsing.

use super::{ApiError, ApiResult, Dictionary, Entry, stmt};
use crate::entities::entries;
use crate::state::AppState;
use crate::translit::{loose_key, query_keys, spellings};
use axum::Json;
use axum::extract::{Path, Query, State};
use sea_orm::{ColumnTrait, EntityTrait, FromQueryResult, QueryFilter, QueryOrder, QuerySelect};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

/// OpenAPI route registration (paths served by [`crate::app::router`] (API stable)).
pub fn openapi_router() -> OpenApiRouter<crate::state::AppState> {
  OpenApiRouter::new()
    .routes(routes!(list_dictionaries))
    .routes(routes!(entry))
    .routes(routes!(browse))
}

#[utoipa::path(
    get,
    path = "/api/dictionaries",
    operation_id = "dictionaries.list",
    tag = "dictionaries",
    responses(
        (status = 200, description = "All dictionaries", body = Vec<Dictionary>),
        (status = 500, description = "Database error", body = super::ErrorBody),
    )
)]
pub async fn list_dictionaries(State(state): State<AppState>) -> ApiResult<Vec<Dictionary>> {
  Ok(Json(super::all_dictionaries(&state).await?))
}

#[derive(Serialize, ToSchema)]
pub struct EntryResponse {
  entry: Entry,
  dictionary: Dictionary,
}

#[utoipa::path(
    get,
    path = "/api/entries/{id}",
    operation_id = "entries.get",
    tag = "dictionaries",
    params(("id" = i32, Path, description = "Entry id")),
    responses(
        (status = 200, description = "Entry with its dictionary", body = EntryResponse),
        (status = 404, description = "Entry not found", body = super::ErrorBody),
        (status = 500, description = "Database error", body = super::ErrorBody),
    )
)]
pub async fn entry(State(state): State<AppState>, Path(id): Path<i32>) -> ApiResult<EntryResponse> {
  let entry = entries::Entity::find_by_id(id)
    .one(&state.db)
    .await?
    .ok_or_else(|| ApiError::not_found("entry not found"))?;
  // Served from the cached dictionary list: no second round trip.
  let dictionary = state
    .dictionaries()
    .await?
    .iter()
    .find(|d| d.id == entry.dictionary_id)
    .cloned()
    .ok_or_else(|| ApiError::not_found("dictionary not found"))?;
  Ok(Json(EntryResponse {
    entry: entry.into(),
    dictionary,
  }))
}

#[derive(Deserialize)]
pub struct BrowseParams {
  seq: Option<i32>,
  before: Option<i32>,
  after: Option<i32>,
  q: Option<String>,
}

#[derive(Serialize, FromQueryResult, ToSchema)]
pub struct BrowseItem {
  id: i32,
  seq: i32,
  headword: String,
}

#[derive(Serialize, ToSchema)]
pub struct BrowseResponse {
  dictionary: Dictionary,
  items: Vec<BrowseItem>,
  /// The seq the window is centered on (the jump target when `q` was given)
  center: i32,
}

#[derive(FromQueryResult)]
struct MinSeq {
  seq: Option<i32>,
}

/// The first entry of a dictionary (`$1`) with the headword: as typed, else in another spelling,
/// else loosely equal or starting with it (`$5` ≤ key < `$6`). `coalesce` evaluates a lookup only
/// when those before it found nothing, so the wide last one costs nothing for a headword that is
/// there.
const JUMP_SQL: &str = "select coalesce(
     (select min(e.seq) from entry_keys k join entries e on e.id = k.entry_id
      where k.dictionary_id = $1 and k.key_slp1 = any($2)),
     (select min(e.seq) from entry_keys k join entries e on e.id = k.entry_id
      where k.dictionary_id = $1 and k.key_slp1 = any($3)),
     (select min(e.seq) from entry_keys k join entries e on e.id = k.entry_id
      where k.dictionary_id = $1
        and (k.key_loose = any($4) or (k.key_slp1 >= $5 and k.key_slp1 < $6)))
   ) as seq";

#[utoipa::path(
    get,
    path = "/api/dictionaries/{slug}/browse",
    operation_id = "dictionaries.browse",
    tag = "dictionaries",
    params(
        ("slug" = String, Path, description = "Dictionary slug"),
        ("seq" = Option<i32>, Query, description = "Center seq (default 0)"),
        ("before" = Option<i32>, Query, description = "Entries before center (default 15, max 200)"),
        ("after" = Option<i32>, Query, description = "Entries after center (default 30, max 200)"),
        ("q" = Option<String>, Query, description = "Jump to headword instead of seq"),
    ),
    responses(
        (status = 200, description = "Book-order window", body = BrowseResponse),
        (status = 404, description = "Dictionary or headword not found", body = super::ErrorBody),
        (status = 500, description = "Database error", body = super::ErrorBody),
    )
)]
pub async fn browse(
  State(state): State<AppState>,
  Path(slug): Path<String>,
  Query(p): Query<BrowseParams>,
) -> ApiResult<BrowseResponse> {
  // Served from the cached dictionary list: no round trip for slug → row.
  let dictionary = state
    .dictionaries()
    .await?
    .iter()
    .find(|d| d.slug == slug)
    .cloned()
    .ok_or_else(|| ApiError::not_found("dictionary not found"))?;
  let before = p.before.unwrap_or(15).clamp(0, 200);
  let after = p.after.unwrap_or(30).clamp(0, 200);

  let mut center = p.seq.unwrap_or(0).max(0);
  if let Some(q) = p.q.as_deref().filter(|q| !q.trim().is_empty()) {
    let keys = query_keys(q);
    let not_found = || ApiError::not_found("headword not found in this dictionary");
    let prefix = keys.first().cloned().ok_or_else(not_found)?;
    let loose: Vec<String> = keys.iter().map(|k| loose_key(k)).collect();
    let spelled: Vec<String> = keys.iter().flat_map(|k| spellings(k)).collect();
    let above = format!("{prefix}~");
    let found = MinSeq::find_by_statement(stmt(
      JUMP_SQL,
      vec![
        dictionary.id.into(),
        keys.into(),
        spelled.into(),
        loose.into(),
        prefix.into(),
        above.into(),
      ],
    ))
    .one(&state.db)
    .await?
    .and_then(|r| r.seq);
    center = found.ok_or_else(not_found)?;
  }

  let items = entries::Entity::find()
    .select_only()
    .columns([
      entries::Column::Id,
      entries::Column::Seq,
      entries::Column::Headword,
    ])
    .filter(entries::Column::DictionaryId.eq(dictionary.id))
    .filter(entries::Column::Seq.between(center - before, center + after))
    .order_by_asc(entries::Column::Seq)
    .into_model::<BrowseItem>()
    .all(&state.db)
    .await?;
  Ok(Json(BrowseResponse {
    dictionary,
    items,
    center,
  }))
}
