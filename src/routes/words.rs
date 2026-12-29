//! Common, learner-friendly words that show a varṇa, akṣara or syllable (`/api/words/find`, and the
//! MCP tool `find_words_by_akshara`), with their nominative singular and short glosses.

use super::{ApiError, Dictionary, stmt};
use crate::agent::text::{senses_text, truncate};
use crate::state::AppState;
use crate::translit::{
  anusvaras, canon_key, class_nasals, clean_slp1, deva_key, has_devanagari, has_iast, iast_key,
  is_archaic, is_consonant, nasal_as_anusvara, query_keys, slp1_to_deva, spellings,
};
use crate::vidyut::kosha;
use crate::vidyut::prakriya::{self, LingaId, StemArgs, VacanaId};
use axum::Json;
use axum::extract::{Query, State};
use axum::http::header;
use axum::response::IntoResponse;
use regex::Regex;
use schemars::JsonSchema;
use sea_orm::{FromQueryResult, Value};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};
use std::sync::LazyLock;
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

/// OpenAPI route registration (paths served by [`crate::app::router`] (API stable)).
pub fn openapi_router() -> OpenApiRouter<AppState> {
  OpenApiRouter::new().routes(routes!(find))
}

/// Works whose headwords a learner is likely to meet, searched by default.
const TIER_1: &[&str] = &[
  "mw",
  "apte",
  "macdonell",
  "shabda-sagara",
  "indowordnet",
  "amarakosha",
];
/// Searched too when those have next to nothing.
const TIER_2: &[&str] = &[
  "vacaspatyam",
  "kalpadruma",
  "apte-hi",
  "bhsd",
  "rv-padasvara",
];
/// Short works: a word they have is a common one.
const SELECTIVE: &[&str] = &["macdonell", "indowordnet", "amarakosha"];
/// The works glosses are taken from, best first; any other searched work after them.
const GLOSS_ORDER: &[&str] = &["apte", "macdonell", "indowordnet", "mw", "shabda-sagara"];

const MAX_QUERY_CHARS: usize = 30;
/// Fewer candidates than this in the first tier: the second is searched too.
const FEW_IN_TIER_1: usize = 5;
/// Fewer words than this that start with the target: those that have it elsewhere are added.
const FEW_PREFIXES: usize = 8;
/// Keys taken from the database per pass, to be ranked here.
const MAX_ROWS: i32 = 120;
/// Candidates whose articles are read beyond those asked for, as roots among them move down.
const SPARE: usize = 20;
const MAX_GLOSSES: usize = 4;
const GLOSS_CHARS: usize = 220;
/// Nominatives given for one word.
const MAX_NOMINATIVES: usize = 4;

#[derive(Deserialize, JsonSchema, IntoParams, Clone, Debug, Default)]
#[into_params(parameter_in = Query)]
pub struct FindWordsParams {
  /// Target varṇa, akṣara or syllable, in Devanagari (अ, का, ङ, क्ष, कॢ) or SLP1 (a, kA, Na, kza,
  /// kx). At most 30 characters.
  pub q: String,
  /// "prefer_prefix" (default): words that start with the target, and when there are few, words
  /// that have it elsewhere; for ङ ञ ण ळ and halanta targets (क्), which hardly start a word, always
  /// anywhere. "prefix": only at the start. "contains": anywhere.
  pub mode: Option<String>,
  /// false: the exact sounds (क finds कमल, not काक or क्रम). true: the consonant with any vowel or in
  /// a conjunct (ङ finds गङ्गा). Default: true for ङ ञ ण ळ and halanta targets, else false.
  pub allow_conjunct: Option<bool>,
  /// Leave out words that have ञ only in ज्ञ, where it cannot be seen. Default: true when the target
  /// is ञ.
  pub exclude_jnya: Option<bool>,
  /// Comma-separated dictionary slugs to search instead of the default ones.
  pub dicts: Option<String>,
  /// Shortest word, in SLP1 letters (default 2).
  pub min_len: Option<usize>,
  /// Longest word, in SLP1 letters (default 14, max 40).
  pub max_len: Option<usize>,
  /// Number of words (default 25, max 60).
  pub limit: Option<usize>,
  /// Give the nominative singular (प्रथमा एकवचनम्) of each word (default true).
  pub with_nominative: Option<bool>,
}

#[derive(Serialize, ToSchema, Debug)]
pub struct FindWordsResponse {
  pub query: String,
  /// The target in SLP1.
  pub slp1: String,
  /// `prefix` | `contains` | `prefix+contains`
  pub effective_mode: String,
  /// `tier1` | `tier1+tier2` | `custom` (`dicts` was given)
  pub tier_used: String,
  /// Headword keys that match, spelling variants counted apart; `words` are the best of them.
  pub total_candidates: usize,
  /// Best first.
  pub words: Vec<WordCandidate>,
}

#[derive(Serialize, ToSchema, Debug)]
pub struct WordCandidate {
  /// Stem (prātipadika), Devanagari. Nasals are written as those of their class (अङ्क, not अंक).
  pub stem: String,
  pub slp1: String,
  /// Nominative forms, one or more per gender. Empty for indeclinables and roots, and with
  /// `with_nominative=false`.
  pub nominatives: Vec<NominativeForm>,
  /// `prefix` | `contains`
  pub match_position: String,
  pub score: f32,
  /// Corpus frequency on a log scale, 0 (not seen) to about 0.8.
  pub commonness: f32,
  /// Number of searched dictionaries that have the word.
  pub dict_count: usize,
  /// Among the curated declensions of ashtadhyayi.com.
  pub in_ashtadhyayi_shabda: bool,
  /// Their slugs.
  pub dicts: Vec<String>,
  pub glosses: Vec<WordGloss>,
}

#[derive(Serialize, ToSchema, Debug, Clone, PartialEq)]
pub struct NominativeForm {
  /// Devanagari
  pub form: String,
  /// `pum` | `stri` | `napumsaka`; null when not known or the same in all three.
  pub linga: Option<String>,
  /// `eka`; `dvi` or `bahu` only for a word that has no singular (पञ्चन् → पञ्च).
  pub vacana: String,
  /// `ashtadhyayi_shabda` (curated table) | `apte` (its headword) | `vidyut` (generated)
  pub source: String,
}

#[derive(Serialize, ToSchema, Debug)]
pub struct WordGloss {
  /// Dictionary slug
  pub dict: String,
  pub headword: String,
  /// Plain text, shortened.
  pub gloss: String,
}

// --- The target ----------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
  PreferPrefix,
  Prefix,
  Contains,
}

