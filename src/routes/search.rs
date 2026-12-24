//! `/api/search` and `/api/suggest`.
//!
//! Sanskrit mode cascade: exact SLP1 key → inflected form (the inflection tables
//! and vidyut's kosha, side by side) and ending variants (ज्ञानम् ↔ ज्ञान) →
//! loose key equality → prefix; when nothing matched, trigram "did you mean"
//! over loose keys.
//! English mode: full-text search over `entries.search_en`.

use super::{ApiError, ApiResult, Dictionary, Entry, int_array, stmt};
use crate::entities::{entries, entry_keys, enums::Lang};
use crate::state::AppState;
use crate::translit::{
  deva_key, ending_variants, loose_key, query_keys, root_variants, slp1_to_deva,
};
use crate::vidyut::kosha::{self, PadaInfo, PadaKind};
use crate::vidyut::{prakriya, sandhi};
use axum::Json;
use axum::extract::{Query, State};
use sea_orm::{
  ColumnTrait, DbErr, EntityTrait, FromQueryResult, QueryFilter, QueryOrder, QuerySelect,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use utoipa::ToSchema;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

/// OpenAPI route registration (paths served by [`crate::app::router`] (API stable)).
pub fn openapi_router() -> OpenApiRouter<AppState> {
  OpenApiRouter::new()
    .routes(routes!(search))
    .routes(routes!(suggest))
}

#[derive(Deserialize)]
pub struct SearchParams {
  q: Option<String>,
  mode: Option<String>,
  dicts: Option<String>,
  limit: Option<i64>,
  /// Inflected-form analysis (`0`/`false` disables it; default on).
  forms: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct EntryHit {
  #[serde(flatten)]
  entry: Entry,
  #[serde(rename = "match")]
  match_kind: String,
  snippet: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct DictionaryHits {
  dictionary: Dictionary,
  entries: Vec<EntryHit>,
  total: i64,
}

#[derive(Serialize, ToSchema)]
pub struct FormAnalysis {
  /// The analysed form (Devanagari)
  form: String,
  lemma: String,
  /// Verbal root for kṛdanta stems
  root: Option<String>,
  /// e.g. `पुमान् · तृतीया · एकः; नपुंसकम् · तृतीया · एकः`
  analysis: String,
  /// `ashtadhyayi_shabda` | `heritage_decl` | `heritage_kridanta` | `heritage_conj`
  source: String,
  /// Paradigms containing the form (first is the primary one)
  paradigm_ids: Vec<i32>,
  /// Cell numbers of the form in each paradigm (parallel to `paradigm_ids`)
  cells: Vec<Vec<i16>>,
  #[serde(skip)]
  lemma_slp1: String,
  #[serde(skip)]
  root_slp1: Option<String>,
}

#[derive(FromQueryResult)]
struct FormRow {
  id: i32,
  source: String,
  lemma: String,
  lemma_slp1: String,
  root: Option<String>,
  root_slp1: Option<String>,
  label: Option<String>,
  form_slp1: String,
  cells: Vec<i16>,
  tables: serde_json::Value,
}

const SOURCE_RANK: [&str; 4] = [
  "ashtadhyayi_shabda",
  "heritage_decl",
  "heritage_kridanta",
  "heritage_conj",
];

/// Look the query keys up in `paradigm_forms`. A form identical to its own stem
/// is skipped (that is the headword itself, already matched exactly).
async fn analyze_forms(state: &AppState, keys: &[String]) -> Result<Vec<FormAnalysis>, ApiError> {
  if keys.is_empty() {
    return Ok(vec![]);
  }
  // Cell descriptions only need labels: a layout has the same structure.
  let rows = FormRow::find_by_statement(stmt(
    "select p.id, p.source, p.lemma, p.lemma_slp1, p.root, p.root_slp1, p.label,
            f.form_slp1, f.cells, coalesce(p.tables, l.layout) as tables
     from paradigm_forms f join paradigms p on p.id = f.paradigm_id
     left join paradigm_layouts l on l.id = p.layout_id
     where f.form_slp1 = any($1) and p.lemma_slp1 <> f.form_slp1
     order by p.source <> 'ashtadhyayi_shabda', p.id limit 80",
    vec![keys.to_vec().into()],
  ))
  .all(&state.db)
  .await?;
  Ok(merge_forms(rows))
}

/// One analysis per (lemma, root, source), in [`SOURCE_RANK`] order. A Heritage
/// stem that is also a kṛdanta of some root is shown once, with the root.
fn merge_forms(rows: Vec<FormRow>) -> Vec<FormAnalysis> {
  let kridanta_lemmas: std::collections::HashSet<String> = rows
    .iter()
    .filter(|r| r.source == "heritage_kridanta")
    .map(|r| r.lemma_slp1.clone())
    .collect();
  let mut out: Vec<FormAnalysis> = Vec::new();
  for r in rows {
    if r.source == "heritage_decl" && kridanta_lemmas.contains(&r.lemma_slp1) {
      continue;
    }
    let mut analysis = crate::import::paradigms::describe_cells(&r.tables, &r.cells);
    if let Some(l) = r
      .label
      .as_deref()
      .filter(|_| r.source == "heritage_decl" || r.source == "heritage_kridanta")
    {
      // The gender is already the table label; keep it only once.
      if !analysis.starts_with(l) {
        analysis = format!("{l} · {analysis}");
      }
    }
    if r.source == "heritage_conj"
      && let Some(l) = &r.label
    {
      analysis = format!("{l} · {analysis}");
    }
    match out
      .iter_mut()
      .find(|f| f.lemma_slp1 == r.lemma_slp1 && f.root_slp1 == r.root_slp1 && f.source == r.source)
    {
      Some(f) => {
        // Tables of one gender (homonyms) describe the same cells: list each once.
        // A conjugation's gaṇa stands only before its first cell, so those stay whole.
        let parts = if r.source == "heritage_conj" {
          vec![analysis.as_str()]
        } else {
          analysis.split("; ").collect()
        };
        for part in parts {
          if !f.analysis.split("; ").any(|a| a == part) {
            f.analysis = format!("{}; {part}", f.analysis);
          }
        }
        f.paradigm_ids.push(r.id);
        f.cells.push(r.cells.clone());
      }
      None => out.push(FormAnalysis {
        form: slp1_to_deva(&r.form_slp1),
        lemma: r.lemma,
        root: r.root,
        analysis,
        source: r.source,
        paradigm_ids: vec![r.id],
        cells: vec![r.cells.clone()],
        lemma_slp1: r.lemma_slp1,
        root_slp1: r.root_slp1,
      }),
    }
  }
  out.sort_by_key(|f| SOURCE_RANK.iter().position(|s| *s == f.source).unwrap_or(9));
  out
}

/// Most kosha analyses returned for one search.
const MAX_VIDYUT_FORMS: usize = 24;

/// The query as vidyut's kosha reads it.
#[derive(Default)]
struct KoshaForms {
  forms: Vec<PadaInfo>,
  /// Dictionary keys (SLP1) of their stems and roots.
  keys: Vec<String>,
}

/// Analyse the query's SLP1 readings with the kosha. A query of several words has
/// no analysis. Blocking: the first call decompresses the kosha.
fn kosha_forms(q: &str, keys: &[String]) -> KoshaForms {
  let words = q
    .split_whitespace()
    .filter(|w| w.chars().any(char::is_alphabetic))
    .count();
  if words != 1 {
    return KoshaForms::default();
  }
  let mut forms = analyze_words(keys.iter().flat_map(|k| pausal_words(k)));
  // Plain ASCII leaves out vowel length and the like (adraksham): guess them.
  if forms.is_empty()
    && q.is_ascii()
    && let Some(k) = keys.first()
  {
    forms = analyze_words(
      pausal_words(k)
        .iter()
        .flat_map(|w| kosha::spellings(w))
        .collect::<Vec<_>>(),
    );
  }
  let mut keys = Vec::new();
  for k in forms.iter().flat_map(lemma_keys) {
    if !keys.contains(&k) {
      keys.push(k);
    }
  }
  KoshaForms { forms, keys }
}

/// The word as it stands before a pause, then as it was if sandhi with a next
/// word changed its end (रामो → रामः, वनं → वनम्).
fn pausal_words(key: &str) -> Vec<String> {
  let mut out = vec![sandhi::pada_final(key)];
  for v in sandhi::final_variants(key) {
    if !out.contains(&v) {
      out.push(v);
    }
  }
  out
}

/// The words' analyses in order, each reading (`PadaInfo::key`) once.
fn analyze_words(words: impl IntoIterator<Item = String>) -> Vec<PadaInfo> {
  let mut out: Vec<PadaInfo> = Vec::new();
  for w in words {
    for i in kosha::analyses(&w) {
      if out.len() == MAX_VIDYUT_FORMS {
        return out;
      }
      if !out.iter().any(|o| o.key == i.key) {
        out.push(i);
      }
    }
  }
  out
}

/// Dictionary keys of an analysis: its stem, and its root.
fn lemma_keys(i: &PadaInfo) -> Vec<String> {
  let mut out = Vec::new();
  if i.kind == PadaKind::Tinanta {
    out.extend(dhatu_keys(&i.lemma));
  } else {
    let k = deva_key(&i.lemma);
    out.extend(root_variants(&k, &k));
  }
  if let Some(d) = &i.dhatu {
    out.extend(dhatu_keys(d));
  }
  out
}

/// Keys of a dhātu as `PadaInfo` writes it, part by part (`सम् + गम् + णिच्`): the
/// root, and the root joined to its upasargas (`saMgam`, `saNgam`).
fn dhatu_keys(label: &str) -> Vec<String> {
  let parts: Vec<String> = label
    .split(" + ")
    .filter(|p| !matches!(*p, "णिच्" | "सन्" | "यङ्" | "यङ्लुक्"))
    // The ṅ of the upasarga आङ् is only a marker.
    .map(|p| if p == "आङ्" { "आ" } else { p }.to_string())
    .collect();
  let Some(root) = parts.last().map(|r| deva_key(r)) else {
    return vec![];
  };
  let mut out = root_variants(&root, &root);
  if parts.len() > 1 {
    let joined = prakriya::join_words(&parts).unwrap_or_default();
    out.extend(joined.iter().map(|j| deva_key(j)));
  }
  out
}

#[derive(Serialize, ToSchema)]
pub struct SearchResponse {
  query: String,
  slp1: Vec<String>,
  mode: String,
  groups: Vec<DictionaryHits>,
  forms: Vec<FormAnalysis>,
  /// The query's readings by vidyut's kosha (all forms its grammar generates),
  /// likeliest first, at most 24. Empty in English mode, with `forms=0` and for
  /// several words.
  vidyut_forms: Vec<PadaInfo>,
  did_you_mean: Vec<String>,
}

const MATCH_RANK: [&str; 5] = ["exact", "form", "fuzzy", "prefix", "fulltext"];

#[derive(Clone, Copy)]
enum KeyColumn {
  Slp1,
  Loose,
}

/// (entry_id, dictionary_id) matched by keys.
async fn match_keys(
  state: &AppState,
  column: KeyColumn,
  keys: &[String],
  dicts: &Option<Vec<i32>>,
) -> Result<Vec<(i32, i32)>, DbErr> {
  if keys.is_empty() {
    return Ok(vec![]);
  }
  let col = match column {
    KeyColumn::Slp1 => entry_keys::Column::KeySlp1,
    KeyColumn::Loose => entry_keys::Column::KeyLoose,
  };
  let mut q = entry_keys::Entity::find()
    .select_only()
    .column(entry_keys::Column::EntryId)
    .column(entry_keys::Column::DictionaryId)
    .distinct()
    .filter(col.is_in(keys.to_vec()))
    .limit(5000);
  if let Some(d) = dicts {
    q = q.filter(entry_keys::Column::DictionaryId.is_in(d.clone()));
  }
  q.into_tuple().all(&state.db).await
}

#[derive(FromQueryResult)]
struct KeyRow {
  key_slp1: String,
}

#[utoipa::path(
    get,
    path = "/api/search",
    operation_id = "search.query",
    tag = "search",
    params(
        ("q" = String, Query, description = "Query in Devanagari, IAST, Harvard-Kyoto, ITRANS, SLP1 or lipilekhika Normal"),
        ("mode" = Option<String>, Query, description = "sa (default) or en (English full-text)"),
        ("dicts" = Option<String>, Query, description = "Comma-separated dictionary slugs (optional)"),
        ("limit" = Option<i64>, Query, description = "Hits per dictionary (default 20, max 100)"),
        ("forms" = Option<String>, Query, description = "Inflected-form analysis: 1 (default) or 0 to skip it"),
    ),
    responses(
        (status = 200, description = "Search hits grouped by dictionary", body = SearchResponse),
        (status = 400, description = "Missing or invalid query", body = super::ErrorBody),
        (status = 500, description = "Database error", body = super::ErrorBody),
    )
)]
pub async fn search(
  State(state): State<AppState>,
  Query(p): Query<SearchParams>,
) -> ApiResult<SearchResponse> {
  let q = p.q.unwrap_or_default();
  let q = q.trim();
  if q.is_empty() {
    return Err(ApiError::bad_request("q is required"));
  }
  if q.chars().count() > 200 {
    return Err(ApiError::bad_request("q is too long"));
  }
  let limit = p.limit.unwrap_or(20).clamp(1, 100);
  // Cached (no DB): the 29-row dictionary list plus a pure slug→ids lookup.
  let all_dicts = super::all_dictionaries(&state).await?;
  let dicts = super::dictionary_ids(&all_dicts, &p.dicts);

  if p.mode.as_deref() == Some("en") {
    return english(&state, q, limit, &dicts, all_dicts).await;
  }

  let with_forms = !matches!(p.forms.as_deref(), Some("0" | "false"));
  let keys = query_keys(q);
  let mut hits: HashMap<i32, (i32, &'static str)> = HashMap::new(); // entry → (dict, match)
  let add =
    |rows: Vec<(i32, i32)>, kind: &'static str, hits: &mut HashMap<i32, (i32, &'static str)>| {
      for (e, d) in rows {
        hits.entry(e).or_insert((d, kind));
      }
    };

  // 1. exact key hits and 2. inflected-form analysis (the tables, and vidyut's
  // kosha on a blocking thread) are independent: run them concurrently (each
  // query holds its own pool connection).
  let (exact_rows, forms, vidyut) = tokio::join!(
    match_keys(&state, KeyColumn::Slp1, &keys, &dicts),
    async {
      if with_forms {
        analyze_forms(&state, &keys).await
      } else {
        Ok(Vec::new())
      }
    },
    async {
      if !with_forms {
        return KoshaForms::default();
      }
      let (q, keys) = (q.to_string(), keys.clone());
      tokio::task::spawn_blocking(move || kosha_forms(&q, &keys))
        .await
        .unwrap_or_else(|e| {
          // The dictionaries can still answer.
          eprintln!("search: kosha analysis failed: {e}");
          KoshaForms::default()
        })
    },
  );
  add(exact_rows?, "exact", &mut hits);
  let exact_hits = hits.len();

  // 2. inflected forms → lemma (and root for kṛdanta / conjugation); ending variants
  let forms = forms?;
  let mut form_keys: Vec<String> = Vec::new();
  let table_keys = forms.iter().flat_map(|f| {
    let mut ks = root_variants(&f.lemma_slp1, &f.lemma_slp1);
    if let Some(r) = &f.root_slp1 {
      ks.extend(root_variants(r, r));
    }
    ks
  });
  for k in table_keys.chain(vidyut.keys) {
    if !form_keys.contains(&k) && !keys.contains(&k) {
      form_keys.push(k);
    }
  }
  for k in &keys {
    for v in ending_variants(k) {
      if !form_keys.contains(&v) && !keys.contains(&v) {
        form_keys.push(v);
      }
    }
  }
  add(
    match_keys(&state, KeyColumn::Slp1, &form_keys, &dicts).await?,
    "form",
    &mut hits,
  );

  // 3. loose equality (vowel length, jñ typed as jn, sibilants, …)
  let loose: Vec<String> = {
    let mut v: Vec<String> = keys
      .iter()
      .map(|k| loose_key(k))
      .filter(|k| k.len() >= 2)
      .collect();
    v.dedup();
    v
  };
  // Hits through the kosha alone don't replace it: krishna may stand for more
  // than the one word whose form it could be.
  if hits.len() < 5 || (forms.is_empty() && exact_hits < 5) {
    add(
      match_keys(&state, KeyColumn::Loose, &loose, &dicts).await?,
      "fuzzy",
      &mut hits,
    );
  }

  // 4. prefix (C-collated b-tree range scan)
  if hits.is_empty()
    && let Some(k) = keys.first().filter(|k| k.len() >= 3)
  {
    let mut pq = entry_keys::Entity::find()
      .select_only()
      .column(entry_keys::Column::EntryId)
      .column(entry_keys::Column::DictionaryId)
      .filter(entry_keys::Column::KeySlp1.starts_with(k))
      .order_by_asc(entry_keys::Column::KeySlp1)
      .limit(200);
    if let Some(d) = &dicts {
      pq = pq.filter(entry_keys::Column::DictionaryId.is_in(d.clone()));
    }
    add(pq.into_tuple().all(&state.db).await?, "prefix", &mut hits);
  }

  // 5. did you mean (trigram similarity on loose keys)
  let mut did_you_mean = Vec::new();
  if hits.is_empty()
    && let Some(l) = loose.first()
  {
    let rows = KeyRow::find_by_statement(stmt(
      "select key_slp1 from (
         select key_slp1, similarity(key_loose, $1) as sim from entry_keys
         where key_loose % $1 order by sim desc, key_slp1 limit 60) t
       group by key_slp1 order by max(sim) desc, key_slp1 limit 8",
      vec![l.clone().into()],
    ))
    .all(&state.db)
    .await?;
    did_you_mean = rows
      .into_iter()
      .map(|r| slp1_to_deva(&r.key_slp1))
      .collect();
  }

  let groups = load_groups(&state, hits, limit, all_dicts).await?;
  Ok(Json(SearchResponse {
    query: q.to_string(),
    slp1: keys,
    mode: "sa".to_string(),
    groups,
    forms,
    vidyut_forms: vidyut.forms,
    did_you_mean,
  }))
}

