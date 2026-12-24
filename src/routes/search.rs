//! `/api/search` and `/api/suggest`.
//!
//! Sanskrit mode cascade: exact SLP1 key, also in the other spellings of the word
//! (संचार ↔ सञ्चार) → inflected form (the inflection tables and vidyut's kosha, side by
//! side), ending variants (ज्ञानम् ↔ ज्ञान) and near spellings (तत्त्व ↔ तत्व) → loose key
//! equality → prefix; when nothing matched, trigram "did you mean" over loose keys.
//!
//! Round trips: one for the exact keys and the form tables (in parallel), one for all
//! keys that follow from them, one for the entries; the loose lookup is a fourth, only
//! with few hits.
//! English mode: full-text search over `entries.search_en`.

use super::{ApiError, ApiResult, Dictionary, Entry, int_array, stmt};
use crate::entities::{
  entries,
  enums::{DictKind, Lang},
};
use crate::state::AppState;
use crate::translit::{
  canon_key, deva_key, ending_variants, form_spellings, is_archaic, loose_key, near_spellings,
  prefix_ranges, query_keys, root_variants, slp1_to_deva, spellings, visarga_stems,
};
use crate::vidyut::kosha::{self, PadaInfo, PadaKind};
use crate::vidyut::{prakriya, sandhi};
use axum::Json;
use axum::extract::{Query, State};
use sea_orm::{ColumnTrait, DbErr, EntityTrait, FromQueryResult, QueryFilter};
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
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
  /// Canonical keys ([`canon_key`]): one lemma whatever its tables spell it like.
  #[serde(skip)]
  lemma_key: String,
  #[serde(skip)]
  root_key: Option<String>,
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

/// The strings in order, each once.
fn unique(keys: impl IntoIterator<Item = String>) -> Vec<String> {
  let mut seen = HashSet::new();
  keys
    .into_iter()
    .filter(|k| !k.is_empty() && seen.insert(k.clone()))
    .collect()
}

const FORMS_SQL: &str =
  "select p.id, p.source, p.lemma, p.lemma_slp1, p.root, p.root_slp1, p.label,
          f.form_slp1, f.cells, coalesce(p.tables, l.layout) as tables
   from paradigm_forms f join paradigms p on p.id = f.paradigm_id
   left join paradigm_layouts l on l.id = p.layout_id
   where f.form_slp1 = any($1)
   order by p.source <> 'ashtadhyayi_shabda', p.id limit 120";

/// Look the query keys up in `paradigm_forms`, in all their spellings.
async fn analyze_forms(state: &AppState, keys: &[String]) -> Result<Vec<FormAnalysis>, ApiError> {
  let forms = unique(keys.iter().flat_map(|k| form_spellings(k)));
  if forms.is_empty() {
    return Ok(vec![]);
  }
  // Cell descriptions only need labels: a layout has the same structure.
  let rows = FormRow::find_by_statement(stmt(FORMS_SQL, vec![forms.into()]))
    .all(&state.db)
    .await?;
  Ok(merge_forms(rows, keys))
}

