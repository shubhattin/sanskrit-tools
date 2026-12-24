//! Inflection tables (declension, kṛdanta, conjugation).

use super::{ApiError, ApiResult};
use crate::entities::{paradigm_layouts, paradigms};
use crate::state::AppState;
use crate::translit::{query_keys, root_variants, spellings};
use axum::Json;
use axum::extract::{Path, Query, State};
use sea_orm::sea_query::Expr;
use sea_orm::{
  ColumnTrait, Condition, EntityTrait, FromQueryResult, QueryFilter, QueryOrder, QuerySelect,
};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

/// OpenAPI route registration (paths served by [`crate::app::router`] (API stable)).
pub fn openapi_router() -> OpenApiRouter<AppState> {
  OpenApiRouter::new()
    .routes(routes!(list))
    .routes(routes!(detail))
}

#[derive(Serialize, FromQueryResult, ToSchema)]
pub struct ParadigmSummary {
  id: i32,
  source: String,
  lemma: String,
  root: Option<String>,
  label: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct Paradigm {
  id: i32,
  source: String,
  lemma: String,
  root: Option<String>,
  label: Option<String>,
  tables: serde_json::Value,
}

#[derive(Deserialize)]
pub struct ListParams {
  q: Option<String>,
}

/// Paradigms whose stem is the query, plus — when the query is a root — its
/// conjugation and all kṛdanta stems derived from it.
#[utoipa::path(
    get,
    path = "/api/paradigms",
    operation_id = "paradigms.list",
    tag = "paradigms",
    params(("q" = Option<String>, Query, description = "Stem or root in any script")),
    responses(
        (status = 200, description = "Matching paradigms (max 300)", body = Vec<ParadigmSummary>),
        (status = 400, description = "Missing query", body = super::ErrorBody),
        (status = 500, description = "Database error", body = super::ErrorBody),
    )
)]
pub async fn list(
  State(state): State<AppState>,
  Query(p): Query<ListParams>,
) -> ApiResult<Vec<ParadigmSummary>> {
  let keys = query_keys(p.q.as_deref().unwrap_or(""));
  if keys.is_empty() {
    return Err(ApiError::bad_request("q is required"));
  }
  // Heritage lists some stems in two spellings (संकल्प, सङ्कल्प) and the rest in one: any will do.
  let spelled = |keys: Vec<String>| -> Vec<String> {
    let mut out: Vec<String> = keys.iter().flat_map(|k| spellings(k)).collect();
    out.sort();
    out.dedup();
    out
  };
  let root_keys = spelled(keys.iter().flat_map(|k| root_variants(k, k)).collect());
  let keys = spelled(keys);
  use paradigms::Column as C;
  let rows = paradigms::Entity::find()
    .select_only()
    .columns([C::Id, C::Source, C::Lemma, C::Root, C::Label])
    .filter(
      Condition::any()
        .add(C::LemmaSlp1.is_in(keys))
        .add(
          Condition::all()
            .add(C::Source.eq("heritage_kridanta"))
            .add(C::RootSlp1.is_in(root_keys.clone())),
        )
        .add(
          Condition::all()
            .add(C::Source.eq("heritage_conj"))
            .add(C::LemmaSlp1.is_in(root_keys)),
        ),
    )
    // The curated declensions before Heritage's.
    .order_by_asc(Expr::cust(
      "case source when 'ashtadhyayi_shabda' then 0 when 'heritage_decl' then 1
       when 'heritage_conj' then 2 else 3 end",
    ))
    .order_by_asc(C::LemmaSlp1)
    .order_by_asc(C::Seq)
    .limit(300)
    .into_model::<ParadigmSummary>()
    .all(&state.db)
    .await?;
  Ok(Json(rows))
}

#[utoipa::path(
    get,
    path = "/api/paradigms/{id}",
    operation_id = "paradigms.get",
    tag = "paradigms",
    params(("id" = i32, Path, description = "Paradigm id")),
    responses(
        (status = 200, description = "Inflection tables", body = Paradigm),
        (status = 404, description = "Paradigm not found", body = super::ErrorBody),
        (status = 500, description = "Database error", body = super::ErrorBody),
    )
)]
pub async fn detail(State(state): State<AppState>, Path(id): Path<i32>) -> ApiResult<Paradigm> {
  let p = paradigms::Entity::find_by_id(id)
    .one(&state.db)
    .await?
    .ok_or_else(|| ApiError::not_found("paradigm not found"))?;
  let tables = match (p.tables, p.layout_id, p.forms) {
    (Some(t), _, _) => t,
    (None, Some(layout_id), Some(forms)) => {
      let layout = paradigm_layouts::Entity::find_by_id(layout_id)
        .one(&state.db)
        .await?
        .ok_or_else(|| ApiError::not_found("paradigm layout not found"))?;
      crate::import::paradigms::expand_layout(&layout.layout, &forms)
    }
    _ => serde_json::Value::Array(vec![]),
  };
  Ok(Json(Paradigm {
    id: p.id,
    source: p.source,
    lemma: p.lemma,
    root: p.root,
    label: p.label,
    tables,
  }))
}