async fn entries_by_ids(state: &AppState, ids: Vec<i32>) -> Result<Vec<Entry>, DbErr> {
  Ok(
    entries::Entity::find()
      .filter(entries::Column::Id.is_in(ids))
      .all(&state.db)
      .await?
      .into_iter()
      .map(Entry::from)
      .collect(),
  )
}

async fn load_groups(
  state: &AppState,
  hits: HashMap<i32, (i32, &'static str)>,
  limit: i64,
  all_dicts: Vec<Dictionary>,
) -> Result<Vec<DictionaryHits>, ApiError> {
  // Per dictionary: order by match rank then book order, keep `limit`.
  let mut per_dict: HashMap<i32, Vec<(usize, i32)>> = HashMap::new();
  for (e, (d, kind)) in &hits {
    let rank = MATCH_RANK.iter().position(|k| k == kind).unwrap_or(9);
    per_dict.entry(*d).or_default().push((rank, *e));
  }
  let mut wanted: Vec<i32> = Vec::new();
  let mut totals: HashMap<i32, i64> = HashMap::new();
  for (d, v) in per_dict.iter_mut() {
    totals.insert(*d, v.len() as i64);
    v.sort();
    wanted.extend(v.iter().take(limit as usize).map(|x| x.1));
  }
  let mut by_id: HashMap<i32, Entry> = entries_by_ids(state, wanted)
    .await?
    .into_iter()
    .map(|e| (e.id, e))
    .collect();

  let mut groups = Vec::new();
  for d in all_dicts {
    let Some(v) = per_dict.get(&d.id) else {
      continue;
    };
    let mut items: Vec<(usize, i32, EntryHit)> = Vec::new();
    for (rank, id) in v.iter().take(limit as usize) {
      if let Some(entry) = by_id.remove(id) {
        let seq = entry.seq;
        items.push((
          *rank,
          seq,
          EntryHit {
            entry,
            match_kind: MATCH_RANK[*rank].to_string(),
            snippet: None,
          },
        ));
      }
    }
    items.sort_by_key(|x| (x.0, x.1));
    groups.push(DictionaryHits {
      total: totals.get(&d.id).copied().unwrap_or(0),
      dictionary: d,
      entries: items.into_iter().map(|x| x.2).collect(),
    });
  }
  Ok(groups)
}

fn escape_mark(s: &str) -> String {
  crate::import::markup::escape(s)
    .replace('\u{1}', "<mark>")
    .replace('\u{2}', "</mark>")
}

#[derive(FromQueryResult)]
struct FtsRow {
  id: i32,
  headline: String,
}

#[derive(FromQueryResult)]
struct FtsTotal {
  dictionary_id: i32,
  total: i64,
}

async fn english(
  state: &AppState,
  q: &str,
  limit: i64,
  dicts: &Option<Vec<i32>>,
  all_dicts: Vec<Dictionary>,
) -> ApiResult<SearchResponse> {
  // Rank: exact English headword (English→Sanskrit works) or exact primary
  // IndoWordNet synset term first, then secondary IndoWordNet synset term,
  // then headword-prefix ×3 × cover density (log-length normalized) × 5 when
  // the term occurs in the first ~40 chars of the gloss (अग्नि: "fire,
  // sacrificial fire"), ties → shorter gloss.
  let iwn_id = all_dicts
    .iter()
    .find(|d| d.slug == "indowordnet")
    .map(|d| d.id);
  let rows = FtsRow::find_by_statement(stmt(
    "with q as (select websearch_to_tsquery('english', $1) as q),
     top as (
       select e.id, e.dictionary_id, e.gloss_en,
              row_number() over (partition by e.dictionary_id order by
                (case when lower(e.headword) = lower($1)
                           or (e.dictionary_id = $4
                               and lower(split_part(split_part(e.gloss_en, ' — ', 1), ', ', 1)) = lower($1))
                      then 2
                      when e.dictionary_id = $4
                           and lower($1) = any(string_to_array(lower(split_part(e.gloss_en, ' — ', 1)), ', '))
                      then 1 else 0 end) desc,
                (case when lower(e.headword) like lower($1) || '%' then 3 else 1 end)
                * ts_rank_cd(e.search_en, q.q, 1)
                * (case when to_tsvector('english', left(e.gloss_en, 40)) @@ q.q then 5 else 1 end) desc,
                length(e.gloss_en), e.seq) as rn
       from entries e, q
       where e.gloss_en is not null and e.search_en @@ q.q
         and ($2::int[] is null or e.dictionary_id = any($2))
     )
     select top.id,
            ts_headline('english', top.gloss_en, q.q,
              'StartSel=\u{1}, StopSel=\u{2}, MaxFragments=2, MaxWords=24, MinWords=8, FragmentDelimiter= … ') as headline
     from top, q where rn <= $3 order by top.dictionary_id, rn",
    vec![q.into(), int_array(dicts.as_ref()), limit.into(), iwn_id.into()],
  ))
  .all(&state.db)
  .await?;

  let totals: HashMap<i32, i64> = FtsTotal::find_by_statement(stmt(
    "select dictionary_id, count(*) as total from entries
     where gloss_en is not null and search_en @@ websearch_to_tsquery('english', $1)
       and ($2::int[] is null or dictionary_id = any($2))
     group by dictionary_id",
    vec![q.into(), int_array(dicts.as_ref())],
  ))
  .all(&state.db)
  .await?
  .into_iter()
  .map(|t| (t.dictionary_id, t.total))
  .collect();

  let order: HashMap<i32, usize> = rows.iter().enumerate().map(|(i, r)| (r.id, i)).collect();
  let snippets: HashMap<i32, String> = rows
    .iter()
    .map(|r| (r.id, escape_mark(&r.headline)))
    .collect();
  let mut entries = entries_by_ids(state, rows.iter().map(|r| r.id).collect()).await?;
  entries.sort_by_key(|e| order.get(&e.id).copied().unwrap_or(usize::MAX));

  // English→Sanskrit works first, then Sanskrit→English by their usual order.
  let mut all_dicts = all_dicts;
  all_dicts.sort_by_key(|d| (d.src_lang != Lang::En, d.sort_order));
  let mut groups = Vec::new();
  for d in all_dicts {
    let es: Vec<EntryHit> = entries
      .iter()
      .filter(|e| e.dictionary_id == d.id)
      .map(|e| EntryHit {
        entry: e.clone(),
        match_kind: "fulltext".to_string(),
        snippet: snippets.get(&e.id).cloned(),
      })
      .collect();
    if !es.is_empty() {
      groups.push(DictionaryHits {
        total: totals.get(&d.id).copied().unwrap_or(es.len() as i64),
        dictionary: d,
        entries: es,
      });
    }
  }
  Ok(Json(SearchResponse {
    query: q.to_string(),
    slp1: vec![],
    mode: "en".to_string(),
    groups,
    forms: vec![],
    vidyut_forms: vec![],
    did_you_mean: vec![],
  }))
}

#[derive(Deserialize)]
pub struct SuggestParams {
  q: Option<String>,
  limit: Option<i64>,
}

#[derive(Serialize, FromQueryResult)]
struct SuggestRow {
  key_slp1: String,
  count: i64,
}

#[derive(Serialize, ToSchema)]
pub struct Suggestion {
  headword: String,
  slp1: String,
  count: i64,
}

#[utoipa::path(
    get,
    path = "/api/suggest",
    operation_id = "search.suggest",
    tag = "search",
    params(
        ("q" = Option<String>, Query, description = "Prefix to autocomplete"),
        ("limit" = Option<i64>, Query, description = "Max suggestions (default 12, max 50)"),
    ),
    responses(
        (status = 200, description = "Prefix autocomplete", body = Vec<Suggestion>),
        (status = 500, description = "Database error", body = super::ErrorBody),
    )
)]
pub async fn suggest(
  State(state): State<AppState>,
  Query(p): Query<SuggestParams>,
) -> ApiResult<Vec<Suggestion>> {
  let limit = p.limit.unwrap_or(12).clamp(1, 50);
  let keys = query_keys(p.q.as_deref().unwrap_or(""));
  let Some(k) = keys.first().filter(|k| !k.is_empty()) else {
    return Ok(Json(vec![]));
  };
  // Bounded prefix scan on the C-collated b-tree, then shortest keys first.
  // Concordances (pāda phrases) are excluded: they are not headwords.
  let rows = SuggestRow::find_by_statement(stmt(
    "with c as (
       select key_slp1 from entry_keys
       where key_slp1 like $1 || '%'
         and dictionary_id not in (select id from dictionaries where kind = 'concordance')
       order by key_slp1 limit 600)
     select key_slp1, count(*) as count from c group by key_slp1
     order by length(key_slp1), key_slp1 limit $2",
    vec![k.clone().into(), limit.into()],
  ))
  .all(&state.db)
  .await?;
  Ok(Json(
    rows
      .into_iter()
      .map(|r| Suggestion {
        headword: slp1_to_deva(&r.key_slp1),
        slp1: r.key_slp1,
        count: r.count,
      })
      .collect(),
  ))
}