/// One analysis per (lemma, root, source), however spelled, in [`SOURCE_RANK`] order.
/// A form that is its own stem is skipped (the headword itself, already matched
/// exactly; सञ्चार is not a form of संचार either). A Heritage stem that is also a kṛdanta
/// of some root is shown once, with the root.
fn merge_forms(rows: Vec<FormRow>, typed: &[String]) -> Vec<FormAnalysis> {
  let rows: Vec<(String, FormRow)> = rows
    .into_iter()
    .map(|r| (canon_key(&r.lemma_slp1), r))
    .filter(|(lemma, r)| *lemma != canon_key(&r.form_slp1))
    .collect();
  let kridanta_lemmas: HashSet<String> = rows
    .iter()
    .filter(|(_, r)| r.source == "heritage_kridanta")
    .map(|(lemma, _)| lemma.clone())
    .collect();
  let mut out: Vec<FormAnalysis> = Vec::new();
  for (lemma_key, r) in rows {
    if r.source == "heritage_decl" && kridanta_lemmas.contains(&lemma_key) {
      continue;
    }
    let root_key = r.root_slp1.as_deref().map(canon_key);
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
      .find(|f| f.lemma_key == lemma_key && f.root_key == root_key && f.source == r.source)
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
          if f.analysis != part && !f.analysis.split("; ").any(|a| a == part) {
            f.analysis = format!("{}; {part}", f.analysis);
          }
        }
        // Prefer the spelling the user typed when both forms merged into one lemma.
        if typed.iter().any(|t| t == &r.form_slp1) && !typed.iter().any(|t| *t == deva_key(&f.form))
        {
          f.form = slp1_to_deva(&r.form_slp1);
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
        lemma_key,
        root_key,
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
  let word = sandhi::pada_final(key);
  let mut out = sandhi::final_variants(key);
  // The kosha reads वनं as वनम् itself.
  out.retain(|v| canon_key(v) != canon_key(&word));
  out.insert(0, word);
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

/// How a Sanskrit search found an entry, best first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Match {
  /// The key as typed
  Exact,
  /// The same word in another spelling
  Spelling,
  /// The stem or root of the form, or another ending
  Form,
  /// A near spelling (तत्त्व ↔ तत्व)
  Near,
  /// The same loose key
  Loose,
  Prefix,
}

impl Match {
  /// The API's `match`: only kinds that every client knows.
  fn label(self) -> &'static str {
    match self {
      Match::Exact | Match::Spelling => "exact",
      Match::Form => "form",
      Match::Near | Match::Loose => "fuzzy",
      Match::Prefix => "prefix",
    }
  }
}

/// Entry → its dictionary and best match.
#[derive(Default)]
struct Hits(HashMap<i32, (i32, Match)>);

impl Hits {
  fn add(&mut self, rows: Vec<KeyMatch>, kind: impl Fn(&str) -> Match) {
    for r in rows {
      let found = kind(&r.key);
      self
        .0
        .entry(r.entry_id)
        .and_modify(|(_, best)| *best = found.min(*best))
        .or_insert((r.dictionary_id, found));
    }
  }
}

#[derive(FromQueryResult)]
struct KeyMatch {
  entry_id: i32,
  dictionary_id: i32,
  /// The key that matched.
  key: String,
}

#[derive(Clone, Copy)]
enum KeyColumn {
  Slp1,
  Loose,
}

/// Entries with any of these keys, once per key.
async fn match_keys(
  state: &AppState,
  column: KeyColumn,
  keys: Vec<String>,
  dicts: &Option<Vec<i32>>,
) -> Result<Vec<KeyMatch>, DbErr> {
  if keys.is_empty() {
    return Ok(vec![]);
  }
  let col = match column {
    KeyColumn::Slp1 => "key_slp1",
    KeyColumn::Loose => "key_loose",
  };
  let mut sql =
    format!("select entry_id, dictionary_id, {col} as key from entry_keys where {col} = any($1)");
  let mut values = vec![keys.into()];
  if let Some(d) = dicts {
    sql += " and dictionary_id = any($2)";
    values.push(d.clone().into());
  }
  sql += " limit 5000";
  KeyMatch::find_by_statement(stmt(&sql, values))
    .all(&state.db)
    .await
}