/// What to look for.
#[derive(Debug)]
struct Target {
  slp1: String,
  /// The sounds a word must have: `slp1`, without its inherent `a` when conjuncts are allowed.
  needle: String,
  mode: Mode,
  /// ञ of ज्ञ does not count.
  exclude_jnya: bool,
}

impl Target {
  fn new(p: &FindWordsParams) -> Result<Target, ApiError> {
    let q = p.q.trim();
    if q.chars().count() > MAX_QUERY_CHARS {
      return Err(ApiError::bad_request(format!(
        "q is longer than {MAX_QUERY_CHARS} characters"
      )));
    }
    // ASCII is SLP1 as it is (Na is ङ), not one of the schemes the search box guesses at.
    let slp1 = if has_devanagari(q) {
      query_keys(q).into_iter().next().unwrap_or_default()
    } else if has_iast(q) {
      iast_key(q)
    } else {
      clean_slp1(q)
    };
    let bytes = slp1.as_bytes();
    let (Some(&first), Some(&last)) = (bytes.first(), bytes.last()) else {
      return Err(ApiError::bad_request(
        "q is required: a varṇa, akṣara or syllable",
      ));
    };
    let halanta = is_consonant(last);
    let rare = matches!(slp1.as_str(), "Na" | "Ya" | "Ra" | "La");
    let mode = match p.mode.as_deref().map(str::trim) {
      None | Some("" | "prefer_prefix") => {
        // No word to learn starts with ङा or णि either.
        if halanta || matches!(first, b'N' | b'Y' | b'R' | b'L') {
          Mode::Contains
        } else {
          Mode::PreferPrefix
        }
      }
      Some("prefix") => Mode::Prefix,
      Some("contains") => Mode::Contains,
      Some(m) => {
        return Err(ApiError::bad_request(format!(
          "unknown mode {m}: prefer_prefix, prefix or contains"
        )));
      }
    };
    let needle = match slp1.strip_suffix('a') {
      Some(stem)
        if p.allow_conjunct.unwrap_or(rare) && stem.bytes().last().is_some_and(is_consonant) =>
      {
        stem.to_string()
      }
      _ => slp1.clone(),
    };
    // Of a target that has ज्ञ itself there is nothing to leave out.
    let exclude_jnya = !slp1.contains("jY") && p.exclude_jnya.unwrap_or(first == b'Y');
    // Common single vowels match vowel signs inside virtually every consonant across 100k–300k
    // rows; independent svaras always have prefix hits, while rare F/x/X (ॠ/ऌ/ॡ) legitimately
    // need contains mode.
    if mode == Mode::Contains && needle.len() == 1 && b"aAiIuUfeEoO".contains(&needle.as_bytes()[0])
    {
      return Err(ApiError::bad_request(
        "contains mode needs a consonant, syllable, or rare vowel (ॠ, ऌ, ॡ)",
      ));
    }
    Ok(Target {
      slp1,
      needle,
      mode,
      exclude_jnya,
    })
  }

  /// The needle in every way works write it: ङ is also the anusvāra of संकल्प.
  fn patterns(&self) -> Vec<String> {
    let mut out = vec![self.needle.clone()];
    let mut add = |s: String| {
      if !out.contains(&s) {
        out.push(s);
      }
    };
    add(class_nasals(&self.needle));
    add(anusvaras(&self.needle));
    if let Some((&last, before)) = self.needle.as_bytes().split_last() {
      let before = String::from_utf8_lossy(before);
      for m in nasal_as_anusvara(last) {
        add(format!("{before}{m}"));
      }
    }
    out
  }

  fn is_in(&self, key: &str) -> bool {
    if self.exclude_jnya {
      key.replace("jY", "-").contains(&self.needle)
    } else {
      key.contains(&self.needle)
    }
  }

  /// The spelling to show: with class nasals (अङ्क), unless only another one has the target (अं).
  fn shown(&self, key: &str) -> String {
    let class = class_nasals(key);
    if self.is_in(&class) {
      return class;
    }
    let others = [key.to_string(), anusvaras(key)];
    others.into_iter().find(|k| self.is_in(k)).unwrap_or(class)
  }

  /// A Devanagari form in the spelling to show.
  fn shown_form(&self, form: &str) -> String {
    let key = deva_key(form);
    let shown = self.shown(&key);
    if shown == key {
      form.to_string()
    } else {
      slp1_to_deva(&shown)
    }
  }
}

// --- Candidates ----------------------------------------------------------------------------------

#[derive(FromQueryResult)]
struct KeyRow {
  key_slp1: String,
  dictionary_ids: Vec<i32>,
  total: i64,
}

/// A word: its keys in every spelling found.
#[derive(Debug)]
struct Candidate {
  keys: Vec<String>,
  slp1: String,
  dictionary_ids: BTreeSet<i32>,
}

/// Headword keys that match (`MATCH`), those in most works first. The curated declensions are
/// aggregated with them rather than joined: how many keys match cannot be estimated, and a planner
/// that guesses "one" picks a nested loop that takes seconds. Apte's declined headwords (कमलम्, next
/// to the stem कमल) are dropped at the end, so that this is asked of few rows.
const CANDIDATES_SQL: &str = "with keyed as (
     select key_slp1, dictionary_id, false as shabda from entry_keys
     where dictionary_id = any($1) and kind in ('headword', 'pratipadika')
       and length(key_slp1) between $2 and $3 and (MATCH)
     union all
     select lemma_slp1, null, true from paradigms where source = 'ashtadhyayi_shabda'),
   grouped as (
     select key_slp1,
            array_agg(distinct dictionary_id) filter (where dictionary_id is not null)
              as dictionary_ids,
            count(distinct dictionary_id)
              + count(distinct dictionary_id) filter (where dictionary_id = any($4))
              + case when bool_or(shabda) then 3 else 0 end as rank
     from keyed group by key_slp1 having count(dictionary_id) > 0),
   top as (
     select *, count(*) over () as total from grouped
     order by rank desc, length(key_slp1), key_slp1 limit $5)
   select t.key_slp1, t.dictionary_ids, t.total from top t
   where exists (
     select 1 from entry_keys k
     where k.key_slp1 = t.key_slp1 and k.dictionary_id = any($1)
       and (k.kind = 'pratipadika' or (k.kind = 'headword' and not exists (
         select 1 from entry_keys p
         where p.entry_id = k.entry_id and p.kind = 'pratipadika'))))
   order by t.rank desc, length(t.key_slp1), t.key_slp1";

/// Works to search and how long the words may be.
struct Scope {
  dictionary_ids: Vec<i32>,
  selective: Vec<i32>,
  min_len: i32,
  max_len: i32,
}