#[cfg(test)]
mod tests {
  use super::*;

  fn kosha_of(q: &str) -> KoshaForms {
    kosha_forms(q, &query_keys(q))
  }

  #[test]
  fn kosha_reads_every_script() {
    for (queries, lemma, key) in [
      (
        &["अद्राक्षम्", "adrākṣam", "adrAkSam", "adrAkSham", "adraksham"][..],
        "दृश्",
        "dfS",
      ),
      (
        &["एधाञ्चक्रे", "edhāñcakre", "edhAJcakre", "edhancakre"],
        "एध्",
        "eD",
      ),
      (
        &["दधिभ्याम्", "dadhibhyām", "dadhibhyAm", "dadhibhyam"],
        "दधि",
        "daDi",
      ),
      (&["द्वौ", "dvau"], "द्वि", "dvi"),
      (&["सुधियौ", "sudhiyau"], "सुधी", "suDI"),
      (&["ध्राघते", "dhrāghate", "dhrAghate"], "ध्राघ्", "DrAG"),
      // The end changed by sandhi with a next word.
      (&["रामो", "rāmo", "rAmo"], "राम", "rAma"),
      (&["वनं", "vanaM"], "वन", "vana"),
    ] {
      for q in queries {
        let k = kosha_of(q);
        assert!(
          k.forms.iter().any(|i| i.lemma == lemma),
          "{q}: {:?}",
          k.forms
        );
        assert!(k.keys.iter().any(|x| x == key), "{q}: {:?}", k.keys);
      }
    }
  }