/// Entries whose key is in one of the ranges (`$1` ≤ key < `$2`): bounded scans of the C-collated
/// b-tree, one per range. (Not `like p || '%'`: with a `p` from a row that reads the whole index.)
const PREFIX_SQL: &str = "select k.entry_id, k.dictionary_id, k.key_slp1 as key
   from unnest($1::text[], $2::text[]) as r(lo, hi)
   cross join lateral (
     select entry_id, dictionary_id, key_slp1 from entry_keys
     where key_slp1 >= r.lo and key_slp1 < r.hi
       and ($3::int[] is null or dictionary_id = any($3))
     order by key_slp1 limit 200) k
   limit 200";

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
  let mut hits = Hits::default();

  // 1. key hits, as typed and in the word's other spellings, and 2. inflected-form
  // analysis (the tables, and vidyut's kosha on a blocking thread) are independent:
  // run them concurrently (each query holds its own pool connection).
  let word_keys = unique((keys.iter().cloned()).chain(keys.iter().flat_map(|k| spellings(k))));
  let (exact_rows, forms, vidyut) = tokio::join!(
    match_keys(&state, KeyColumn::Slp1, word_keys.clone(), &dicts),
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
  hits.add(exact_rows?, |k| {
    if keys.iter().any(|typed| typed == k) {
      Match::Exact
    } else {
      Match::Spelling
    }
  });
  let exact_hits = hits.0.len();

  // 2. inflected forms → lemma (and root for kṛdanta / conjugation), ending
  // variants; 3. near spellings: one lookup
  let forms = forms?;
  let fallback_visarga = forms.is_empty() && vidyut.forms.is_empty();
  let form_keys = form_keys(&keys, &forms, vidyut.keys, fallback_visarga);
  let near_keys = keys.iter().flat_map(|k| near_spellings(k));
  let looked_up: HashSet<String> = word_keys.into_iter().collect();
  let more_keys = unique(form_keys.iter().cloned().chain(near_keys))
    .into_iter()
    .filter(|k| !looked_up.contains(k))
    .collect();
  let form_keys: HashSet<String> = form_keys.into_iter().collect();
  hits.add(
    match_keys(&state, KeyColumn::Slp1, more_keys, &dicts).await?,
    |k| {
      if form_keys.contains(k) {
        Match::Form
      } else {
        Match::Near
      }
    },
  );

  // 4. loose equality (vowel length, jñ typed as jn, sibilants, …)
  let loose = unique((keys.iter().map(|k| loose_key(k))).filter(|k| k.len() >= 2));
  // Hits through the kosha alone don't replace it: krishna may stand for more
  // than the one word whose form it could be.
  if hits.0.len() < 5 || (forms.is_empty() && exact_hits < 5) {
    hits.add(
      match_keys(&state, KeyColumn::Loose, loose.clone(), &dicts).await?,
      |_| Match::Loose,
    );
  }

  // 5. prefix
  if hits.0.is_empty()
    && let Some(k) = keys.first().filter(|k| k.len() >= 3)
  {
    let (lo, hi): (Vec<String>, Vec<String>) = prefix_ranges(k).into_iter().unzip();
    let values = vec![lo.into(), hi.into(), int_array(dicts.as_ref())];
    hits.add(
      KeyMatch::find_by_statement(stmt(PREFIX_SQL, values))
        .all(&state.db)
        .await?,
      |_| Match::Prefix,
    );
  }

  // 6. did you mean (trigram similarity on loose keys)
  let mut did_you_mean = Vec::new();
  if hits.0.is_empty()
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

/// Keys to look up for a query's stems and roots (by the tables and by the kosha) and for its other
/// endings, each word in all its spellings. `fallback_visarga` adds `-r` / `-s` stems for a final
/// visarga when neither the tables nor the kosha analyzed the query.
fn form_keys(
  keys: &[String],
  forms: &[FormAnalysis],
  kosha: Vec<String>,
  fallback_visarga: bool,
) -> Vec<String> {
  let tables = forms
    .iter()
    .flat_map(|f| std::iter::once(&f.lemma_key).chain(&f.root_key))
    .flat_map(|k| root_variants(k, k));
  let endings = keys.iter().flat_map(|k| {
    ending_variants(k).into_iter().chain(
      fallback_visarga
        .then(|| visarga_stems(k))
        .into_iter()
        .flatten(),
    )
  });
  // One word is expanded once; the query itself already was.
  let mut seen: HashSet<String> = keys.iter().map(|k| canon_key(k)).collect();
  tables
    .chain(kosha)
    .chain(endings)
    .filter(|k| seen.insert(canon_key(k)))
    .flat_map(|k| spellings(&k))
    .collect()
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
  Hits(hits): Hits,
  limit: i64,
  all_dicts: Vec<Dictionary>,
) -> Result<Vec<DictionaryHits>, ApiError> {
  // Per dictionary: order by match rank then book order, keep `limit`.
  let mut per_dict: HashMap<i32, Vec<(Match, i32)>> = HashMap::new();
  for (e, (d, found)) in hits {
    per_dict.entry(d).or_default().push((found, e));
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
    let mut items: Vec<(Match, i32, EntryHit)> = Vec::new();
    for (found, id) in v.iter().take(limit as usize) {
      if let Some(entry) = by_id.remove(id) {
        let seq = entry.seq;
        items.push((
          *found,
          seq,
          EntryHit {
            entry,
            match_kind: found.label().to_string(),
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
  let limit = p.limit.unwrap_or(12).clamp(1, 50) as usize;
  let keys = query_keys(p.q.as_deref().unwrap_or(""));
  let Some(typed) = keys.first() else {
    return Ok(Json(vec![]));
  };
  // Concordances (pāda phrases) are excluded: they are not headwords.
  let concordances: Vec<i32> = super::all_dictionaries(&state)
    .await?
    .iter()
    .filter(|d| d.kind == DictKind::Concordance)
    .map(|d| d.id)
    .collect();
  let (lo, hi): (Vec<String>, Vec<String>) = prefix_ranges(typed).into_iter().unzip();
  let rows = SuggestRow::find_by_statement(stmt(
    SUGGEST_SQL,
    vec![lo.into(), hi.into(), concordances.into()],
  ))
  .all(&state.db)
  .await?;
  Ok(Json(group_suggestions(rows, typed, limit)))
}

/// Keys in the ranges of a prefix (`$1` ≤ key < `$2`) with their number of entries: index-only,
/// bounded scans of the C-collated b-tree, the typed prefix deeper than its other spellings.
const SUGGEST_SQL: &str = "select k.key_slp1, count(*) as count
   from unnest($1::text[], $2::text[]) with ordinality as r(lo, hi, i)
   cross join lateral (
     select key_slp1 from entry_keys
     where key_slp1 >= r.lo and key_slp1 < r.hi and dictionary_id <> all($3)
     order by key_slp1 limit case when r.i = 1 then 600 else 200 end) k
   group by r.i, k.key_slp1";

/// One suggestion per word, whatever its spellings, with the entries of all of them. Shown is the
/// spelling that goes on from what was typed, but धर्म्म and कमलं only to who types that way, then the
/// commonest. Words that start as typed come first, shortest first.
fn group_suggestions(rows: Vec<SuggestRow>, typed: &str, limit: usize) -> Vec<Suggestion> {
  // Ranges can overlap: a key counts once.
  let mut counts: HashMap<String, i64> = HashMap::new();
  for r in rows {
    let n = counts.entry(r.key_slp1).or_default();
    *n = r.count.max(*n);
  }
  let mut words: HashMap<String, Vec<(&str, i64)>> = HashMap::new();
  for (key, &count) in &counts {
    let word = words.entry(canon_key(key)).or_default();
    word.push((key, count));
  }
  let archaic = is_archaic(typed);
  // (does not start as typed, length, key), then the count
  let mut out: Vec<((bool, usize, &str), i64)> = words
    .values()
    .filter_map(|spelled| {
      let as_typed = spelled.iter().any(|(k, _)| k.starts_with(typed));
      let count = spelled.iter().map(|(_, n)| n).sum();
      let (shown, _) = spelled.iter().min_by_key(|(k, n)| {
        let unusual = is_archaic(k) && !archaic;
        (unusual, !k.starts_with(typed), Reverse(*n), *k)
      })?;
      Some(((!as_typed, shown.len(), *shown), count))
    })
    .collect();
  out.sort();
  out.truncate(limit);
  out
    .into_iter()
    .map(|((_, _, key), count)| Suggestion {
      headword: slp1_to_deva(key),
      slp1: key.to_string(),
      count,
    })
    .collect()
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

  #[test]
  fn kosha_reads_every_spelling() {
    for (queries, lemma, key) in [
      (&["समं", "समम्", "samaM", "samaṁ"][..], "सम", "sama"),
      (
        &["संचारः", "सञ्चारः", "saṁcāraḥ", "samcAraH"],
        "संचार",
        "saMcAra",
      ),
      (&["धर्म्मः", "धर्मः"], "धर्म", "Darma"),
      (&["सँस्कारः", "सꣳस्कारः", "samskAraH"], "संस्कार", "saMskAra"),
      (&["पुनः", "पुनर्"], "पुनर्", "punar"),
      (&["मनः"], "मनस्", "manas"),
    ] {
      for q in queries {
        let k = kosha_of(q);
        let stem = k.forms.iter().find(|i| i.lemma == lemma && i.krt.is_none());
        assert!(stem.is_some(), "{q}: {:?}", k.forms);
        assert!(k.keys.iter().any(|x| x == key), "{q}: {:?}", k.keys);
      }
    }
    // The same readings, whichever way it is written.
    assert_eq!(kosha_of("समं").forms, kosha_of("समम्").forms);
  }

  #[test]
  fn ranks() {
    let hit = |entry_id, key: &str| KeyMatch {
      entry_id,
      dictionary_id: 1,
      key: key.into(),
    };
    let mut hits = Hits::default();
    hits.add(
      vec![hit(1, "saMcAra"), hit(2, "saYcAra"), hit(1, "saYcAra")],
      |k| {
        if k == "saYcAra" {
          Match::Exact
        } else {
          Match::Spelling
        }
      },
    );
    // An entry keeps its best match, in whatever order they come.
    hits.add(vec![hit(2, "car"), hit(3, "car")], |_| Match::Form);
    assert_eq!(hits.0[&1], (1, Match::Exact));
    assert_eq!(hits.0[&2], (1, Match::Exact));
    assert_eq!(hits.0[&3], (1, Match::Form));

    let order = [
      Match::Exact,
      Match::Spelling,
      Match::Form,
      Match::Near,
      Match::Loose,
      Match::Prefix,
    ];
    assert!(order.is_sorted());
    // Open tabs know these kinds and no other.
    let labels = order.map(Match::label);
    assert_eq!(
      labels,
      ["exact", "exact", "form", "fuzzy", "fuzzy", "prefix"]
    );
  }

  #[test]
  fn keys_of_forms() {
    let forms = merge_forms(
      vec![row("heritage_decl", 1, "संचार", "पुमान्", "सञ्चारौ", &[1])],
      &[],
    );
    let keys = form_keys(
      &["saMcArO".to_string()],
      &forms,
      vec!["saYcAra".into(), "car".into()],
      false,
    );
    // The lemma in both spellings, once; its root form with -a; the kosha's root.
    for k in ["saMcAra", "saYcAra", "car"] {
      assert_eq!(keys.iter().filter(|x| *x == k).count(), 1, "{k}: {keys:?}");
    }
    // Endings, from the canonical spelling and in all: समं → सम; पुनः → पुनर् only as fallback.
    let endings = |k: &str, fb: bool| form_keys(&[k.to_string()], &[], vec![], fb);
    assert_eq!(endings("samaM", true), ["sama"]);
    assert_eq!(endings("punaH", false), ["puna"]);
    assert_eq!(endings("punaH", true), ["puna", "punar", "punas"]);
    assert_eq!(endings("kaH", false), ["ka"]);
    assert_eq!(endings("DarmmaH", false), ["Darma", "Darmma"]);
    // Another spelling of the query itself was looked up already.
    assert!(form_keys(&["saYcArE".into()], &[], vec!["saMcArE".into()], false).is_empty());
  }

  #[test]
  fn suggestions_by_word() {
    let rows = |r: &[(&str, i64)]| -> Vec<SuggestRow> {
      r.iter()
        .map(|(k, count)| SuggestRow {
          key_slp1: k.to_string(),
          count: *count,
        })
        .collect()
    };
    let show = |r: &[(&str, i64)], typed: &str, limit| -> Vec<(String, i64)> {
      group_suggestions(rows(r), typed, limit)
        .into_iter()
        .map(|s| (s.slp1, s.count))
        .collect()
    };
    let sancara = [("saYcAra", 6), ("saMcAra", 9), ("saYca", 2)];
    // One word, all its entries, spelled as typed though the other is commoner.
    let as_typed = [("saYca".into(), 2), ("saYcAra".into(), 15)];
    assert_eq!(show(&sancara, "saYc", 12), as_typed);
    assert_eq!(show(&sancara, "saMc", 12)[0], ("saMcAra".into(), 15));
    // अर्द् → अर्ध, not अर्द्ध; धर्म्म only as typed; कमलम्, not कमलं.
    let ardha = [("ardDa", 5), ("arDa", 17), ("ardana", 8)];
    let got = show(&ardha, "ard", 12);
    assert_eq!(got, [("arDa".into(), 22), ("ardana".into(), 8)]);
    let dharma = [("Darmma", 3), ("Darma", 25)];
    assert_eq!(show(&dharma, "Dar", 12), [("Darma".into(), 28)]);
    assert_eq!(show(&dharma, "Darmm", 12), [("Darmma".into(), 28)]);
    let kamala = [("kamalaM", 9), ("kamalam", 1)];
    assert_eq!(show(&kamala, "kama", 12), [("kamalam".into(), 10)]);
    // Overlapping ranges count a key once.
    let twice = [("Darmma", 3), ("Darmma", 3), ("Darma", 25)];
    assert_eq!(show(&twice, "Darmm", 12), [("Darmma".into(), 28)]);
    // Words that start as typed first, then by length; at most `limit`.
    let mixed = [("saNga", 9), ("saMyogita", 1), ("saMSaya", 2)];
    let got: Vec<String> = show(&mixed, "saM", 12).into_iter().map(|s| s.0).collect();
    assert_eq!(got, ["saMSaya", "saMyogita", "saNga"]);
    assert_eq!(show(&mixed, "saM", 1).len(), 1);
    assert_eq!(
      group_suggestions(rows(&dharma), "Dar", 1)[0].headword,
      "धर्म"
    );
    assert!(show(&[], "x", 12).is_empty());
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
    let forms = merge_forms(
      vec![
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
      ],
      &[],
    );
    let sources: Vec<&str> = forms.iter().map(|f| f.source.as_str()).collect();
    assert_eq!(sources, ["ashtadhyayi_shabda", "heritage_decl"]);
    assert_eq!(forms[0].paradigm_ids, [8, 9]);
    assert_eq!(forms[0].form, "अधरौ");
    assert_eq!(
      forms[0].analysis,
      "पुमान् · प्रथमा · द्विवचनम्; पुमान् · द्वितीया · द्विवचनम्"
    );
  }

  #[test]
  fn forms_merge_across_spellings() {
    let forms = merge_forms(
      vec![
        // The stem itself in another spelling is no form of it.
        row("heritage_decl", 1, "संचार", "पुमान्", "सञ्चार", &[7]),
        row("heritage_decl", 2, "संकल्प", "पुमान्", "सङ्कल्पौ", &[1]),
        row("heritage_decl", 3, "सङ्कल्प", "पुमान्", "संकल्पौ", &[1, 4]),
        row("heritage_decl", 4, "वार्त्ता", "स्त्री", "वार्ताः", &[2]),
        row("heritage_decl", 5, "वार्ता", "स्त्री", "वार्ताः", &[2]),
        // Another stem whose form looks like a stem stays.
        row("heritage_decl", 6, "धर्मन्", "नपुंसकम्", "धर्म", &[0]),
      ],
      &["saMkalpO".into()],
    );
    let got: Vec<(&str, &[i32])> = forms
      .iter()
      .map(|f| (f.lemma.as_str(), f.paradigm_ids.as_slice()))
      .collect();
    assert_eq!(
      got,
      [("संकल्प", &[2, 3][..]), ("वार्त्ता", &[4, 5]), ("धर्मन्", &[6])]
    );
    // Typed form spelling wins over an earlier row's alternate spelling.
    assert_eq!(forms[0].form, "संकल्पौ");
    // Each cell once, though both tables have it.
    assert_eq!(
      forms[0].analysis,
      "पुमान् · प्रथमा · द्विवचनम्; पुमान् · द्वितीया · द्विवचनम्"
    );
    assert_eq!(forms[0].cells, [vec![1], vec![1, 4]]);
    assert_eq!(forms[0].lemma_key, "saMkalpa");
  }

  #[test]
  fn kridanta_hides_the_same_stem_in_another_spelling() {
    let mut kridanta = row("heritage_kridanta", 9, "संपन्न", "पुमान्", "सम्पन्नौ", &[1]);
    (kridanta.root, kridanta.root_slp1) = (Some("पद्".into()), Some("pad".into()));
    let forms = merge_forms(
      vec![
        row("heritage_decl", 1, "सम्पन्न", "पुमान्", "सम्पन्नौ", &[1]),
        kridanta,
      ],
      &[],
    );
    assert_eq!(forms.len(), 1);
    assert_eq!(forms[0].source, "heritage_kridanta");
  }
}