/// One pass over the headwords: those that start with the target, or have it anywhere.
async fn matching(
  state: &AppState,
  target: &Target,
  scope: &Scope,
  prefix: bool,
) -> Result<Vec<KeyRow>, ApiError> {
  let mut values: Vec<Value> = vec![
    scope.dictionary_ids.clone().into(),
    scope.min_len.into(),
    scope.max_len.into(),
    scope.selective.clone().into(),
    MAX_ROWS.into(),
  ];
  let mut bind = |v: String| {
    values.push(v.into());
    format!("${}", values.len())
  };
  let patterns = target.patterns();
  let condition = if prefix {
    // `~` sorts after every letter: a range of the C-collated index.
    let ranges = patterns.iter().map(|p| {
      let (from, to) = (bind(p.clone()), bind(format!("{p}~")));
      format!("(key_slp1 >= {from} and key_slp1 < {to})")
    });
    ranges.collect::<Vec<_>>().join(" or ")
  } else {
    let key = if target.exclude_jnya {
      "replace(key_slp1, 'jY', '-')"
    } else {
      "key_slp1"
    };
    // Patterns are SLP1 letters only (`clean_slp1`), but escaped all the same.
    let likes = patterns
      .iter()
      .map(|p| format!("{key} like {}", bind(format!("%{}%", like_escape(p)))));
    likes.collect::<Vec<_>>().join(" or ")
  };
  let sql = CANDIDATES_SQL.replace("MATCH", &condition);
  Ok(
    KeyRow::find_by_statement(stmt(&sql, values))
      .all(&state.db)
      .await?,
  )
}

fn like_escape(s: &str) -> String {
  s.replace('\\', "\\\\")
    .replace('%', "\\%")
    .replace('_', "\\_")
}

/// Keys that are one word in different spellings (अंक, अङ्क) become one candidate.
fn merge_spellings(target: &Target, rows: impl IntoIterator<Item = KeyRow>) -> Vec<Candidate> {
  let mut at: HashMap<String, usize> = HashMap::new();
  let mut out: Vec<Candidate> = Vec::new();
  for r in rows {
    let slp1 = target.shown(&r.key_slp1);
    let i = *at.entry(canon_key(&r.key_slp1)).or_insert_with(|| {
      out.push(Candidate {
        keys: Vec::new(),
        slp1: slp1.clone(),
        dictionary_ids: BTreeSet::new(),
      });
      out.len() - 1
    });
    let c = &mut out[i];
    if is_archaic(&c.slp1) && !is_archaic(&slp1) {
      c.slp1 = slp1;
    }
    if !c.keys.contains(&r.key_slp1) {
      c.keys.push(r.key_slp1);
    }
    c.dictionary_ids.extend(r.dictionary_ids);
  }
  out
}

struct Found {
  candidates: Vec<Candidate>,
  total: usize,
  effective_mode: &'static str,
}

async fn candidates(
  state: &AppState,
  target: &Target,
  scope: &Scope,
  limit: usize,
) -> Result<Found, ApiError> {
  let total = |rows: &[KeyRow]| rows.first().map_or(0, |r| r.total.max(0) as usize);
  let mut rows = matching(state, target, scope, target.mode != Mode::Contains).await?;
  let mut found = Found {
    total: total(&rows),
    effective_mode: if target.mode == Mode::Contains {
      "contains"
    } else {
      "prefix"
    },
    candidates: Vec::new(),
  };
  if target.mode == Mode::PreferPrefix {
    let prefixed = merge_spellings(target, rows.drain(..).collect::<Vec<_>>());
    if prefixed.len() >= limit.min(FEW_PREFIXES) {
      found.candidates = prefixed;
      return Ok(found);
    }
    // All that start with it are among those that have it.
    rows = matching(state, target, scope, false).await?;
    found.total = total(&rows).max(found.total);
    found.effective_mode = "prefix+contains";
    found.candidates = prefixed;
    for c in merge_spellings(target, rows) {
      let known = found
        .candidates
        .iter()
        .any(|p| canon_key(&p.slp1) == canon_key(&c.slp1));
      if !known {
        found.candidates.push(c);
      }
    }
    return Ok(found);
  }
  found.candidates = merge_spellings(target, rows);
  Ok(found)
}

// --- Ranking -------------------------------------------------------------------------------------

/// Three to nine letters make a word that is easy to read.
fn length_bonus(slp1: &str) -> f32 {
  match slp1.len() {
    0 | 1 => -1.5,
    3..=9 => 1.0,
    2 | 10 | 11 => 0.0,
    n => -0.25 * (n as f32 - 11.0),
  }
}

fn score(
  dict_count: usize,
  selective: usize,
  shabda: bool,
  commonness: f32,
  slp1: &str,
  boosted: bool,
) -> f32 {
  dict_count as f32
    + selective as f32
    + if shabda { 3.0 } else { 0.0 }
    + 3.0 * commonness
    + length_bonus(slp1)
    + if boosted { 4.0 } else { 0.0 }
}

/// Taken from a verbal root (कॢप्, लिख्): the works list it, but nobody meets it as a word.
const ROOT_PENALTY: f32 = 5.0;

struct Ranked {
  candidate: Candidate,
  score: f32,
  commonness: f32,
  prefix: bool,
}

/// Best first; then the shorter word.
fn sort_ranked(ranked: &mut [Ranked]) {
  let len = |r: &Ranked| r.candidate.slp1.len();
  ranked.sort_by(|a, b| {
    (b.score.total_cmp(&a.score))
      .then_with(|| len(a).cmp(&len(b)))
      .then_with(|| a.candidate.slp1.cmp(&b.candidate.slp1))
  });
}

/// Whether an article is a verbal root's: it starts with the class (`cl. 1. P.`, Apte's `10 U.`,
/// Śabdasāgara's `r. 6th cl.`) or, in Macdonell, with the root in capitals.
fn is_root_article(dict: &str, text: &str) -> bool {
  static CLASS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
      r"^(?:\([^)]*\) ?|I\. |\d\. |Ved\. )*(?:cl\. ?\d|\d{1,2} (?:P|U|A|Ā)\.|r\. ?\d{1,2}(?:st|nd|rd|th)\b)",
    )
    .expect("valid regex")
  });
  static CAPITALS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:\d\. )?\p{Lu}[\p{Lu}\p{M}]+[ ,]").expect("valid regex"));
  CLASS.is_match(text) || (dict == "macdonell" && CAPITALS.is_match(text))
}

// --- Nominatives ---------------------------------------------------------------------------------

/// The nominative row of a curated declension.
#[derive(FromQueryResult, Clone)]
struct ShabdaRow {
  lemma_slp1: String,
  label: Option<String>,
  eka: String,
  dvi: String,
  bahu: String,
}