  #[test]
  fn kosha_forms_are_unique_and_bounded() {
    for q in ["राम", "rama", "bhavati", "tad", "द्वौ", "te", "रामः ।"] {
      let forms = kosha_of(q).forms;
      assert!(!forms.is_empty(), "{q}");
      assert!(forms.len() <= MAX_VIDYUT_FORMS, "{q}: {}", forms.len());
      let keys: std::collections::HashSet<&str> = forms.iter().map(|i| i.key.as_str()).collect();
      assert_eq!(keys.len(), forms.len(), "{q}: {forms:?}");
    }
    // The same word twice adds nothing.
    let once = analyze_words(["gacCati".to_string()]);
    assert_eq!(analyze_words(vec!["gacCati".to_string(); 3]), once);
    // Nothing to analyse: several words, no letters, no such form, too long to guess.
    for q in [
      "रामो गच्छति",
      "ramo gacchati",
      "।",
      "123",
      "क्ष्म्र्य",
      &"ta".repeat(100),
    ] {
      let k = kosha_of(q);
      assert!(
        k.forms.is_empty() && k.keys.is_empty(),
        "{q}: {:?}",
        k.forms
      );
    }
  }

  #[test]
  fn keys_of_roots() {
    assert_eq!(dhatu_keys("भू"), ["BU"]);
    assert_eq!(dhatu_keys("गम् + णिच्"), ["gam", "gama"]);
    assert_eq!(dhatu_keys("सम् + गम्"), ["gam", "gama", "saMgam", "saNgam"]);
    assert_eq!(dhatu_keys("वि + आङ् + कृ"), ["kf", "vyAkf"]);
    // A kṛdanta gives its stem, its root and the root with its upasarga.
    let k = kosha_of("उद्भवनम्");
    for key in ["udBavana", "BU", "udBU"] {
      assert!(k.keys.iter().any(|x| x == key), "{key}: {:?}", k.keys);
    }
  }