/// `forms`: the cells row by row, joined by `|` (`crate::import::paradigms`).
const SHABDA_SQL: &str = "select lemma_slp1, label, split_part(forms, '|', 1) as eka,
     split_part(forms, '|', 2) as dvi, split_part(forms, '|', 3) as bahu
   from paradigms
   where source = 'ashtadhyayi_shabda' and lemma_slp1 = any($1) and forms is not null
   order by seq";

fn linga_of_label(label: &str) -> Option<LingaId> {
  if label.starts_with("पुमान्") {
    Some(LingaId::Pum)
  } else if label.starts_with("स्त्री") {
    Some(LingaId::Stri)
  } else if label.starts_with("नपुंसक") {
    Some(LingaId::Napumsaka)
  } else {
    None
  }
}

fn linga_id(l: LingaId) -> &'static str {
  match l {
    LingaId::Pum => "pum",
    LingaId::Stri => "stri",
    LingaId::Napumsaka => "napumsaka",
  }
}

fn vacana_id(v: VacanaId) -> &'static str {
  match v {
    VacanaId::Eka => "eka",
    VacanaId::Dvi => "dvi",
    VacanaId::Bahu => "bahu",
  }
}

/// The singulars; for a word that has none (पञ्चन्, अप्) the dual or plural.
fn curated_nominatives(target: &Target, rows: &[&ShabdaRow]) -> Vec<NominativeForm> {
  for (vacana, cell) in [
    (VacanaId::Eka, (|r| &r.eka) as fn(&ShabdaRow) -> &String),
    (VacanaId::Dvi, |r| &r.dvi),
    (VacanaId::Bahu, |r| &r.bahu),
  ] {
    let mut out: Vec<NominativeForm> = Vec::new();
    for r in rows {
      let linga = linga_of_label(r.label.as_deref().unwrap_or_default());
      for form in cell(r).split(',').map(str::trim).filter(|f| !f.is_empty()) {
        push_form(&mut out, target, form, linga, vacana, "ashtadhyayi_shabda");
      }
    }
    if !out.is_empty() {
      return out;
    }
  }
  Vec::new()
}

fn push_form(
  out: &mut Vec<NominativeForm>,
  target: &Target,
  form: &str,
  linga: Option<LingaId>,
  vacana: VacanaId,
  source: &str,
) {
  let f = NominativeForm {
    form: target.shown_form(form),
    linga: linga.map(|l| linga_id(l).to_string()),
    vacana: vacana_id(vacana).to_string(),
    source: source.to_string(),
  };
  if out.len() < MAX_NOMINATIVES && !out.contains(&f) {
    out.push(f);
  }
}

/// Whether an article is marked as an indeclinable (`ind.`) at the start.
fn is_indeclinable(text: &str) -> bool {
  static IND: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:\([^)]*\) ?|I\. |\d\. |Ved\. )*ind\.").expect("valid regex"));
  IND.is_match(text)
}

/// Apte lists nominals in the nominative (अङ्कः, कमलम्); those in आ / ई are both stem and nominative.
fn apte_nominatives(target: &Target, entries: &[&EntryRow]) -> Vec<NominativeForm> {
  let mut out = Vec::new();
  for e in entries.iter().filter(|e| e.dict == "apte") {
    if is_root_article("apte", &e.text) || is_indeclinable(&e.text) {
      continue;
    }
    let (headword, stem) = (deva_key(&e.headword), e.key_slp1.as_str());
    let linga = if headword == stem {
      // Not an indeclinable (पुनः, सदा), a root (दा, स्था), or a stem Apte leaves bare (राजन्).
      if !stem.ends_with(['A', 'I']) {
        continue;
      }
      let g = genders(&e.text);
      if !g.is_empty() && !g.contains(&LingaId::Stri) {
        continue;
      }
      Some(LingaId::Stri)
    } else if headword.ends_with('m') {
      Some(LingaId::Napumsaka)
    } else if headword.ends_with('H') {
      // कविः, मतिः: the ending does not tell.
      stem.ends_with('a').then_some(LingaId::Pum)
    } else {
      continue;
    };
    push_form(&mut out, target, &e.headword, linga, VacanaId::Eka, "apte");
  }
  out
}

/// The genders the start of an article gives: `m.`, `mfn.`, `f(ई)n.`, `m. n.`, Apte's `a.`
/// (adjective), or in the Sanskrit and Hindi works पुं, स्त्री, नपुं.
fn genders(article: &str) -> Vec<LingaId> {
  static LATIN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?:^|[\s,(;])(m?(?:\([^)]*\))?f?(?:\([^)]*\))?n?)\.").expect("valid regex")
  });
  let head: String = article.chars().take(40).collect();
  if head.starts_with("a. ") {
    return vec![LingaId::Pum, LingaId::Stri, LingaId::Napumsaka];
  }
  let mut marks = String::new();
  // Matches share the space between them (`m. n.`): each is looked for from the last one's end.
  let mut at = 0;
  while let Some(c) = LATIN.captures_at(&head, at) {
    let (all, m) = (c.get(0).expect("group 0"), c.get(1).expect("group 1"));
    let mut depth = 0;
    marks.extend(m.as_str().chars().filter(|c| {
      match c {
        '(' => depth += 1,
        ')' => depth -= 1,
        _ => {}
      }
      depth == 0 && *c != ')'
    }));
    at = all.end();
  }
  let neuter = head.contains("नपुं") || head.contains("क्ली");
  let has = |latin: char, deva: bool| marks.contains(latin) || deva;
  [
    (LingaId::Pum, has('m', head.replace("नपुं", "").contains("पुं"))),
    (LingaId::Stri, has('f', head.contains("स्त्री"))),
    (LingaId::Napumsaka, has('n', neuter)),
  ]
  .into_iter()
  .filter_map(|(l, yes)| yes.then_some(l))
  .collect()
}

/// The nominative singular Pāṇini's grammar gives a stem. vidyut does not know ळ, so it is declined
/// as ल and put back.
fn decline_singular(slp1: &str, linga: LingaId) -> Vec<String> {
  let stem = slp1_to_deva(&slp1.replace('L', "l"));
  let Ok(d) = prakriya::decline(&StemArgs::Basic { stem }, linga) else {
    return Vec::new();
  };
  let forms = d
    .forms
    .into_iter()
    .next()
    .and_then(|r| r.into_iter().next());
  let forms = forms.unwrap_or_default().into_iter();
  if !slp1.contains('L') {
    return forms.collect();
  }
  let restore = |form: String| {
    let mut key = deva_key(&form).into_bytes();
    for (i, _) in slp1.match_indices('L') {
      if key.get(i) == Some(&b'l') {
        key[i] = b'L';
      }
    }
    slp1_to_deva(&String::from_utf8_lossy(&key))
  };
  forms.map(restore).collect()
}

/// Whether an article notes a feminine stem in `-ī` (e.g. `mf(ई)n.`, `mf(ī)n.`, `f(ई)`).
fn has_feminine_i_hint(article: &str) -> bool {
  let head: String = article.chars().take(40).collect();
  head.contains("f(ई)") || head.contains("f(ī)") || head.contains("f. (ई)")
}

/// Generated nominatives, in the genders the articles give.
fn generated_nominatives(
  target: &Target,
  slp1: &str,
  entries: &[&EntryRow],
) -> Vec<NominativeForm> {
  let mut lingas: Vec<LingaId> = Vec::new();
  let mut fem_i = false;
  for e in entries {
    // The works that give the gender first agree on it; do not collect every work's homonyms.
    lingas = genders(&e.text);
    if !lingas.is_empty() {
      fem_i = has_feminine_i_hint(&e.text);
      break;
    }
  }
  let mut out = Vec::new();
  for l in lingas {
    let declined_slp1 = if l == LingaId::Stri && fem_i && slp1.ends_with('a') {
      format!("{}I", &slp1[..slp1.len() - 1])
    } else {
      slp1.to_string()
    };
    for form in decline_singular(&declined_slp1, l) {
      push_form(&mut out, target, &form, Some(l), VacanaId::Eka, "vidyut");
    }
  }
  out
}

// --- Entries -------------------------------------------------------------------------------------

#[derive(FromQueryResult)]
struct RawEntryRow {
  key_slp1: String,
  dictionary_id: i32,
  headword: String,
  gloss_en: Option<String>,
  senses: Vec<String>,
}

struct EntryRow {
  key_slp1: String,
  dict: String,
  headword: String,
  /// Plain text of the article's start.
  text: String,
}

/// The fullest article of each work ($2) for a key, and up to four of Apte's ($3), which has one for
/// each gender. Only the start of them.
const ENTRIES_SQL: &str = "select key_slp1, dictionary_id, headword, gloss_en, senses from (
     select k.key_slp1, k.dictionary_id, e.headword, left(e.gloss_en, 600) as gloss_en,
            array(select left(s, 2000) from unnest(e.senses[1:3]) s) as senses,
            row_number() over (partition by k.key_slp1, k.dictionary_id
              order by coalesce(e.gloss_en, '') ~* '^see\\M', length(coalesce(e.gloss_en, '')) desc,
                       e.seq) as rn
     from entry_keys k join entries e on e.id = k.entry_id
     where k.key_slp1 = any($1) and k.dictionary_id = any($2)
       and k.kind in ('headword', 'pratipadika')) x
   where rn <= case when dictionary_id = any($3) then 4 else 1 end
   order by rn";

async fn entries_of(
  state: &AppState,
  dicts: &[Dictionary],
  keys: Vec<String>,
  dictionary_ids: &[i32],
) -> Result<Vec<EntryRow>, ApiError> {
  let apte = ids(dicts, &["apte"]);
  // Apte is read for the nominatives even when it is not searched.
  let mut read = dictionary_ids.to_vec();
  read.extend(apte.iter().filter(|id| !dictionary_ids.contains(id)));
  let rows = RawEntryRow::find_by_statement(stmt(
    ENTRIES_SQL,
    vec![keys.into(), read.into(), apte.into()],
  ))
  .all(&state.db)
  .await?;
  let order = |slug: &str| {
    let listed = GLOSS_ORDER.iter().position(|s| *s == slug);
    listed.unwrap_or(GLOSS_ORDER.len())
  };
  let mut out: Vec<EntryRow> = rows
    .into_iter()
    .filter_map(|r| {
      let dict = dicts.iter().find(|d| d.id == r.dictionary_id)?;
      let text = match r.gloss_en.filter(|g| !g.trim().is_empty()) {
        Some(g) => g,
        None => senses_text(&r.senses),
      };
      Some(EntryRow {
        key_slp1: r.key_slp1,
        dict: dict.slug.clone(),
        headword: r.headword,
        text: text.split_whitespace().collect::<Vec<_>>().join(" "),
      })
    })
    .collect();
  // Stable: within a work the fullest article stays first.
  out.sort_by_key(|e| order(&e.dict));
  Ok(out)
}

/// One gloss from each work, the best works first.
fn glosses(entries: &[&EntryRow], searched: &[&str]) -> Vec<WordGloss> {
  let mut out: Vec<WordGloss> = Vec::new();
  for e in entries {
    if out.len() == MAX_GLOSSES {
      break;
    }
    let wanted = searched.contains(&e.dict.as_str()) && !e.text.is_empty();
    if wanted && !out.iter().any(|g| g.dict == e.dict) {
      out.push(WordGloss {
        dict: e.dict.clone(),
        headword: e.headword.clone(),
        gloss: truncate(e.text.clone(), GLOSS_CHARS).0,
      });
    }
  }
  out
}

// --- The search ----------------------------------------------------------------------------------

fn ids(dicts: &[Dictionary], slugs: &[&str]) -> Vec<i32> {
  dicts
    .iter()
    .filter(|d| slugs.contains(&d.slug.as_str()))
    .map(|d| d.id)
    .collect()
}

/// `dicts` as ids; an unknown slug is an error, as it would only make the result smaller.
fn custom_ids(all: &[Dictionary], dicts: Option<&str>) -> Result<Option<Vec<i32>>, ApiError> {
  let slugs: Vec<&str> = dicts
    .unwrap_or_default()
    .split(',')
    .map(str::trim)
    .filter(|s| !s.is_empty())
    .collect();
  if slugs.is_empty() {
    return Ok(None);
  }
  if let Some(unknown) = slugs.iter().find(|s| !all.iter().any(|d| d.slug == **s)) {
    return Err(ApiError::bad_request(format!(
      "unknown dictionary: {unknown}"
    )));
  }
  Ok(Some(ids(all, &slugs)))
}

async fn blocking<T: Send + 'static>(
  f: impl FnOnce() -> T + Send + 'static,
) -> Result<T, ApiError> {
  tokio::task::spawn_blocking(f)
    .await
    .map_err(|e| ApiError::internal(e.to_string()))
}