  fn row(source: &str, id: i32, lemma: &str, label: &str, form: &str, cells: &[i16]) -> FormRow {
    let gender = label.split(" · ").next().unwrap();
    let blank = vec![vec![]; crate::import::paradigms::DECLENSION_CELLS];
    let p = crate::import::paradigms::declension(
      lemma.into(),
      label.into(),
      gender,
      &blank,
      serde_json::json!({}),
    );
    FormRow {
      id,
      source: source.into(),
      lemma: lemma.into(),
      lemma_slp1: deva_key(lemma),
      root: None,
      root_slp1: None,
      label: Some(label.into()),
      form_slp1: deva_key(form),
      cells: cells.to_vec(),
      tables: p.tables,
    }
  }

  #[test]
  fn curated_tables_first() {
    let forms = merge_forms(vec![
      row("heritage_decl", 1, "अधर", "पुमान्", "अधरौ", &[1]),
      // Homonyms of one gender differ in their label only.
      row(
        "ashtadhyayi_shabda",
        8,
        "अधर",
        "पुमान् · अधस्तात्",
        "अधरौ",
        &[1, 4],
      ),
      row(
        "ashtadhyayi_shabda",
        9,
        "अधर",
        "पुमान् · अधरोष्ठमात्रम्",
        "अधरौ",
        &[1, 4],
      ),
    ]);
    let sources: Vec<&str> = forms.iter().map(|f| f.source.as_str()).collect();
    assert_eq!(sources, ["ashtadhyayi_shabda", "heritage_decl"]);
    assert_eq!(forms[0].paradigm_ids, [8, 9]);
    assert_eq!(forms[0].form, "अधरौ");
    assert_eq!(
      forms[0].analysis,
      "पुमान् · प्रथमा · द्विवचनम्; पुमान् · द्वितीया · द्विवचनम्"
    );
  }
}