/// Shared by the REST endpoint and the MCP tool.
pub async fn find_words(
  state: &AppState,
  p: FindWordsParams,
) -> Result<FindWordsResponse, ApiError> {
  let target = Target::new(&p)?;
  let limit = p.limit.unwrap_or(25).clamp(1, 60);
  let min_len = p.min_len.unwrap_or(2).clamp(1, 30);
  let max_len = p.max_len.unwrap_or(14).clamp(2, 40);
  if min_len > max_len {
    return Err(ApiError::bad_request("min_len is greater than max_len"));
  }
  let dicts = state.dictionaries().await?;
  let custom = custom_ids(&dicts, p.dicts.as_deref())?;
  let mut tier_used = if custom.is_some() { "custom" } else { "tier1" };
  let selective = ids(&dicts, SELECTIVE);
  let mut scope = Scope {
    dictionary_ids: custom.unwrap_or_else(|| ids(&dicts, TIER_1)),
    selective: selective.clone(),
    min_len: min_len as i32,
    max_len: max_len as i32,
  };
  let mut found = candidates(state, &target, &scope, limit).await?;
  if tier_used == "tier1" && found.candidates.len() < FEW_IN_TIER_1 {
    tier_used = "tier1+tier2";
    scope.dictionary_ids.extend(ids(&dicts, TIER_2));
    found = candidates(state, &target, &scope, limit).await?;
  }

  // The curated declensions of all candidates: for the score, and the nominatives of those chosen.
  let mut lemmas: Vec<String> = found
    .candidates
    .iter()
    .flat_map(|c| spellings(&c.slp1))
    .collect();
  lemmas.sort_unstable();
  lemmas.dedup();
  let mut shabda: HashMap<String, Vec<ShabdaRow>> = HashMap::new();
  for r in ShabdaRow::find_by_statement(stmt(SHABDA_SQL, vec![lemmas.into()]))
    .all(&state.db)
    .await?
  {
    shabda.entry(canon_key(&r.lemma_slp1)).or_default().push(r);
  }

  let curated: BTreeSet<String> = shabda.keys().cloned().collect();
  let boost_prefix = found.effective_mode == "prefix+contains";
  let needle = target.needle.clone();
  let mut ranked: Vec<Ranked> = blocking(move || {
    kosha::load();
    let mut ranked: Vec<Ranked> = found
      .candidates
      .into_iter()
      .map(|c| {
        let commonness = kosha::commonness(&c.slp1);
        let prefix = c.slp1.starts_with(&needle);
        let selective = c.dictionary_ids.iter().filter(|d| selective.contains(d));
        Ranked {
          score: score(
            c.dictionary_ids.len(),
            selective.count(),
            curated.contains(&canon_key(&c.slp1)),
            commonness,
            &c.slp1,
            prefix && boost_prefix,
          ),
          commonness,
          prefix,
          candidate: c,
        }
      })
      .collect();
    sort_ranked(&mut ranked);
    ranked.truncate(limit + SPARE);
    ranked
  })
  .await?;

  let keys: Vec<String> = ranked
    .iter()
    .flat_map(|r| r.candidate.keys.clone())
    .collect();
  let entries = entries_of(state, &dicts, keys, &scope.dictionary_ids).await?;
  for r in &mut ranked {
    let c = &r.candidate;
    let curated = shabda.contains_key(&canon_key(&c.slp1));
    let own: Vec<&EntryRow> = entries
      .iter()
      .filter(|e| c.keys.contains(&e.key_slp1))
      .collect();
    // Not all articles start with the class (MW's मृळ्: "See √"): what ends in a consonant, has no
    // gender and is in no text is no word either.
    let no_word = || {
      c.slp1.bytes().last().is_some_and(is_consonant)
        && r.commonness == 0.0
        && own.iter().all(|e| genders(&e.text).is_empty())
    };
    if !curated && (own.iter().any(|e| is_root_article(&e.dict, &e.text)) || no_word()) {
      r.score -= ROOT_PENALTY;
    }
  }
  sort_ranked(&mut ranked);
  ranked.truncate(limit);
  let with_nominative = p.with_nominative.unwrap_or(true);
  let slp1 = target.slp1.clone();
  let words = blocking(move || {
    let slug_of = |id: &i32| dicts.iter().find(|d| d.id == *id).map(|d| d.slug.as_str());
    let searched: Vec<&str> = scope.dictionary_ids.iter().filter_map(slug_of).collect();
    ranked
      .into_iter()
      .map(|r| {
        let c = r.candidate;
        let of_word: Vec<&EntryRow> = entries
          .iter()
          .filter(|e| c.keys.contains(&e.key_slp1))
          .collect();
        let rows: Vec<&ShabdaRow> = shabda
          .get(&canon_key(&c.slp1))
          .into_iter()
          .flatten()
          .collect();
        let mut nominatives = Vec::new();
        if with_nominative {
          nominatives = curated_nominatives(&target, &rows);
          if nominatives.is_empty() {
            nominatives = apte_nominatives(&target, &of_word);
          }
          if nominatives.is_empty() {
            nominatives = generated_nominatives(&target, &c.slp1, &of_word);
          }
        }
        WordCandidate {
          stem: slp1_to_deva(&c.slp1),
          nominatives,
          match_position: if r.prefix { "prefix" } else { "contains" }.to_string(),
          score: (r.score * 100.0).round() / 100.0,
          commonness: (r.commonness * 100.0).round() / 100.0,
          dict_count: c.dictionary_ids.len(),
          in_ashtadhyayi_shabda: !rows.is_empty(),
          // In the site's order of the works.
          dicts: dicts
            .iter()
            .filter(|d| c.dictionary_ids.contains(&d.id))
            .map(|d| d.slug.clone())
            .collect(),
          glosses: glosses(&of_word, &searched),
          slp1: c.slp1,
        }
      })
      .collect()
  })
  .await?;
  Ok(FindWordsResponse {
    query: p.q,
    slp1,
    effective_mode: found.effective_mode.to_string(),
    tier_used: tier_used.to_string(),
    total_candidates: found.total,
    words,
  })
}

/// Common words that show an akṣara, for those who learn the script: ranked by how many
/// dictionaries have them and how often texts use them, with nominative forms and glosses.
#[utoipa::path(
    get,
    path = "/api/words/find",
    operation_id = "words.find",
    tag = "words",
    params(FindWordsParams),
    responses(
        (status = 200, description = "Matching words, best first", body = FindWordsResponse),
        (status = 400, description = "Missing or too long query, unknown mode or dictionary", body = super::ErrorBody),
        (status = 500, description = "Database error", body = super::ErrorBody),
    )
)]
pub async fn find(
  State(state): State<AppState>,
  Query(p): Query<FindWordsParams>,
) -> Result<impl IntoResponse, ApiError> {
  let body = find_words(&state, p).await?;
  Ok((
    [(
      header::CACHE_CONTROL,
      "public, max-age=3600, s-maxage=86400",
    )],
    Json(body),
  ))
}

#[cfg(test)]
mod tests {
  use super::*;

  fn params(q: &str) -> FindWordsParams {
    FindWordsParams {
      q: q.into(),
      ..Default::default()
    }
  }

  fn target(q: &str) -> Target {
    Target::new(&params(q)).unwrap_or_else(|e| panic!("{q}: {}", e.1))
  }

  #[test]
  fn targets_have_the_right_defaults() {
    for (q, slp1, needle, mode, jnya) in [
      ("क", "ka", "ka", Mode::PreferPrefix, false),
      ("का", "kA", "kA", Mode::PreferPrefix, false),
      ("अ", "a", "a", Mode::PreferPrefix, false),
      ("ऐ", "E", "E", Mode::PreferPrefix, false),
      ("क्ष", "kza", "kza", Mode::PreferPrefix, false),
      ("ज्ञ", "jYa", "jYa", Mode::PreferPrefix, false),
      ("कॢ", "kx", "kx", Mode::PreferPrefix, false),
      ("ङ", "Na", "N", Mode::Contains, false),
      ("ङ्", "N", "N", Mode::Contains, false),
      ("Na", "Na", "N", Mode::Contains, false),
      ("ञ", "Ya", "Y", Mode::Contains, true),
      ("ण", "Ra", "R", Mode::Contains, false),
      ("णि", "Ri", "Ri", Mode::Contains, false),
      ("ळ", "La", "L", Mode::Contains, false),
      ("क्", "k", "k", Mode::Contains, false),
      ("kf", "kf", "kf", Mode::PreferPrefix, false),
    ] {
      let t = target(q);
      assert_eq!(
        (t.slp1.as_str(), t.needle.as_str(), t.mode, t.exclude_jnya),
        (slp1, needle, mode, jnya),
        "{q}"
      );
    }
    // Common single vowels reject contains mode, while rare F/x/X (ॠ/ऌ/ॡ) are allowed.
    for v in ["अ", "आ", "इ", "उ", "ऋ", "ए", "ऐ", "ओ", "औ"] {
      let err = Target::new(&FindWordsParams {
        mode: Some("contains".into()),
        ..params(v)
      })
      .unwrap_err();
      assert_eq!(err.0, axum::http::StatusCode::BAD_REQUEST, "{v}");
    }
    for v in ["ॠ", "ऌ", "ॡ"] {
      assert!(
        Target::new(&FindWordsParams {
          mode: Some("contains".into()),
          ..params(v)
        })
        .is_ok(),
        "{v}"
      );
    }
  }

  #[test]
  fn apte_skips_indeclinables_and_roots_and_fem_i_declines_to_i() {
    let entry = |dict: &str, key: &str, hw: &str, text: &str| EntryRow {
      key_slp1: key.into(),
      dict: dict.into(),
      headword: hw.into(),
      text: text.into(),
    };
    let sada = entry("apte", "sadA", "सदा", "ind. Always, ever.");
    assert!(apte_nominatives(&target("स"), &[&sada]).is_empty());
    let da = entry("apte", "dA", "दा", "I. 1 P. (यच्छति) To give.");
    assert!(apte_nominatives(&target("द"), &[&da]).is_empty());
    let katha = entry("apte", "kaTA", "कथा", "A tale, story.");
    let katha_noms = apte_nominatives(&target("क"), &[&katha]);
    assert_eq!(katha_noms.len(), 1);
    assert_eq!(katha_noms[0].form, "कथा");
    assert_eq!(katha_noms[0].linga.as_deref(), Some("stri"));

    let sundara = entry("mw", "sundara", "सुन्दर", "mf(ई)n. handsome, beautiful.");
    let noms = generated_nominatives(&target("सु"), "sundara", &[&sundara]);
    assert!(
      noms
        .iter()
        .any(|n| n.form == "सुन्दरी" && n.linga.as_deref() == Some("stri")),
      "{noms:?}"
    );
  }

  #[test]
  fn options_override_the_defaults() {
    let t = |p: FindWordsParams| Target::new(&p).ok().unwrap();
    let any_vowel = t(FindWordsParams {
      allow_conjunct: Some(true),
      ..params("क")
    });
    assert_eq!(any_vowel.needle, "k");
    let exact = t(FindWordsParams {
      allow_conjunct: Some(false),
      mode: Some("prefix".into()),
      exclude_jnya: Some(false),
      ..params("ञ")
    });
    assert_eq!(exact.needle, "Ya");
    assert_eq!(exact.mode, Mode::Prefix);
    assert!(!exact.exclude_jnya);
    // Leaving ज्ञ out of the words for ज्ञ would leave none.
    let jnya = t(FindWordsParams {
      exclude_jnya: Some(true),
      ..params("ज्ञ")
    });
    assert!(!jnya.exclude_jnya);
  }

  #[test]
  fn bad_queries_are_refused() {
    let long = "क".repeat(31);
    for q in ["", "  ", "१२", "।", long.as_str()] {
      let e = Target::new(&params(q)).unwrap_err();
      assert_eq!(e.0, axum::http::StatusCode::BAD_REQUEST, "{q}");
    }
    assert!(Target::new(&params(&"a".repeat(30))).is_ok());
    let mode = FindWordsParams {
      mode: Some("suffix".into()),
      ..params("क")
    };
    assert!(Target::new(&mode).is_err());
  }

  #[test]
  fn class_nasals_are_found_and_shown() {
    let t = target("ङ");
    assert_eq!(t.patterns(), ["N", "Mk", "MK", "Mg", "MG"]);
    assert_eq!(t.shown("aMka"), "aNka");
    assert_eq!(t.shown_form("गंगा"), "गङ्गा");
    assert_eq!(target("क").patterns(), ["ka"]);
    assert_eq!(target("क").shown("saMkalpa"), "saNkalpa");
    assert_eq!(target("क").shown_form("राजा"), "राजा");
    // A learner of the anusvāra has to see one.
    assert_eq!(target("अं").shown("aNka"), "aMka");
    assert_eq!(target("अं").shown("aMSa"), "aMSa");
    assert_eq!(target("ङ्क").patterns(), ["Nka", "Mka"]);
  }

  #[test]
  fn jnya_hides_its_nasal() {
    let t = target("ञ");
    assert!(!t.is_in("AjYA"));
    assert!(t.is_in("paYca"));
    assert!(t.is_in("ajYAnapaYca"));
    assert!(target("ज्ञ").is_in("yajYa"));
  }

  fn row(key: &str, ids: &[i32]) -> KeyRow {
    KeyRow {
      key_slp1: key.into(),
      dictionary_ids: ids.to_vec(),
      total: 1,
    }
  }

  #[test]
  fn spellings_are_one_word() {
    let rows = [
      row("aMka", &[1]),
      row("aNka", &[1, 2]),
      row("kAka", &[2]),
      row("Darmma", &[5]),
      row("Darma", &[1]),
    ];
    let words = merge_spellings(&target("क"), rows);
    let got: Vec<(&str, usize, usize)> = words
      .iter()
      .map(|c| (c.slp1.as_str(), c.keys.len(), c.dictionary_ids.len()))
      .collect();
    assert_eq!(got, [("aNka", 2, 2), ("kAka", 1, 1), ("Darma", 2, 2)]);
  }

  #[test]
  fn common_words_score_higher() {
    let common = score(6, 3, true, 0.65, "agni", false);
    assert!(common > score(6, 3, true, 0.0, "agni", false));
    assert!(common > score(2, 0, false, 0.65, "agni", false));
    assert!(length_bonus("kamala") > length_bonus("ka"));
    assert!(length_bonus("ka") > length_bonus("kamalapattrAkza"));
  }

  #[test]
  fn genders_of_articles() {
    use LingaId::*;
    for (text, want) in [
      ("m. a hook, RV.", vec![Pum]),
      (
        "mfn. (Comm. on Uṇ. i, 106) pale-red",
        vec![Pum, Stri, Napumsaka],
      ),
      ("f(ई)n. N. of a metre", vec![Stri, Napumsaka]),
      ("kam-ala, m. n. lotus", vec![Pum, Napumsaka]),
      ("n. 1. A lotus", vec![Napumsaka]),
      ("a. 1 Desirous. 2 Palered.", vec![Pum, Stri, Napumsaka]),
      ("r. 10th cl. 1. To number or count.", vec![]),
      ("कमल नपुं। पद्मम्", vec![Napumsaka]),
      ("अङ्क पुं। चिह्नम्", vec![Pum]),
      ("अजा स्त्री। अजा", vec![Stri]),
      ("goat, caprine animal — any of", vec![]),
    ] {
      assert_eq!(genders(text), want, "{text}");
    }
  }

  #[test]
  fn roots_are_told_from_words() {
    for (dict, text) in [
      ("apte", "10 U. (,) 1 To tell"),
      ("apte", "I. 5 U. To hurt, injure"),
      ("apte", "1 Ā. (,) 1 To be fit"),
      ("mw", "cl. 1. Ā. ( Pāṇ. viii, 2, 18"),
      ("mw", "1. Ved. cl. 1. P. ( Naigh."),
      ("mw", "(cf. the earlier form √) cl. 6. P."),
      ("shabda-sagara", "r. 6th cl. 1. To write."),
      ("macdonell", "KḶP, Ⅰ. Ā. kálpa, be fit"),
      ("macdonell", "1. KṚ (skṛ after upa"),
    ] {
      assert!(is_root_article(dict, text), "{text}");
    }
    for (dict, text) in [
      ("apte", "1 A lotus; K. P. 10"),
      ("apte", "1 Śiva. 2 Thrashed"),
      ("mw", "mfn. (Comm. on Uṇ. i, 106)"),
      ("mw", "N. of a man"),
      ("macdonell", "kam-ala, m. n. lotus"),
      ("shabda-sagara", "n. 1. A lotus"),
    ] {
      assert!(!is_root_article(dict, text), "{text}");
    }
  }

  fn shabda(label: &str, eka: &str, bahu: &str) -> ShabdaRow {
    ShabdaRow {
      lemma_slp1: String::new(),
      label: Some(label.into()),
      eka: eka.into(),
      dvi: String::new(),
      bahu: bahu.into(),
    }
  }

  #[test]
  fn curated_forms_prefer_the_singular() {
    let t = target("ङ");
    let forms = |rows: &[ShabdaRow]| -> Vec<(String, Option<String>, String)> {
      curated_nominatives(&t, &rows.iter().collect::<Vec<_>>())
        .into_iter()
        .map(|n| (n.form, n.linga, n.vacana))
        .collect()
    };
    let some = |s: &str| Some(s.to_string());
    // गृह has a plural-only masculine table too.
    assert_eq!(
      forms(&[
        shabda("पुमान्", "", "गृहाः"),
        shabda("नपुंसकम् · अकार्यम्", "गृहम्", "गृहाणि")
      ]),
      [("गृहम्".into(), some("napumsaka"), "eka".into())]
    );
    assert_eq!(
      forms(&[shabda("पुमान्", "", "पञ्च")]),
      [("पञ्च".into(), some("pum"), "bahu".into())]
    );
    assert_eq!(
      forms(&[shabda("त्रिषु", "अहम्", "वयम्")]),
      [("अहम्".into(), None, "eka".into())]
    );
    assert_eq!(forms(&[shabda("पुमान्", "अंकः", "")])[0].0, "अङ्कः");
  }

  #[test]
  fn nominatives_from_apte_and_the_grammar() {
    let t = target("क");
    let e = |dict: &str, key: &str, headword: &str, text: &str| EntryRow {
      key_slp1: key.into(),
      dict: dict.into(),
      headword: headword.into(),
      text: text.into(),
    };
    let rows = [
      e("apte", "kamala", "कमलः", ""),
      e("apte", "kamala", "कमलम्", ""),
      e("apte", "kamala", "कमल", "a. 1 Desirous."),
      e("mw", "kamala", "कमल", "mfn. pale-red"),
    ];
    let got = apte_nominatives(&t, &rows.iter().collect::<Vec<_>>());
    let got: Vec<(&str, Option<&str>)> = got
      .iter()
      .map(|n| (n.form.as_str(), n.linga.as_deref()))
      .collect();
    assert_eq!(got, [("कमलः", Some("pum")), ("कमलम्", Some("napumsaka"))]);
    assert!(apte_nominatives(&t, &[&e("apte", "punaH", "पुनः", "")]).is_empty());
    assert_eq!(
      apte_nominatives(&t, &[&e("apte", "ajA", "अजा", "")])[0].form,
      "अजा"
    );

    let kalpta = e("mw", "kxpta", "कॢप्त", "mfn. arranged");
    let got = generated_nominatives(&t, "kxpta", &[&kalpta]);
    let got: Vec<&str> = got.iter().map(|n| n.form.as_str()).collect();
    assert_eq!(got, ["कॢप्तः", "कॢप्ता", "कॢप्तम्"]);
    assert_eq!(decline_singular("nILa", LingaId::Napumsaka), ["नीळम्"]);
    assert_eq!(decline_singular("iLA", LingaId::Stri), ["इळा"]);
  }
}
