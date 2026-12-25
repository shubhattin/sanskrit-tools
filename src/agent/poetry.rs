//! The Poetry mode's tools over [`crate::vidyut::chandas`] and the dictionaries: scanning candidate
//! words (`vidyut_scan`), finding words by meaning and laghu–guru pattern (`find_words_by_pattern`)
//! and the checked proposal the UI shows as a card (`propose_poetry`). The model never counts
//! syllables itself: whatever it proposes is scanned here. Shapes: `docs/agent.md`.

use super::text::{html_to_text, truncate};
use super::tools::ToolCtx;
use crate::entities::enums::{DictKind, Lang};
use crate::routes::{self, Dictionary, stmt};
use crate::translit::{
  canon_key, clean_slp1, convert, deva_key, ending_variants, has_devanagari, has_iast, iast_key,
  loose_key, nfc, query_keys, slp1_to_deva, spellings,
};
use crate::vidyut::chandas::{
  self, Hiatus, MeterInfo, MeterKind, MeterMatch, ScannedLine, Scansion, boundary_info, find_meter,
  hiatus, match_meter_name, meter_faults, meter_match, normalize_pattern, pattern_diff,
  pattern_matches, pretty_pattern, shown_pattern,
};
use crate::vidyut::prakriya::{self, LingaId, StemArgs, VacanaId, VibhaktiId};
use crate::vidyut::{kosha, to_deva, to_slp1};
use regex::Regex;
use schemars::JsonSchema;
use sea_orm::FromQueryResult;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;
use vidyut_lipi::Scheme;

/// What a chat's agent is for: the dictionary (all works and grammar tools) or poetry (those and
/// the tools here). `agent_chats.kind`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AgentKind {
  #[default]
  General,
  Poetry,
}

impl AgentKind {
  pub fn id(self) -> &'static str {
    match self {
      AgentKind::General => "general",
      AgentKind::Poetry => "poetry",
    }
  }

  pub fn from_id(id: &str) -> Option<Self> {
    [AgentKind::General, AgentKind::Poetry]
      .into_iter()
      .find(|k| k.id() == id)
  }
}

/// Any script → Devanagari, keeping the lines. (Romanized: word by word, a daṇḍa ends a line.)
fn deva(text: &str) -> String {
  if has_devanagari(text) {
    return nfc(text.trim());
  }
  let line = |l: &str| {
    let words = l.split_whitespace();
    let words = words.filter_map(|w| query_keys(w).into_iter().next());
    words
      .map(|k| slp1_to_deva(&k))
      .collect::<Vec<_>>()
      .join(" ")
  };
  let lines: Vec<String> = text.trim().split(['\n', '|']).map(line).collect();
  lines.join("\n").trim().to_string()
}

fn trimmed(s: &Option<String>) -> Option<&str> {
  s.as_deref().map(str::trim).filter(|s| !s.is_empty())
}

/// The whole text's pattern, whatever its lines.
fn joined(s: &Scansion) -> String {
  s.lines.iter().map(|l| l.pattern.as_str()).collect()
}

fn syllables(s: &Scansion) -> impl Iterator<Item = &chandas::Syllable> {
  s.lines.iter().flat_map(|l| &l.syllables)
}

fn meter_json(m: Option<&MeterMatch>) -> Value {
  m.map_or(Value::Null, |m| json!(m))
}

/// The meter to show for a text: the one asked for if it is that, else the best match.
fn shown_meter<'a>(s: &'a Scansion, target: Option<&str>) -> Option<&'a MeterMatch> {
  target
    .and_then(|t| meter_match(s, t))
    .or(s.best.as_ref().filter(|m| m.fit != chandas::Fit::Prefix))
}

/// The meter a model names, or what is wrong with the name.
fn known_meter(name: &str) -> Result<&'static MeterInfo, String> {
  find_meter(name).ok_or_else(|| {
    format!(
      "no meter \"{name}\" in the catalogue: check the name, or give target_pattern (one pāda) \
       instead"
    )
  })
}

/// Where a text leaves the pattern: as a whole or, with `by_pada`, line by line, each line one or
/// more pādas of the pattern.
fn text_diff(s: &Scansion, target: &str, padanta: bool, by_pada: bool) -> Option<String> {
  let all = joined(s);
  if !by_pada || all.len() == target.len() {
    return pattern_diff(&all, target, padanta);
  }
  let wrong: Vec<String> = s
    .lines
    .iter()
    .enumerate()
    .filter_map(|(i, l)| {
      let padas: Vec<&str> = if l.pattern.len().is_multiple_of(target.len()) {
        (0..l.pattern.len())
          .step_by(target.len())
          .map(|at| &l.pattern[at..at + target.len()])
          .collect()
      } else {
        vec![&l.pattern]
      };
      let d = padas
        .into_iter()
        .find_map(|p| pattern_diff(p, target, padanta))?;
      Some(format!("line {}: {d}", i + 1))
    })
    .collect();
  (!wrong.is_empty()).then(|| wrong.join("; "))
}

// --- vidyut_scan ---------------------------------------------------------------------------------

pub const SCAN_DESC: &str = "Scan up to 40 Sanskrit words, phrases or verses at once: syllables, \
   laghu/guru pattern, gaṇas and mātrās of each, whether it fits target_pattern (`_ _ . _ _ .`, \
   GGLGGL, gaṇas like त त; `?` = either) or target_meter, and what its first and last sound do to \
   its neighbours. With left_context / right_context (the words of the same pāda around the slot) \
   it also scans every candidate in place and says when a conjunct or vowel sandhi would change the \
   line. Always check patterns with this, never by counting: test many ideas in one call.";

const MAX_SCAN_ITEMS: usize = 40;

#[derive(Deserialize, JsonSchema)]
pub struct ScanInput {
  /// 1–40 words, phrases or verses (any script; one pāda or half-verse per line).
  pub items: Vec<String>,
  /// Laghu–guru pattern each item should have: "_ _ . _ _ .", "GGLGGL", "— — ⏑", gaṇas "त त";
  /// "." is laghu, "?" is either.
  pub target_pattern: Option<String>,
  /// Accept any weight in the last syllable (the item ends a pāda). Default false.
  pub allow_padanta: Option<bool>,
  /// The words of the pāda right before the slot, e.g. "गोविन्द".
  pub left_context: Option<String>,
  /// The words of the pāda right after the slot, e.g. "नमो नमस्ते".
  pub right_context: Option<String>,
  /// Meter name (any script): checked against the item, or the whole line when context is given.
  pub target_meter: Option<String>,
}

pub async fn scan(_: ToolCtx, input: ScanInput) -> Result<Value, String> {
  scan_items(&input)
}

fn scan_items(input: &ScanInput) -> Result<Value, String> {
  if input.items.is_empty() || input.items.len() > MAX_SCAN_ITEMS {
    return Err(format!("give 1 to {MAX_SCAN_ITEMS} items"));
  }
  let target = trimmed(&input.target_pattern)
    .map(normalize_pattern)
    .transpose()?;
  let meter = trimmed(&input.target_meter);
  if let Some(m) = meter {
    known_meter(m)?;
  }
  let left = trimmed(&input.left_context).map(deva);
  let right = trimmed(&input.right_context).map(deva);
  let job = ScanJob {
    target: target.as_deref(),
    padanta: input.allow_padanta.unwrap_or(false),
    meter,
    left: Context::read(left.unwrap_or_default(), "left_context")?,
    right: Context::read(right.unwrap_or_default(), "right_context")?,
  };
  let items: Vec<Value> = input.items.iter().map(|t| job.item(&deva(t))).collect();
  Ok(json!({
    "target_pattern": target.as_deref().map(shown_pattern),
    "target_meter": meter,
    "items": items,
  }))
}

/// Text around the slot, with its own scansion (`None`: no text).
struct Context {
  text: String,
  scan: Option<Scansion>,
}

impl Context {
  fn read(text: String, what: &str) -> Result<Self, String> {
    let scan = match text.is_empty() {
      true => None,
      false => Some(chandas::identify(&text).map_err(|e| format!("{what}: {}", e.0))?),
    };
    Ok(Context { text, scan })
  }

  fn pattern(&self) -> String {
    self.scan.as_ref().map(joined).unwrap_or_default()
  }
}

struct ScanJob<'a> {
  target: Option<&'a str>,
  padanta: bool,
  meter: Option<&'a str>,
  left: Context,
  right: Context,
}

impl ScanJob<'_> {
  fn item(&self, text: &str) -> Value {
    let boundary = boundary_info(text);
    let scan = match chandas::identify(text) {
      Ok(s) => s,
      Err(e) => {
        return json!({
          "text": text, "syllables": [], "pattern": "", "pretty": "", "ganas": "", "matras": 0,
          "matches_pattern": null, "mismatch": null, "boundary": boundary, "error": e.0,
        });
      }
    };
    let pattern = joined(&scan);
    let many = scan.lines.len() > 1;
    let mismatch = self
      .target
      .and_then(|t| text_diff(&scan, t, self.padanta, many));
    let ganas: Vec<String> = scan.lines.iter().map(|l| l.ganas.join(" ")).collect();
    let mut out = json!({
      "text": text,
      "syllables": syllables(&scan).collect::<Vec<_>>(),
      "pattern": pattern,
      "pretty": pretty_pattern(&pattern),
      "ganas": ganas.join(" | "),
      "matras": scan.lines.iter().map(|l| l.matras).sum::<i32>(),
      "matches_pattern": self.target.map(|_| mismatch.is_none()),
      "mismatch": mismatch,
      "boundary": boundary,
    });
    // With context, the meter asked for is that of the whole line.
    let in_context =
      (self.left.scan.is_some() || self.right.scan.is_some()).then(|| self.in_context(text, &scan));
    if many || self.meter.is_some() {
      let (found, fits) = match &in_context {
        Some(c) => (c.meter.clone(), c.fits),
        None => {
          let fits = self.meter.map(|m| match_meter_name(&scan, m));
          (meter_json(shown_meter(&scan, self.meter)), fits)
        }
      };
      out["meter"] = found;
      out["matches_meter"] = json!(fits);
      out["lines"] = scan.lines.iter().map(line_summary).collect();
    }
    if let Some(c) = in_context {
      out["in_context"] = c.json;
    }
    out
  }

  /// The candidate in its place: what it does to the syllables around it, and they to it.
  fn in_context(&self, text: &str, own: &Scansion) -> InContext {
    let mut notes: Vec<String> = Vec::new();
    let mut fuses = false;
    let mut preserved = true;
    for (first, second, place) in [
      (self.left.text.as_str(), text, "preceding"),
      (text, self.right.text.as_str(), "following"),
    ] {
      let Some(h) = same_line_hiatus(first, second) else {
        continue;
      };
      let vowel = match place {
        "preceding" => "Initial vowel",
        _ => "Vowel after it",
      };
      let with = match place {
        "preceding" => "the preceding word",
        _ => "the candidate's end",
      };
      let effect = match h {
        Hiatus::Fuses => "altering the syllable count",
        Hiatus::MayFuse => "altering the syllable count (unless the ending is pragṛhya)",
        Hiatus::Lightens => "which leaves the syllable before it laghu",
      };
      notes.push(format!("{vowel} triggers sandhi with {with}, {effect}"));
      fuses |= h != Hiatus::Lightens;
      // An ending of the candidate that gets lighter leaves the context as it was.
      preserved &= place == "following" && h == Hiatus::Lightens;
    }

    let full_text = [self.left.text.as_str(), text, self.right.text.as_str()]
      .into_iter()
      .filter(|t| !t.is_empty())
      .collect::<Vec<_>>()
      .join(" ");
    let full = match chandas::identify(&join_anusvara(&full_text)) {
      Ok(s) => s,
      Err(e) => {
        return InContext {
          json: json!({ "full_text": full_text, "pattern": "", "context_preserved": false,
                        "meter": null, "note": e.0 }),
          meter: Value::Null,
          fits: self.meter.map(|_| false),
        };
      }
    };
    let pattern = joined(&full);
    let (left, own_pattern, right) = (self.left.pattern(), joined(own), self.right.pattern());
    if pattern.len() != left.len() + own_pattern.len() + right.len() {
      preserved = false;
      notes.push(format!(
        "The line has {} syllables, not {} + {} + {}",
        pattern.len(),
        left.len(),
        own_pattern.len(),
        right.len()
      ));
    } else {
      let (l, rest) = pattern.split_at(left.len());
      let (mid, r) = rest.split_at(own_pattern.len());
      if let Some(i) = (0..l.len()).find(|&i| l[i..=i] != left[i..=i]) {
        preserved = false;
        let syllable = syllables(&full).nth(i).map(|s| s.text.as_str());
        let why = if boundary_info(text).starts_with_vowel {
          "Initial vowel takes up the final consonant and"
        } else {
          "Leading conjunct"
        };
        notes.push(format!(
          "{why} turns preceding syllable '{}' from {} to {}",
          syllable.unwrap_or_default(),
          &left[i..=i],
          &l[i..=i]
        ));
      }
      // (The last syllable of the line does not count.)
      if !pattern_matches(r, &right, true) {
        preserved = false;
        notes.push(format!(
          "The words after it scan {}, not {}",
          pretty_pattern(r),
          pretty_pattern(&right)
        ));
      }
      if mid != own_pattern {
        notes.push(format!(
          "In this place the candidate itself scans {}, not {}",
          pretty_pattern(mid),
          pretty_pattern(&own_pattern)
        ));
      }
    }
    // Vowels left unjoined would pass for a meter that the line does not have.
    let meter = shown_meter(&full, self.meter).filter(|_| !fuses);
    InContext {
      json: json!({
        "full_text": full_text,
        "pattern": pattern,
        "context_preserved": preserved,
        "meter": meter.map(|m| &m.name),
        "note": (!notes.is_empty()).then(|| notes.join(". ")),
      }),
      meter: meter_json(meter),
      fits: self.meter.map(|m| !fuses && match_meter_name(&full, m)),
    }
  }
}

struct InContext {
  json: Value,
  meter: Value,
  fits: Option<bool>,
}

fn line_summary(l: &ScannedLine) -> Value {
  let syl: Vec<&str> = l.syllables.iter().map(|s| s.text.as_str()).collect();
  json!({ "syllables": syl.join(" "), "pattern": l.pattern, "ganas": l.ganas.join(" "),
          "matras": l.matras })
}

/// [`hiatus`] between two texts of one line: none across a daṇḍa or line break.
fn same_line_hiatus(first: &str, second: &str) -> Option<Hiatus> {
  let ended = first.trim_end_matches(' ').ends_with(['।', '॥', '|', '\n']);
  let word = |w: Option<&str>| w.unwrap_or_default().to_string();
  let (a, b) = (
    word(first.split_whitespace().next_back()),
    word(second.split_whitespace().next()),
  );
  if ended { None } else { hiatus(&a, &b) }
}

/// A final anusvāra before a vowel is म् (8.3.23): written so, the vowel takes it up as it should.
fn join_anusvara(text: &str) -> String {
  static RE: LazyLock<Regex> = LazyLock::new(|| Regex::new("ं( +[अ-औॠॡ])").expect("valid regex"));
  RE.replace_all(text, "म्$1").into_owned()
}

// --- find_words_by_pattern -----------------------------------------------------------------------

pub const FIND_WORDS_DESC: &str = "Find Sanskrit words by meaning and laghu–guru pattern. `query` \
   is an English meaning (ocean, lotus, vishnu) or a Sanskrit word in its stem form (समुद्र, \
   विष्णु): its synonyms come from the thesauri (Amarakośa, Abhidhānacintāmaṇi, \
   Abhidhānaratnamālā, Ākhyātacandrikā, WordNet), the English→Sanskrit works, and the headwords \
   whose MW / Apte / Macdonell / Śabdasāgara article gives the meaning (or \"N. of X\"). Each is \
   scanned; `matches` fit `pattern`, `near_matches` fit but for the last syllable (a case ending or \
   the end of a pāda can mend that). Give linga + vibhakti / vacana to decline the words first \
   (genders are not checked). Without `pattern`: words with their patterns, as building blocks for \
   compounds, which the dictionaries do not list. Read each gloss: a query can have several \
   meanings.";

/// Most words scanned for one query.
const MAX_CANDIDATES: usize = 800;
const MAX_NEAR: usize = 15;
const GLOSS_CHARS: usize = 140;

#[derive(Deserialize, JsonSchema)]
pub struct FindWordsInput {
  /// An English meaning ("ocean") or a Sanskrit word as a stem ("समुद्र", any script).
  pub query: String,
  /// What the query is: "auto" (default), "sa" (Sanskrit) or "en" (English).
  pub mode: Option<String>,
  /// Wanted pattern: "_ _ .", "GGL", "त"; "." is laghu, "?" either. Omit to get words of any.
  pub pattern: Option<String>,
  /// Accept any weight in the last syllable (the word ends a pāda). Default false.
  pub allow_padanta: Option<bool>,
  /// Gender to decline in; needed with vibhakti / vacana.
  pub linga: Option<LingaId>,
  /// Default prathama when only vacana is given.
  pub vibhakti: Option<VibhaktiId>,
  /// Default eka when only vibhakti is given.
  pub vacana: Option<VacanaId>,
  /// Most matches (default 30, max 60).
  pub limit: Option<u32>,
}

/// A word a dictionary gives for the meaning.
#[derive(Clone, Debug)]
struct Found {
  /// Devanagari, as the work has it.
  word: String,
  /// The work lists nominatives (सागरः), not stems.
  nominative: bool,
  verb: bool,
  /// 0: a synonym in a thesaurus, 1: by its English meaning, 2: related, or not mainly this.
  tier: u8,
  source: String,
  entry_id: i32,
  gloss: String,
}

/// The works words are looked for in.
struct Works(Vec<Dictionary>);

const THESAURI: &[&str] = &[
  "amarakosha",
  "abhidhanachintamani",
  "abhidhanaratnamala",
  "akhyatachandrika",
  IWN,
];
const IWN: &str = "indowordnet";
const ENGLISH_SANSKRIT: &[&str] = &["apte-en", "mw-en", "borooah-en"];
const LEXICA: &[&str] = &["mw", "apte", "macdonell", "shabda-sagara"];

impl Works {
  fn ids(&self, slugs: &[&str]) -> Vec<i32> {
    slugs
      .iter()
      .filter_map(|s| self.0.iter().find(|d| d.slug == *s))
      .map(|d| d.id)
      .collect()
  }

  fn get(&self, id: i32) -> (&str, &str) {
    self
      .0
      .iter()
      .find(|d| d.id == id)
      .map_or(("", ""), |d| (&d.slug, &d.short_name))
  }
}

#[derive(FromQueryResult, Clone)]
struct WordRow {
  id: i32,
  dictionary_id: i32,
  headword: String,
  senses: Vec<String>,
  data: Option<Value>,
  gloss_en: Option<String>,
  /// The entry is for this word (English lookup), not one that has it in a phrase.
  exact: bool,
}

/// Thesaurus entries that have one of the keys (`KEY`: by which column).
const THESAURUS_SQL: &str = "select distinct on (e.dictionary_id, e.seq)
     e.id, e.dictionary_id, e.headword, e.senses, e.data, e.gloss_en, true as exact
   from entry_keys k join entries e on e.id = k.entry_id
   where k.KEY = any($1) and k.dictionary_id = any($2)
   order by e.dictionary_id, e.seq limit 80";

/// English→Sanskrit entries and WordNet synsets ($3) for an English word: those that are for it
/// before those that have it in a phrase.
const REVERSE_SQL: &str = "with q as (select websearch_to_tsquery('english', $1) as q),
   hits as (
     select e.id, e.dictionary_id, e.headword, e.senses, e.data, e.gloss_en, e.seq, t.term
     from entries e cross join q cross join lateral (
       select lower(case when e.dictionary_id = $3 then split_part(e.gloss_en, ' — ', 1)
                         else e.headword end) as term) t
     where e.gloss_en is not null and e.search_en @@ q.q and e.dictionary_id = any($2)
       and to_tsvector('english', t.term) @@ q.q),
   top as (
     select *, lower($1) = any(string_to_array(term, ', ')) as exact,
            row_number() over (partition by dictionary_id order by
              lower($1) = split_part(term, ', ', 1) desc,
              lower($1) = any(string_to_array(term, ', ')) desc, seq) as rn
     from hits)
   select id, dictionary_id, headword, senses, data, gloss_en, exact
   from top where rn <= 40 order by dictionary_id, rn";

/// Headwords of the Sanskrit–English lexica by meaning, ranked as `/api/search` does; the works in
/// turn, so that a cut leaves the best of each.
const LEXICA_SQL: &str = "with q as (select websearch_to_tsquery('english', $1) as q),
   top as (
     select e.id, e.dictionary_id, e.headword, e.gloss_en,
            row_number() over (partition by e.dictionary_id order by
              ts_rank_cd(e.search_en, q.q, 1)
              * (case when to_tsvector('english', left(e.gloss_en, 40)) @@ q.q then 5 else 1 end)
              desc, length(e.gloss_en), e.seq) as rn
     from entries e, q
     where e.gloss_en is not null and e.search_en @@ q.q and e.dictionary_id = any($2))
   select id, dictionary_id, headword, '{}'::text[] as senses, null::jsonb as data, gloss_en,
          true as exact
   from top where rn <= 240 order by rn, dictionary_id";

async fn rows(
  ctx: &ToolCtx,
  sql: &str,
  values: Vec<sea_orm::Value>,
) -> Result<Vec<WordRow>, String> {
  WordRow::find_by_statement(stmt(sql, values))
    .all(&ctx.state.db)
    .await
    .map_err(|e| {
      eprintln!("find_words_by_pattern: {e}");
      "database error".to_string()
    })
}

/// Thesaurus entries that list a word, by its keys in all spellings (else by sound).
async fn thesaurus(ctx: &ToolCtx, works: &Works, keys: &[String]) -> Result<Vec<WordRow>, String> {
  let ids = works.ids(THESAURI);
  let find = async |column: &str, wanted: Vec<String>| {
    let sql = THESAURUS_SQL.replace("KEY", column);
    let mut found = rows(ctx, &sql, vec![wanted.into(), ids.clone().into()]).await?;
    // The word's own synsets before those that only list it.
    let own: Vec<String> = keys.iter().map(|k| bare(k)).collect();
    found.sort_by_key(|r| !own.contains(&bare_key(&r.headword)));
    Ok::<_, String>(found)
  };
  let words = keys.iter().flat_map(|k| spellings(k));
  let endings = keys.iter().flat_map(|k| ending_variants(k));
  let words: Vec<String> = words.chain(endings.flat_map(|k| spellings(&k))).collect();
  if words.is_empty() {
    return Ok(vec![]);
  }
  let found = find("key_slp1", words).await?;
  if !found.is_empty() {
    return Ok(found);
  }
  let loose = keys.iter().map(|k| loose_key(k));
  let loose: Vec<String> = loose.filter(|k| k.len() >= 3).collect();
  if loose.is_empty() {
    return Ok(vec![]);
  }
  find("key_loose", loose).await
}

async fn reverse(ctx: &ToolCtx, works: &Works, english: &str) -> Result<Vec<WordRow>, String> {
  let ids = works.ids(&[ENGLISH_SANSKRIT, &[IWN]].concat());
  let iwn = works.ids(&[IWN]).first().copied();
  let found = rows(
    ctx,
    REVERSE_SQL,
    vec![english.into(), ids.into(), iwn.into()],
  )
  .await?;
  // A work with entries for the word itself: the others only have it in a phrase.
  let exact: HashSet<i32> = found
    .iter()
    .filter(|r| r.exact)
    .map(|r| r.dictionary_id)
    .collect();
  Ok(
    found
      .into_iter()
      .filter(|r| r.exact || !exact.contains(&r.dictionary_id))
      .collect(),
  )
}

async fn lexica(ctx: &ToolCtx, works: &Works, terms: &[String]) -> Result<Vec<WordRow>, String> {
  if terms.is_empty() {
    return Ok(vec![]);
  }
  let q = terms.join(" or ");
  rows(ctx, LEXICA_SQL, vec![q.into(), works.ids(LEXICA).into()]).await
}

/// `vizRu` → what a gloss calls its other names by: `"N. of Viṣṇu"`. (Postgres lowercases only ASCII
/// here, and Śabdasāgara writes VIṢṆU: names are looked for in every case.)
fn name_terms(slp1: &str) -> Vec<String> {
  let name = convert(slp1, Scheme::Slp1, Scheme::Iast);
  let mut chars = name.chars();
  let Some(first) = chars.next() else {
    return vec![];
  };
  let mut names: Vec<String> = Vec::new();
  for n in [
    name.clone(),
    format!("{}{}", first.to_uppercase(), chars.as_str()),
    name.to_uppercase(),
  ] {
    let n = n.to_ascii_lowercase();
    if !names.contains(&n) {
      names.push(n);
    }
  }
  names
    .iter()
    .flat_map(|n| ["N. of", "name of", "epithet of"].map(|of| format!("\"{of} {n}\"")))
    .collect()
}

pub async fn find_words_by_pattern(ctx: ToolCtx, input: FindWordsInput) -> Result<Value, String> {
  let query = input.query.trim().replace('"', "");
  if query.is_empty() || query.chars().count() > 100 {
    return Err("give a word or a short meaning as query".into());
  }
  let target = trimmed(&input.pattern).map(normalize_pattern).transpose()?;
  let cell = match (input.linga, input.vibhakti, input.vacana) {
    (_, None, None) => None,
    (Some(l), v, n) => Some((
      l,
      v.unwrap_or(VibhaktiId::Prathama),
      n.unwrap_or(VacanaId::Eka),
    )),
    (None, ..) => return Err("give linga with vibhakti / vacana".into()),
  };
  let works = Works(
    routes::all_dictionaries(&ctx.state)
      .await
      .map_err(|e| e.to_string())?,
  );
  let sanskrit = has_devanagari(&query) || has_iast(&query);
  let mode = trimmed(&input.mode).unwrap_or("auto").to_lowercase();
  let (mode, found) = match mode.as_str() {
    "sa" => ("sa", by_sanskrit(&ctx, &works, &query).await?),
    "en" => ("en", by_english(&ctx, &works, &query, None).await?),
    "auto" if sanskrit => ("sa", by_sanskrit(&ctx, &works, &query).await?),
    "auto" => by_either(&ctx, &works, &query).await?,
    m => return Err(format!("mode \"{m}\": use auto, sa or en")),
  };
  let wanted = Wanted {
    target,
    padanta: input.allow_padanta.unwrap_or(false),
    cell,
    limit: input.limit.unwrap_or(30).clamp(1, 60) as usize,
  };
  tokio::task::spawn_blocking(move || {
    let picked = wanted.pick(found);
    json!({
      "query": query,
      "mode": mode,
      "target_pattern": wanted.target.as_deref().map(shown_pattern),
      "inflected": wanted.cell.is_some(),
      "total_scanned": picked.scanned,
      "matches": picked.matches,
      "near_matches": picked.near,
    })
  })
  .await
  .map_err(|e| e.to_string())
}

/// Words for a query in plain letters. It is romanized Sanskrit ("hari", "vishnu") when a thesaurus
/// has the word, unless it is an English one that means something else ("go" is not गो).
async fn by_either(
  ctx: &ToolCtx,
  works: &Works,
  query: &str,
) -> Result<(&'static str, Vec<Found>), String> {
  let keys = query_keys(query);
  let (entries, reversed) =
    tokio::try_join!(thesaurus(ctx, works, &keys), reverse(ctx, works, query))?;
  let sounds = sounds(&keys);
  let exact: Vec<&WordRow> = reversed.iter().filter(|r| r.exact).collect();
  let same = exact.is_empty()
    || exact
      .iter()
      .flat_map(|r| translations(works, r))
      .any(|f| sounds.contains(&loose_key(&bare_key(&f.word))));
  if entries.is_empty() || !same {
    return Ok(("en", by_english(ctx, works, query, Some(reversed)).await?));
  }
  let english = (!exact.is_empty()).then_some((query, reversed.as_slice()));
  let found = by_synonyms(ctx, works, &keys, entries, english).await?;
  Ok(("sa", found))
}

async fn by_sanskrit(ctx: &ToolCtx, works: &Works, query: &str) -> Result<Vec<Found>, String> {
  let keys = query_keys(query);
  let entries = thesaurus(ctx, works, &keys).await?;
  by_synonyms(ctx, works, &keys, entries, None).await
}

/// What a word sounds like, in any of its readings.
fn sounds(keys: &[String]) -> HashSet<String> {
  keys.iter().map(|k| loose_key(&bare(k))).collect()
}

/// The synset that has the word in its own sense (शिव under शिवः, not शुभम् or Mercury), or its only
/// one in the first thesaurus that has it. Empty when it has several (हरि).
fn own_synset(found: &[Found], sounds: &HashSet<String>) -> HashSet<String> {
  let mut sets: Vec<&Found> = Vec::new();
  let same = |a: &Found, b: &Found| a.entry_id == b.entry_id && a.gloss == b.gloss;
  for f in found.iter().filter(|f| f.tier == 0) {
    if !sets.iter().any(|s| same(s, f)) {
      sets.push(f);
    }
  }
  let named = |s: &&&Found| {
    let of = s.gloss.trim_start_matches("= ").split(',').next();
    sounds.contains(&loose_key(&bare_key(of.unwrap_or_default())))
  };
  let only = sets.first().filter(|first| {
    let mut more = sets.iter().skip(1);
    !more.any(|s| s.source == first.source)
  });
  let Some(own) = sets.iter().find(named).or(only) else {
    return HashSet::new();
  };
  let words = found.iter().filter(|f| same(f, own));
  words.map(|f| bare_key(&f.word)).collect()
}

/// Words for a Sanskrit word with its thesaurus entries: the synsets it is in, then what the lexica
/// gloss as its names or with the English of its WordNet synset. `english`: the query is that too,
/// with its entries.
async fn by_synonyms(
  ctx: &ToolCtx,
  works: &Works,
  keys: &[String],
  entries: Vec<WordRow>,
  english: Option<(&str, &[WordRow])>,
) -> Result<Vec<Found>, String> {
  let (synsets, listed): (Vec<&WordRow>, Vec<&WordRow>) = entries
    .iter()
    .partition(|r| works.get(r.dictionary_id).0 == IWN);
  let mut found: Vec<Found> = listed.iter().flat_map(|r| synonyms(works, r)).collect();
  let sounds = sounds(keys);
  // The WordNet synsets that share most with the word's own one have its meaning: the one with the
  // most of its words, and the one that has the least besides ({सागर, समुद्र, अर्णव}, "ocean").
  let own = own_synset(&found, &sounds);
  let mut shared: Vec<(usize, usize, &WordRow)> = Vec::new();
  for r in &synsets {
    let words = word_keys(&synonyms(works, r));
    let n = words.intersection(&own).count();
    if own.is_empty() && synsets.len() == 1 || n > 0 && n >= own.len().min(3) {
      shared.push((n, n * 1000 / words.len(), r));
    }
  }
  shared.sort_by_key(|(n, _, _)| std::cmp::Reverse(*n));
  let closest = shared.iter().map(|(_, share, _)| *share).max();
  let most = shared.first().map(|(n, _, _)| *n);
  let meant: Vec<&WordRow> = shared
    .iter()
    .filter(|(n, share, _)| Some(*n) == most || Some(*share) == closest)
    .map(|(_, _, r)| *r)
    .take(2)
    .collect();
  for r in &synsets {
    // Without a synset of its own, all are as likely.
    let same = own.is_empty() || meant.iter().any(|m| m.id == r.id);
    found.extend(synonyms(works, r).into_iter().map(|f| Found {
      tier: if same { 0 } else { 2 },
      ..f
    }));
  }
  let mut meanings: Vec<String> = Vec::new();
  let en = meant
    .iter()
    .filter_map(|r| r.data.as_ref()?["en"][0].as_str());
  for m in english.map(|(q, _)| q).into_iter().chain(en) {
    if !meanings.iter().any(|x| x.eq_ignore_ascii_case(m)) {
      meanings.push(m.to_string());
    }
  }

  // As the thesauri spell it: "vishnu" → विष्णु.
  let mut names: Vec<String> = Vec::new();
  for k in entries.iter().map(|r| bare_key(&r.headword)) {
    if sounds.contains(&loose_key(&k)) && !names.contains(&k) {
      names.push(k);
    }
  }
  if names.is_empty() {
    names.extend(keys.first().map(|k| bare(k)));
  }
  names.sort_by_key(|n| !keys.contains(n));
  names.truncate(3);
  let mut terms: Vec<String> = Vec::new();
  for t in names.iter().flat_map(|n| name_terms(n)) {
    if !terms.contains(&t) {
      terms.push(t);
    }
  }
  terms.extend(meanings.iter().map(|m| format!("\"{m}\"")));
  let (reversed, glossed) = tokio::try_join!(
    async {
      if let Some((_, rows)) = english {
        return Ok(rows.to_vec());
      }
      let mut out = Vec::new();
      for m in &meanings {
        out.extend(reverse(ctx, works, m).await?);
      }
      Ok(out)
    },
    lexica(ctx, works, &terms),
  )?;
  // (WordNet's own rows are there already, the wrong ones ranked last.)
  let reversed = reversed
    .iter()
    .filter(|r| works.get(r.dictionary_id).0 != IWN);
  found.extend(reversed.flat_map(|r| translations(works, r)));
  let names = names.iter().map(|n| convert(n, Scheme::Slp1, Scheme::Iast));
  let terms: Vec<String> = names.chain(meanings).collect();
  found.extend(glossed.iter().map(|r| headword(works, r, &terms)));
  Ok(found)
}

/// Words for an English meaning: the English→Sanskrit works, WordNet and the lexica's glosses, then
/// the thesaurus synsets that these share.
async fn by_english(
  ctx: &ToolCtx,
  works: &Works,
  query: &str,
  reversed: Option<Vec<WordRow>>,
) -> Result<Vec<Found>, String> {
  let terms = [query.to_string()];
  let (reversed, glossed) = tokio::try_join!(
    async {
      match reversed {
        Some(rows) => Ok(rows),
        None => reverse(ctx, works, query).await,
      }
    },
    lexica(ctx, works, &terms)
  )?;
  let mut found: Vec<Found> = reversed
    .iter()
    .flat_map(|r| translations(works, r))
    .collect();
  let pivots: Vec<String> = reversed
    .iter()
    .filter(|r| r.exact && works.get(r.dictionary_id).0 == IWN)
    .flat_map(|r| synonyms(works, r).into_iter().take(2))
    .take(4)
    .map(|f| canon_key(&deva_key(&f.word)))
    .collect();
  let known = word_keys(&found);
  for r in thesaurus(ctx, works, &pivots).await? {
    let words: Vec<Found> = synonyms(works, &r);
    let own: Vec<Found> = words.into_iter().filter(|f| f.tier == 0).collect();
    if works.get(r.dictionary_id).0 != IWN && overlap(&own, &known) >= 3 {
      found.extend(own);
    }
  }
  found.extend(glossed.iter().map(|r| headword(works, r, &terms)));
  Ok(found)
}

/// The words' [`bare_key`]s.
fn word_keys(found: &[Found]) -> HashSet<String> {
  found.iter().map(|f| bare_key(&f.word)).collect()
}

/// A word's canonical key without the ending works differ in (सागरः, सागर).
fn bare_key(word: &str) -> String {
  bare(&deva_key(word))
}

fn bare(slp1: &str) -> String {
  let k = canon_key(slp1);
  k.strip_suffix(['H', 'm']).unwrap_or(&k).to_string()
}

fn overlap(words: &[Found], known: &HashSet<String>) -> usize {
  let words = word_keys(words);
  words.intersection(known).count()
}

fn strings(v: &Value) -> Vec<String> {
  serde_json::from_value(v.clone()).unwrap_or_default()
}

/// The words a sense links to.
fn linked(html: &str) -> Vec<String> {
  static LINK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"<a data-q="([^"]*)">"#).expect("valid regex"));
  LINK
    .captures_iter(html)
    .map(|c| html_to_text(&c[1]))
    .collect()
}

/// The words of a thesaurus entry.
fn synonyms(works: &Works, r: &WordRow) -> Vec<Found> {
  let (slug, source) = works.get(r.dictionary_id);
  let base = Found {
    word: String::new(),
    nominative: slug == IWN,
    verb: slug == "akhyatachandrika",
    tier: 0,
    source: source.to_string(),
    entry_id: r.id,
    gloss: String::new(),
  };
  let list = |words: Vec<String>, tier: u8, gloss: &str| {
    let base = base.clone();
    let gloss = truncate(gloss.to_string(), GLOSS_CHARS).0;
    words.into_iter().map(move |word| Found {
      word,
      tier,
      gloss: gloss.clone(),
      ..base.clone()
    })
  };
  let data = r.data.clone().unwrap_or_default();
  let mut out = Vec::new();
  match slug {
    IWN => {
      let gloss = r.gloss_en.as_deref().unwrap_or_default();
      out.extend(list(strings(&data["sa"]), 0, gloss));
    }
    "amarakosha" => {
      let sets = data["synonyms"].as_array().cloned().unwrap_or_default();
      for (i, set) in sets.iter().enumerate() {
        // `हरि पुं।<br>सिंहः<br>…`: the second line is what the synset means.
        let lines: Vec<&str> = r
          .senses
          .get(i)
          .map(|s| s.split("<br>").collect())
          .unwrap_or_default();
        let meaning = lines.get(1).map(|l| html_to_text(l)).unwrap_or_default();
        out.extend(list(strings(set), 0, &format!("= {meaning}")));
        for line in &lines {
          let Some((label, _)) = line.strip_prefix("<b>").and_then(|l| l.split_once("</b>")) else {
            continue;
          };
          // The synonyms again, and the category of the thing meant (द्रव्यम् …).
          if matches!(label, "समानार्थकाः" | "पदार्थ-विभागः")
          {
            continue;
          }
          let label = label.trim_end_matches(|c: char| c.is_ascii_digit());
          let gloss = format!("related to {meaning} {label}");
          let words = linked(line).into_iter().filter(|w| !w.contains(' '));
          out.extend(list(words.collect(), 2, gloss.trim_end()).map(|f| Found {
            nominative: true,
            ..f
          }));
        }
      }
    }
    // Words that only share a verse; the fifth kāṇḍa has the words of many meanings.
    "abhidhanaratnamala" => {
      let verses = strings(&data["verses"]);
      if !verses.is_empty() && verses.iter().all(|v| v.starts_with("5.")) {
        return out;
      }
      let words = r.senses.iter().flat_map(|s| linked(s)).collect();
      let gloss = format!("listed with {} ({})", r.headword, verses.join(", "));
      out.extend(list(words, 2, &gloss));
    }
    _ => {
      for set in data["synonyms"].as_array().into_iter().flatten() {
        let set = strings(set);
        // आख्यातचन्द्रिका is by meaning: the headword.
        let gloss = if base.verb {
          format!("= {}", r.headword)
        } else {
          format!(
            "= {}",
            set.iter().take(3).cloned().collect::<Vec<_>>().join(", ")
          )
        };
        out.extend(list(set, 0, &gloss));
      }
    }
  }
  out
}

/// The Sanskrit words of an English→Sanskrit entry or WordNet synset.
fn translations(works: &Works, r: &WordRow) -> Vec<Found> {
  static SA: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?s)<span class="sa">(.*?)</span>"#).expect("valid regex"));
  let (slug, source) = works.get(r.dictionary_id);
  if slug == IWN {
    let tier = u8::from(!r.exact);
    return synonyms(works, r)
      .into_iter()
      .map(|f| Found { tier, ..f })
      .collect();
  }
  let gloss = format!("“{}” in {source}", r.headword);
  let mut out: Vec<Found> = Vec::new();
  for sense in &r.senses {
    // From the first example on (‘go to sea’, <i>the eastern ocean:</i>) the words are of phrases.
    let examples = ["‘", ":</i>"].iter().filter_map(|e| sense.find(e)).min();
    for c in SA.captures_iter(sense) {
      let example = examples.is_some_and(|at| c.get_match().start() > at);
      out.extend(
        sa_words(&html_to_text(&c[1]))
          .into_iter()
          .map(|word| Found {
            word,
            nominative: true,
            verb: false,
            tier: if example { 2 } else { 1 },
            source: source.to_string(),
            entry_id: r.id,
            gloss: gloss.clone(),
          }),
      );
    }
  }
  out.truncate(100);
  out
}

/// `सामुद्रः -द्री -द्रं, सरित्प-तिः, नाविकः-सांयात्रिकः (…)` → whole words: endings and prefixes given
/// alone (`-द्री`, `वि-`) are left out, words broken by the print are joined.
fn sa_words(text: &str) -> Vec<String> {
  static NOTE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\([^)]*\)?|\[[^\]]*\]?").expect("valid regex"));
  let text = NOTE.replace_all(text, " ");
  let mut out = Vec::new();
  for w in text.split(|c: char| c.is_whitespace() || ",;.।".contains(c)) {
    if w.starts_with('-') || w.ends_with('-') || !has_devanagari(w) {
      continue;
    }
    let mut word = String::new();
    for part in w.split('-') {
      if word.ends_with(['ः', 'ं', '्']) {
        out.push(std::mem::take(&mut word));
      }
      word.push_str(part);
    }
    out.push(word);
  }
  // A lone syllable is an ending (द्री) or a stem's end, not a word; roots (गम्) are.
  out.retain(|w| {
    let k = deva_key(w);
    let vowels = k.chars().filter(|c| "aAiIuUfFxXeEoO".contains(*c)).count();
    vowels > 1 || k.ends_with(|c: char| !"aAiIuUfFxXeEoOMH".contains(c))
  });
  out
}

/// A lexicon headword found by its gloss, with the part of the gloss that says so.
fn headword(works: &Works, r: &WordRow, terms: &[String]) -> Found {
  let (slug, source) = works.get(r.dictionary_id);
  let (gloss, main) = window(r.gloss_en.as_deref().unwrap_or_default(), terms);
  Found {
    word: r.headword.clone(),
    nominative: slug == "apte",
    verb: false,
    tier: if main { 1 } else { 2 },
    source: source.to_string(),
    entry_id: r.id,
    gloss,
  }
}

/// The start of a gloss, or where it first has one of the terms if that comes later; and whether it
/// has it near its start, so that this is what the word mainly means.
fn window(gloss: &str, terms: &[String]) -> (String, bool) {
  const MAIN: usize = 50;
  let gloss = gloss.split_whitespace().collect::<Vec<_>>().join(" ");
  let lower = |s: &str| -> Vec<char> { s.chars().flat_map(char::to_lowercase).collect() };
  let text = lower(&gloss);
  let at = terms
    .iter()
    .filter_map(|t| {
      let t = lower(t);
      text.windows(t.len().max(1)).position(|w| w == t)
    })
    .min();
  match at {
    Some(at) if at + 20 >= GLOSS_CHARS => {
      let from: String = gloss.chars().skip(at - 40).collect();
      (format!("…{}", truncate(from, GLOSS_CHARS).0), false)
    }
    at => (
      truncate(gloss, GLOSS_CHARS).0,
      at.is_some_and(|at| at < MAIN),
    ),
  }
}

/// The stem of a noun given in the nominative: सागरः → सागर, जलम् → जल; पयः → पयस्, वेधाः → वेधस् and
/// श्रीमान् → श्रीमत् as the kosha reads them. Others as they are.
fn stem_of_nominative(slp1: &str) -> String {
  if let Some(neuter) = slp1.strip_suffix(['M', 'm']).filter(|s| s.ends_with('a')) {
    return neuter.to_string();
  }
  // -aḥ, -iḥ, -uḥ usually end a stem in a short vowel.
  let short = slp1
    .strip_suffix('H')
    .filter(|s| s.ends_with(['a', 'i', 'u']));
  if slp1.contains(' ') || short.is_none() && !slp1.ends_with("AH") && !slp1.ends_with("An") {
    return slp1.to_string();
  }
  let is_nominative = |a: &&kosha::PadaInfo| {
    a.vibhakti == Some(VibhaktiId::Prathama) && a.vacana == Some(VacanaId::Eka)
  };
  // The likeliest reading decides (पयस् before पय, from a root).
  let lemma = kosha::usual_analyses(slp1)
    .iter()
    .find(is_nominative)
    .map(|a| deva_key(&a.lemma));
  lemma.unwrap_or_else(|| short.unwrap_or(slp1).to_string())
}

/// What `find_words_by_pattern` picks words by.
struct Wanted {
  target: Option<String>,
  padanta: bool,
  cell: Option<(LingaId, VibhaktiId, VacanaId)>,
  limit: usize,
}

#[derive(Default)]
struct Picked {
  matches: Vec<Value>,
  near: Vec<Value>,
  scanned: usize,
}

impl Wanted {
  /// Blocking: declines and scans every word.
  fn pick(&self, mut found: Vec<Found>) -> Picked {
    found.sort_by_key(|f| f.tier);
    let mut seen = HashSet::new();
    let mut words: Vec<(String, Found)> = Vec::new();
    for f in found {
      let Ok(slp1) = to_slp1(&f.word.replace(['-', '\u{200d}', '\u{200c}'], "")) else {
        continue;
      };
      let slp1 = slp1.trim();
      let sounds = |c: char| c.is_ascii_alphabetic() || c == ' ' || c == '\'';
      if slp1.is_empty() || !slp1.chars().all(sounds) {
        continue;
      }
      let stem = if f.nominative {
        stem_of_nominative(slp1)
      } else {
        slp1.to_string()
      };
      if seen.insert(canon_key(&clean_slp1(&stem))) {
        words.push((to_deva(&stem), f));
      }
      if words.len() == MAX_CANDIDATES {
        break;
      }
    }

    let mut out = Picked {
      scanned: words.len(),
      ..Default::default()
    };
    // (tier, conjunct at the start), then as found.
    let mut matches: Vec<((u8, bool), Value)> = Vec::new();
    for (stem, f) in &words {
      for word in self.forms(stem, f) {
        let Ok(scan) = chandas::identify(&word) else {
          continue;
        };
        let pattern = joined(&scan);
        let row = json!({
          "word": word,
          "stem": stem,
          "pattern": pattern,
          "pretty": pretty_pattern(&pattern),
          "source": f.source,
          "entry_id": f.entry_id,
          "gloss": f.gloss,
        });
        let fits = self
          .target
          .as_deref()
          .is_none_or(|t| pattern_matches(&pattern, t, self.padanta));
        if fits {
          let b = boundary_info(&word);
          let mut row = row;
          row["ganas"] = chandas::ganas(&pattern).join(" ").into();
          row["starts_with_conjunct"] = b.starts_with_conjunct.into();
          row["starts_with_vowel"] = b.starts_with_vowel.into();
          matches.push(((f.tier, b.starts_with_conjunct), row));
        } else if out.near.len() < MAX_NEAR
          && let Some(t) = &self.target
          && pattern_matches(&pattern, t, true)
        {
          out.near.push(row);
        }
      }
    }
    matches.sort_by_key(|(rank, _)| *rank);
    out.matches = matches
      .into_iter()
      .take(self.limit)
      .map(|(_, m)| m)
      .collect();
    out
  }

  /// The word as it is to be used: the stem, or its forms of the case and number asked for.
  fn forms(&self, stem: &str, f: &Found) -> Vec<String> {
    let Some((linga, vibhakti, vacana)) = self.cell else {
      return vec![stem.to_string()];
    };
    // Verbs, phrases, and feminines in another gender.
    if f.verb || stem.contains(' ') || (linga != LingaId::Stri && stem.ends_with('ा')) {
      return vec![];
    }
    let args = StemArgs::Basic {
      stem: stem.to_string(),
    };
    let at = |all: &[VibhaktiId]| all.iter().position(|v| *v == vibhakti);
    let number = VacanaId::ALL.iter().position(|v| *v == vacana);
    prakriya::decline(&args, linga)
      .ok()
      .and_then(|d| Some(d.forms.get(at(VibhaktiId::ALL)?)?.get(number?)?.clone()))
      .unwrap_or_default()
  }
}

// --- propose_poetry ------------------------------------------------------------------------------

pub const PROPOSE_POETRY_DESC: &str = "Show the user the finished words, replacements or verses as a \
   card. Everything is scanned first: with ok false nothing is shown, so mend every error and call \
   again with all items. kind `words`: words or compounds for target_pattern. kind `replacements`: \
   each item's text is the new word and full_line the whole line with it in place, sandhi done; it \
   must keep target_meter or the meter of original_text. kind `verses`: text is a whole verse, one \
   pāda or half-verse per line, in target_meter / target_pattern. Give source_words (stems a \
   compound is made of) to link them to the dictionaries. To change an earlier card, pass its tool \
   call id as revises_tool_call_id.";

const MAX_PROPOSALS: usize = 20;
/// Dictionaries linked per word, and source words per item.
const REFS_PER_WORD: usize = 2;
const MAX_SOURCE_WORDS: usize = 12;

#[derive(Deserialize, Serialize, JsonSchema, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PoetryProposalKind {
  Words,
  Replacements,
  Verses,
}

#[derive(Deserialize, JsonSchema)]
pub struct ProposePoetryInput {
  pub kind: PoetryProposalKind,
  /// Short title of the card.
  pub title: String,
  /// Pattern of the words, of the replaced slot, or of every pāda of a verse: "_ _ . _ _ .",
  /// "GGLGGL", "त त"; "." is laghu, "?" either.
  pub target_pattern: Option<String>,
  /// Meter the full lines / verses must have (any script).
  pub target_meter: Option<String>,
  /// Accept any weight in the last syllable. Default: only for verses.
  pub allow_padanta: Option<bool>,
  /// The user's line or verse, unchanged, when there is one.
  pub original_text: Option<String>,
  /// The part of original_text that the items replace.
  pub replaced_span: Option<String>,
  /// Id of the earlier propose_poetry call that this one revises.
  pub revises_tool_call_id: Option<String>,
  /// 1–20 items.
  pub items: Vec<PoetryItemInput>,
}

#[derive(Deserialize, JsonSchema)]
pub struct PoetryItemInput {
  /// The word, compound or verse in Devanagari.
  pub text: String,
  pub iast: String,
  /// English meaning.
  pub meaning: String,
  /// Analysis of a compound: "वातालयस्य अधीशः".
  pub vigraha: Option<String>,
  /// Gender, case, number … when it matters.
  pub grammar: Option<String>,
  /// Why it suits: tone, allusion, figure.
  pub note: Option<String>,
  /// kind `replacements`: the whole line (or verse) with the item in place.
  pub full_line: Option<String>,
  /// Dictionary stems it is made of: ["वातालय", "अधीश"].
  pub source_words: Option<Vec<String>>,
}

/// Dictionary entries by SLP1 key, the best known works first.
type References = HashMap<String, Vec<Reference>>;

#[derive(Clone, Debug, FromQueryResult)]
struct Reference {
  key: String,
  entry_id: i32,
  dictionary_id: i32,
  headword: String,
  #[sea_orm(skip)]
  dict: String,
}

/// The first works to link to; then the other Sanskrit lexica and thesauri.
const REFERENCE_WORKS: &[&str] = &["mw", "apte", "amarakosha", "abhidhanachintamani", IWN];

const REFERENCES_SQL: &str = "select distinct on (k.key_slp1, k.dictionary_id)
     k.key_slp1 as key, k.entry_id, k.dictionary_id, e.headword
   from entry_keys k join entries e on e.id = k.entry_id
   where k.key_slp1 = any($1) and k.dictionary_id = any($2)
   order by k.key_slp1, k.dictionary_id, k.kind <> 'headword', e.seq";

/// The keys a word can be a headword by: as spelled, then with another ending (नीरधिम् → नीरधि).
fn lookup_keys(word: &str) -> Vec<String> {
  let key = deva_key(word);
  if key.is_empty() {
    return vec![];
  }
  let mut out = spellings(&key);
  for k in ending_variants(&key).iter().flat_map(|k| spellings(k)) {
    if !out.contains(&k) {
      out.push(k);
    }
  }
  out
}

fn is_word(text: &str) -> bool {
  text.split_whitespace().count() == 1
}

/// Every word of the proposal in the dictionaries, in one query.
async fn references(ctx: &ToolCtx, input: &ProposePoetryInput) -> Result<References, String> {
  let mut keys: HashSet<String> = HashSet::new();
  for item in input.items.iter().take(MAX_PROPOSALS) {
    let text = deva(&item.text);
    if is_word(&text) {
      keys.extend(lookup_keys(&text));
    }
    let sources = item.source_words.iter().flatten().take(MAX_SOURCE_WORDS);
    keys.extend(sources.flat_map(|w| lookup_keys(&deva(w))));
  }
  if keys.is_empty() {
    return Ok(References::new());
  }
  let all = routes::all_dictionaries(&ctx.state)
    .await
    .map_err(|e| e.to_string())?;
  let mut works: Vec<&Dictionary> = all
    .iter()
    .filter(|d| matches!(d.kind, DictKind::Lexicon | DictKind::Thesaurus) && d.src_lang == Lang::Sa)
    .collect();
  works.sort_by_key(|d| {
    let first = REFERENCE_WORKS.iter().position(|s| *s == d.slug);
    first.unwrap_or(REFERENCE_WORKS.len())
  });
  let ids: Vec<i32> = works.iter().map(|d| d.id).collect();
  let keys: Vec<String> = keys.into_iter().collect();
  let mut rows =
    Reference::find_by_statement(stmt(REFERENCES_SQL, vec![keys.into(), ids.clone().into()]))
      .all(&ctx.state.db)
      .await
      .map_err(|e| {
        eprintln!("propose_poetry: {e}");
        "database error".to_string()
      })?;
  rows.sort_by_key(|r| ids.iter().position(|id| *id == r.dictionary_id));
  let mut out = References::new();
  for mut r in rows {
    let work = works.iter().find(|d| d.id == r.dictionary_id);
    r.dict = work.map(|d| d.slug.clone()).unwrap_or_default();
    out.entry(r.key.clone()).or_default().push(r);
  }
  Ok(out)
}

pub async fn propose_poetry(ctx: ToolCtx, input: ProposePoetryInput) -> Result<Value, String> {
  let refs = references(&ctx, &input).await?;
  // Blocking: the kosha is decompressed on first use.
  tokio::task::spawn_blocking(move || verify(&input, &refs))
    .await
    .map_err(|e| e.to_string())
}

/// Checks a proposal: the output, with `ok` false and the errors to mend when anything is wrong.
fn verify(input: &ProposePoetryInput, refs: &References) -> Value {
  let mut errors: Vec<String> = Vec::new();
  let mut warnings: Vec<String> = Vec::new();
  let title = input.title.trim();
  if title.is_empty() {
    errors.push("title is empty".into());
  }
  if input.items.is_empty() || input.items.len() > MAX_PROPOSALS {
    errors.push(format!(
      "give 1 to {MAX_PROPOSALS} items, not {}",
      input.items.len()
    ));
  }
  let target = trimmed(&input.target_pattern).and_then(|p| {
    normalize_pattern(p)
      .map_err(|e| errors.push(format!("target_pattern: {e}")))
      .ok()
  });
  let target_meter = trimmed(&input.target_meter);
  let meter = target_meter.and_then(|m| {
    known_meter(m)
      .map_err(|e| errors.push(format!("target_meter: {e}")))
      .ok()
  });
  if meter.is_some() && target.is_none() && input.kind == PoetryProposalKind::Words {
    let w = "target_meter is not checked for single words: give the target_pattern of their place";
    warnings.push(w.into());
  }
  let original_text = trimmed(&input.original_text).map(deva);
  let original = original_text.as_deref().and_then(|t| {
    chandas::identify(t)
      .map_err(|e| errors.push(format!("original_text: {}", e.0)))
      .ok()
  });

  let check = Check {
    kind: input.kind,
    target: target.as_deref(),
    meter,
    padanta: input
      .allow_padanta
      .unwrap_or(input.kind == PoetryProposalKind::Verses),
    original: original.as_ref(),
    refs,
  };
  let mut seen: Vec<(String, Option<String>)> = Vec::new();
  let mut items: Vec<Value> = Vec::new();
  for (i, item) in input.items.iter().take(MAX_PROPOSALS).enumerate() {
    let checked = check.item(item);
    let name = match checked.text.lines().next() {
      Some(line) => format!("Item #{} ({line})", i + 1),
      None => format!("Item #{}", i + 1),
    };
    // (The same word may go into different lines.)
    let line = trimmed(&item.full_line).map(|l| canon_key(&deva_key(&deva(l))));
    let key = (canon_key(&deva_key(&checked.text)), line);
    if let Some(first) = seen.iter().position(|k| *k == key && !key.0.is_empty()) {
      errors.push(format!("{name} repeats item #{}", first + 1));
    }
    seen.push(key);
    errors.extend(checked.errors.iter().map(|e| format!("{name} {e}")));
    warnings.extend(checked.warnings.iter().map(|w| format!("{name}: {w}")));
    items.push(checked.json);
  }

  let mut out = json!({
    "ok": errors.is_empty(),
    "errors": errors,
    "warnings": warnings,
    "kind": input.kind,
    "title": title,
    "target_pattern": target.as_deref().map(shown_pattern),
    "target_pattern_pretty": target.as_deref().map(pretty_pattern),
    "target_meter": meter.map(|m| m.name.as_str()).or(target_meter),
    "original_text": original_text,
    "replaced_span": trimmed(&input.replaced_span).map(deva),
    "original_scansion": original.as_ref().map(|s| {
      let texts = chandas::verse_lines(original_text.as_deref().unwrap_or_default());
      let lines: Vec<Value> = s.lines.iter().zip(texts).map(|(l, text)| {
        json!({ "text": text, "pattern": l.pattern, "pretty": pretty_pattern(&l.pattern),
                "ganas": l.ganas.join(" "), "matras": l.matras })
      }).collect();
      json!({ "meter": meter_json(shown_meter(s, target_meter)), "lines": lines })
    }),
    "items": items,
  });
  if let Some(id) = trimmed(&input.revises_tool_call_id) {
    out["revises_tool_call_id"] = id.into();
  }
  out
}

/// What the items of a proposal are checked against.
struct Check<'a> {
  kind: PoetryProposalKind,
  target: Option<&'a str>,
  meter: Option<&'static MeterInfo>,
  padanta: bool,
  original: Option<&'a Scansion>,
  refs: &'a References,
}

struct Checked {
  text: String,
  /// Each goes on from the item's name.
  errors: Vec<String>,
  warnings: Vec<String>,
  json: Value,
}

impl Check<'_> {
  fn item(&self, item: &PoetryItemInput) -> Checked {
    let mut errors: Vec<String> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();
    let text = deva(&item.text);
    let full_line = trimmed(&item.full_line).map(deva);
    if item.meaning.trim().is_empty() {
      errors.push("has no meaning".into());
    }
    let scan = match text.is_empty() {
      true => {
        errors.push("has no text".into());
        None
      }
      false => chandas::identify(&text)
        .map_err(|e| errors.push(format!("cannot be scanned: {}", e.0)))
        .ok(),
    };
    let full = full_line.as_deref().and_then(|l| {
      chandas::identify(&join_anusvara(l))
        .map_err(|e| errors.push(format!("has a full_line that cannot be scanned: {}", e.0)))
        .ok()
    });

    let mut meter = None;
    if let Some(scan) = &scan {
      match self.kind {
        PoetryProposalKind::Words => errors.extend(self.pattern_error(scan, None)),
        PoetryProposalKind::Replacements => {
          let place = full_line
            .as_deref()
            .and_then(|l| in_line(l, &text))
            .zip(full.as_ref());
          errors.extend(self.pattern_error(scan, place.as_ref().map(|(p, f)| (p, *f))));
          match (&full, &full_line) {
            (Some(full), Some(line)) => {
              errors.extend(self.line_error(full));
              match &place {
                Some((p, _)) => p.hiatus(&mut errors, &mut warnings),
                None => warnings.push(format!(
                  "its full_line does not have it as written (changed by sandhi?): {line}"
                )),
              }
              meter = shown_meter(full, self.meter_name());
            }
            (_, None) => {
              errors.push("needs full_line showing the replacement in context".into());
            }
            _ => {}
          }
        }
        PoetryProposalKind::Verses => {
          errors.extend(self.verse_errors(scan));
          warnings.extend(open_vowels(&text));
          meter = shown_meter(scan, self.meter_name());
          if let Some(m) = meter.filter(|m| m.fit != chandas::Fit::Full) {
            warnings.push(format!("only part of a verse in {}", m.name));
          }
        }
      }
    }

    let (attestation, references, unknown) = self.attest(&text, item);
    if !unknown.is_empty() {
      warnings.push(format!(
        "source_words not found in the dictionaries: {}",
        unknown.join(", ")
      ));
    }
    let boundary = match self.kind {
      PoetryProposalKind::Verses => vec![],
      _ => boundary_info(&text).warnings,
    };
    let lines: Vec<Value> = scan
      .iter()
      .flat_map(|s| &s.lines)
      .map(|l| {
        json!({ "syllables": l.syllables, "pattern": l.pattern,
                "pretty": pretty_pattern(&l.pattern), "ganas": l.ganas.join(" "),
                "matras": l.matras })
      })
      .collect();
    let json = json!({
      "text": text,
      "iast": checked_iast(&item.iast, &text),
      "meaning": item.meaning.trim(),
      "vigraha": trimmed(&item.vigraha),
      "grammar": trimmed(&item.grammar),
      "note": trimmed(&item.note),
      "full_line": full_line,
      "lines": lines,
      "meter": meter_json(meter),
      "full_line_scansion": full.as_ref().map(|s| {
        let by_line = |f: fn(&ScannedLine) -> String| {
          s.lines.iter().map(f).collect::<Vec<_>>().join(" | ")
        };
        json!({ "pattern": joined(s), "pretty": by_line(|l| pretty_pattern(&l.pattern)),
                "ganas": by_line(|l| l.ganas.join(" ")),
                "matras": s.lines.iter().map(|l| l.matras).sum::<i32>() })
      }),
      "attestation": attestation,
      "references": references,
      "boundary_warnings": boundary,
    });
    Checked {
      text,
      errors,
      warnings,
      json,
    }
  }

  fn meter_name(&self) -> Option<&'static str> {
    self.meter.map(|m| m.name.as_str())
  }

  /// A word or replacement against the target pattern: by itself or, when its line is there, as it
  /// scans in its place (what follows can make its last syllable guru).
  fn pattern_error(&self, scan: &Scansion, place: Option<(&InLine, &Scansion)>) -> Option<String> {
    let target = self.target?;
    let actual = joined(scan);
    let diff = pattern_diff(&actual, target, self.padanta)?;
    if let Some((p, full)) = place {
      let all = joined(full);
      let there = all.get(p.syllables_before..p.syllables_before + actual.len());
      if there.is_some_and(|there| pattern_matches(there, target, self.padanta)) {
        return None;
      }
    }
    Some(format!(
      "scans as {actual} ({}), expected {} ({}): {diff}",
      pretty_pattern(&actual),
      shown_pattern(target),
      pretty_pattern(target)
    ))
  }

  /// The line with a replacement: in the meter asked for, else in that of the original.
  fn line_error(&self, full: &Scansion) -> Option<String> {
    if let Some(m) = self.meter {
      // A line of a verse in a meter of unlike pādas is not in the meter by itself.
      let as_original = self
        .original
        .is_some_and(|o| match_meter_name(o, &m.name) && same_lines(o, full, m.kind));
      if match_meter_name(full, &m.name) || as_original {
        return None;
      }
      return Some(format!(
        "has a full_line that is not in {}: {}",
        m.name,
        faults(full, m)
      ));
    }
    let original = self.original?;
    let was = scanned_lines(original);
    match shown_meter(original, None) {
      Some(m) => {
        let kept = match_meter_name(full, &m.name) || same_lines(original, full, m.kind);
        (!kept).then(|| {
          format!(
            "has a full_line that loses the meter of the original ({}): original {was}; proposed {}",
            m.name,
            scanned_lines(full)
          )
        })
      }
      // Of a text in no known meter only a single line says what to keep.
      None if original.lines.len() == 1 => {
        (!same_lines(original, full, MeterKind::Vrtta)).then(|| {
          format!(
            "has a full_line with another pattern than the original: original {was}; proposed {}",
            scanned_lines(full)
          )
        })
      }
      None => None,
    }
  }

  fn verse_errors(&self, scan: &Scansion) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(m) = self.meter
      && !match_meter_name(scan, &m.name)
    {
      out.push(format!("is not in {}: {}", m.name, faults(scan, m)));
    }
    if let Some(d) = self
      .target
      .and_then(|t| text_diff(scan, t, self.padanta, true))
    {
      out.push(format!(
        "does not have the pattern in every pāda: {d}; it scans {}",
        scanned_lines(scan)
      ));
    }
    out
  }

  /// Where the item is attested, its dictionary links, and the source words no work has.
  fn attest(&self, text: &str, item: &PoetryItemInput) -> (&'static str, Vec<Value>, Vec<String>) {
    let mut links: Vec<Value> = Vec::new();
    let mut linked: HashSet<i32> = HashSet::new();
    let mut link = |word: &str| {
      let hits: Vec<&Reference> = lookup_keys(word)
        .iter()
        .filter_map(|k| self.refs.get(k))
        .flatten()
        .collect();
      for r in hits.iter().take(REFS_PER_WORD) {
        if linked.insert(r.entry_id) {
          links.push(json!({ "word": r.headword, "entry_id": r.entry_id, "dict": r.dict }));
        }
      }
      !hits.is_empty()
    };
    let in_kosha = |word: &str| {
      let key = deva_key(word);
      !key.is_empty() && kosha::contains(&key)
    };
    let attestation = if !is_word(text) {
      "compound"
    } else if link(text) {
      "dictionary"
    } else if in_kosha(text) {
      "kosha"
    } else {
      "compound"
    };
    let sources = item.source_words.iter().flatten().take(MAX_SOURCE_WORDS);
    let unknown = sources
      .map(|w| deva(w))
      .filter(|w| !w.is_empty() && !link(w) && !in_kosha(w))
      .collect();
    (attestation, links, unknown)
  }
}

/// The model's IAST when it is that of the text, else made from the text.
fn checked_iast(iast: &str, text: &str) -> String {
  let iast = iast.trim();
  if canon_key(&iast_key(iast)) == canon_key(&deva_key(text)) {
    return iast.to_string();
  }
  convert(text, Scheme::Devanagari, Scheme::Iast)
}

/// `line 1: — — ⏑ … (त त ज ग ग)` for every line.
fn scanned_lines(s: &Scansion) -> String {
  s.lines
    .iter()
    .enumerate()
    .map(|(i, l)| {
      format!(
        "line {}: {} ({}, {} syllables, {} mātrās)",
        i + 1,
        pretty_pattern(&l.pattern),
        l.ganas.join(" "),
        l.pattern.len(),
        l.matras
      )
    })
    .collect::<Vec<_>>()
    .join("; ")
}

/// Why a text is not in a meter, and how all of it scans.
fn faults(s: &Scansion, meter: &MeterInfo) -> String {
  let faults = meter_faults(s, meter);
  let why = match faults.is_empty() {
    true => "each line fits, but not together as one verse (at most four pādas)".to_string(),
    false => faults.join("; "),
  };
  format!("{why}. It scans {}", scanned_lines(s))
}

/// Whether every line scans as one of the original's does (a jāti: has as many mātrās).
fn same_lines(original: &Scansion, new: &Scansion, kind: MeterKind) -> bool {
  new.lines.iter().all(|n| {
    original.lines.iter().any(|o| {
      pattern_matches(&n.pattern, &o.pattern, true)
        || (kind == MeterKind::Jati && n.matras == o.matras)
    })
  })
}

/// A replacement's place in its line.
struct InLine {
  before: String,
  text: String,
  after: String,
  syllables_before: usize,
}

/// Finds the text in the line as whole words.
fn in_line(line: &str, text: &str) -> Option<InLine> {
  let edge = |c: Option<char>| c.is_none_or(|c| c.is_whitespace() || "।॥|,-".contains(c));
  let at = line.match_indices(text).map(|(i, _)| i).find(|&i| {
    edge(line[..i].chars().next_back()) && edge(line[i + text.len()..].chars().next())
  })?;
  let before = &line[..at];
  Some(InLine {
    syllables_before: chandas::identify(before).map_or(0, |s| joined(&s).len()),
    before: before.to_string(),
    text: text.to_string(),
    after: line[at + text.len()..].to_string(),
  })
}

impl InLine {
  /// Vowels that meet unjoined around the replacement: the line would lose a syllable.
  fn hiatus(&self, errors: &mut Vec<String>, warnings: &mut Vec<String>) {
    for (a, b) in [(&self.before, &self.text), (&self.text, &self.after)] {
      let words = (
        a.split_whitespace().next_back(),
        b.split_whitespace().next(),
      );
      let (Some(x), Some(y)) = words else { continue };
      // The next line starts anew.
      if a.trim_end_matches(' ').ends_with('\n') || b.trim_start_matches(' ').starts_with('\n') {
        continue;
      }
      match same_line_hiatus(a, b) {
        Some(Hiatus::Fuses) => errors.push(format!(
          "leaves sandhi undone in full_line at \"{x} {y}\": joined, the line has another syllable \
           count. Pick a word that does not meet a vowel there, or write the line with sandhi"
        )),
        Some(Hiatus::MayFuse) => warnings.push(format!(
          "\"{x} {y}\" would join by sandhi unless {x} is pragṛhya"
        )),
        Some(Hiatus::Lightens) => warnings.push(format!(
          "sandhi at \"{x} {y}\" makes the last syllable of {x} laghu: write it out"
        )),
        None => {}
      }
    }
  }
}

/// Places in a verse where sandhi would take a syllable away.
fn open_vowels(verse: &str) -> Option<String> {
  let mut at: Vec<String> = Vec::new();
  for line in chandas::verse_lines(verse) {
    let words: Vec<&str> = line.split_whitespace().collect();
    for w in words.windows(2) {
      if hiatus(w[0], w[1]) == Some(Hiatus::Fuses) {
        at.push(format!("\"{} {}\"", w[0], w[1]));
      }
    }
  }
  at.truncate(4);
  (!at.is_empty()).then(|| {
    format!(
      "sandhi left undone at {}: joined, the line has fewer syllables",
      at.join(", ")
    )
  })
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn kinds_have_ids() {
    for k in [AgentKind::General, AgentKind::Poetry] {
      assert_eq!(AgentKind::from_id(k.id()), Some(k));
      assert_eq!(json!(k), json!(k.id()));
    }
    assert_eq!(AgentKind::default(), AgentKind::General);
    assert_eq!(AgentKind::from_id("puzzle"), None);
  }

  fn scan_json(input: Value) -> Value {
    scan_items(&serde_json::from_value(input).unwrap()).unwrap()
  }

  #[test]
  fn scans_epithets_against_a_pattern() {
    let out = scan_json(json!({
      "items": ["वातालयाधीश", "शेषाद्रिसंतृप्त", "prahlAdasaMsevya", "नारायण"],
      "target_pattern": "_ _ . _ _ .",
    }));
    assert_eq!(out["target_pattern"], "GGLGGL");
    assert_eq!(out["target_meter"], Value::Null);
    let items = out["items"].as_array().unwrap();
    for (item, conjunct) in items.iter().zip([false, false, true]) {
      assert_eq!(item["matches_pattern"], true, "{item}");
      assert_eq!(item["pretty"], "— — ⏑ — — ⏑");
      assert_eq!(item["ganas"], "त त");
      assert_eq!(item["matras"], 10);
      assert_eq!(item["boundary"]["starts_with_conjunct"], conjunct);
      assert!(item.get("in_context").is_none() && item.get("meter").is_none());
    }
    assert_eq!(
      items[0]["syllables"][0],
      json!({ "text": "वा", "guru": true })
    );
    assert_eq!(items[2]["text"], "प्रह्लादसंसेव्य");
    assert_eq!(items[3]["matches_pattern"], false);
    let why = items[3]["mismatch"].as_str().unwrap();
    assert!(why.starts_with("length 4 vs expected 6"), "{why}");
  }

  #[test]
  fn scans_inflected_synonyms() {
    let out = scan_json(json!({
      "items": ["नीरधिम्", "वारिधिम्", "तोयधिम्", "पयोधिम्", "जलधिम्", "xyz1", "123"],
      "target_pattern": "_ . _",
    }));
    let items = &out["items"];
    for i in 0..3 {
      assert_eq!(items[i]["matches_pattern"], true, "{}", items[i]);
      assert_eq!(items[i]["boundary"]["ends_with_hal_or_visarga"], true);
    }
    assert_eq!(
      items[3]["mismatch"],
      "syllable 1 is L, expected G; syllable 2 is G, expected L (actual: L G G, expected: G L G)"
    );
    assert_eq!(
      items[4]["mismatch"],
      "syllable 1 is L, expected G (actual: L L G, expected: G L G)"
    );
    assert!(items[6]["error"].is_string() && items[6]["matches_pattern"].is_null());
  }

  #[test]
  fn scans_candidates_in_their_pada() {
    let out = scan_json(json!({
      "items": ["कञ्जाक्ष", "लक्ष्मीश", "वैकुण्ठ", "श्रीकान्त", "अब्जाक्ष", "पद्मनाभ"],
      "left_context": "गोविन्द",
      "right_context": "नमो नमस्ते",
      "target_pattern": "त",
      "target_meter": "indravajra",
    }));
    let items = &out["items"];
    for i in 0..3 {
      let c = &items[i]["in_context"];
      assert_eq!(c["context_preserved"], true, "{c}");
      assert_eq!(c["meter"], "इन्द्रवज्रा");
      assert_eq!(c["pattern"], "GGLGGLLGLGG");
      assert_eq!(c["note"], Value::Null);
      assert_eq!(items[i]["matches_meter"], true);
      assert_eq!(items[i]["meter"]["name"], "इन्द्रवज्रा");
    }
    assert_eq!(
      items[0]["in_context"]["full_text"],
      "गोविन्द कञ्जाक्ष नमो नमस्ते"
    );
    // In isolation both fit; in the pāda neither does.
    for (i, why) in [
      (
        3,
        "Leading conjunct turns preceding syllable 'न्द' from L to G",
      ),
      (
        4,
        "Initial vowel triggers sandhi with the preceding word, altering the syllable count",
      ),
    ] {
      let c = &items[i]["in_context"];
      assert_eq!(items[i]["matches_pattern"], true);
      assert_eq!(items[i]["matches_meter"], false);
      assert_eq!(c["context_preserved"], false);
      assert_eq!(c["meter"], Value::Null);
      assert_eq!(c["note"], why);
    }
    // Of the wrong length, but the words around it are as they were.
    assert_eq!(items[5]["in_context"]["context_preserved"], true);
    assert_eq!(items[5]["matches_meter"], false);
  }

  #[test]
  fn scans_what_follows_a_candidate() {
    let one = |text: &str, right: &str| {
      let out = scan_json(json!({ "items": [text], "right_context": right }));
      out["items"][0]["in_context"].clone()
    };
    let c = one("रामः", "अत्र");
    assert_eq!(c["context_preserved"], false);
    assert!(
      c["note"]
        .as_str()
        .unwrap()
        .contains("altering the syllable count"),
      "{c}"
    );
    // सागरम् इह: the vowel takes up the म्, the candidate's own end changes.
    for word in ["सागरम्", "सागरं"] {
      let c = one(word, "इह");
      assert_eq!(c["context_preserved"], true, "{c}");
      let note = c["note"].as_str().unwrap();
      assert!(note.contains("scans — ⏑ ⏑, not — ⏑ —"), "{note}");
    }
    let c = one("गोविन्द", "प्रभो");
    assert!(c["note"].as_str().unwrap().contains("scans — — —"), "{c}");
    // A vowel takes up the consonant before it.
    let out = scan_json(json!({ "items": ["अमलम्"], "left_context": "भज तम्" }));
    let c = &out["items"][0]["in_context"];
    assert_eq!(c["context_preserved"], false);
    let note = c["note"].as_str().unwrap();
    assert!(
      note.starts_with("Initial vowel takes up") && note.ends_with("from G to L"),
      "{note}"
    );
  }

  #[test]
  fn scans_verses_line_by_line() {
    let out = scan_json(json!({
      "items": ["गोविन्द कञ्जाक्ष नमो नमस्ते\nगोविन्द वैकुण्ठ नमो नमस्ते"],
      "target_pattern": "त त ज ग ग",
    }));
    let item = &out["items"][0];
    assert_eq!(item["matches_pattern"], true, "{item}");
    assert_eq!(item["lines"].as_array().unwrap().len(), 2);
    assert_eq!(item["meter"]["name"], "इन्द्रवज्रा");
    assert_eq!(item["matches_meter"], Value::Null);
    let bad = |v: Value| scan_items(&serde_json::from_value(v).unwrap()).unwrap_err();
    assert!(bad(json!({ "items": [] })).contains("1 to 40"));
    assert!(bad(json!({ "items": ["राम"], "target_pattern": "abc" })).contains("\"a\""));
    assert!(bad(json!({ "items": ["राम"], "target_meter": "foo" })).contains("catalogue"));
  }

  fn found(word: &str, tier: u8) -> Found {
    Found {
      word: word.into(),
      nominative: false,
      verb: false,
      tier,
      source: "x".into(),
      entry_id: 1,
      gloss: String::new(),
    }
  }

  fn words(rows: &[Value]) -> Vec<&str> {
    rows.iter().filter_map(|r| r["word"].as_str()).collect()
  }

  #[test]
  fn picks_words_by_pattern() {
    let wanted = |target: Option<&str>, cell| Wanted {
      target: target.map(|t| normalize_pattern(t).unwrap()),
      padanta: false,
      cell,
      limit: 30,
    };
    let sea = ["समुद्र", "श्रीकान्त", "वैकुण्ठ", "गोविन्द", "वैकुंठ", "गोविन्दः"];
    let mut list: Vec<Found> = sea.iter().map(|w| found(w, 0)).collect();
    list[5].nominative = true;
    list.push(found("लक्ष्मीश", 1));
    list.push(found("दैत्यारि", 0));
    list.push(found("कंसारे", 0));
    let picked = wanted(Some("GGL"), None).pick(list);
    assert_eq!(picked.scanned, 7);
    // By tier, a conjunct at the start after the others; each word once.
    let want = ["वैकुण्ठ", "गोविन्द", "दैत्यारि", "श्रीकान्त", "लक्ष्मीश"];
    assert_eq!(words(&picked.matches), want);
    assert_eq!(picked.matches[0]["ganas"], "त");
    assert_eq!(words(&picked.near), ["कंसारे"]);

    let sea = ["नीरधि", "पयोधि", "वारिधि", "जलधि"];
    let cell = Some((LingaId::Pum, VibhaktiId::Dvitiya, VacanaId::Eka));
    let picked = wanted(Some("_ . _"), cell).pick(sea.iter().map(|w| found(w, 0)).collect());
    assert_eq!(words(&picked.matches), ["नीरधिम्", "वारिधिम्"]);
    assert_eq!(picked.matches[0]["stem"], "नीरधि");
  }

  #[test]
  fn reads_stems_and_translations() {
    for (word, stem) in [
      ("sAgaraH", "sAgara"),
      ("udaDiH", "udaDi"),
      ("jalam", "jala"),
      ("payaH", "payas"),
      ("veDAH", "veDas"),
      ("SrImAn", "SrImat"),
      ("rAjan", "rAjan"),
      ("kzvaNkaPAH", "kzvaNkaPAH"),
      ("gacCati", "gacCati"),
    ] {
      assert_eq!(stem_of_nominative(word), stem);
    }
    assert_eq!(
      sa_words("सामुद्रः -द्री -द्रं, सरित्प-तिः, नाविकः-सांयात्रिकः (भू) गम् वि-, द्री"),
      ["सामुद्रः", "सरित्पतिः", "नाविकः", "सांयात्रिकः", "गम्"]
    );
    let long = format!("{} N. of Viṣṇu, L.", "x".repeat(300));
    let (w, main) = window(&long, &["viṣṇu".into()]);
    assert!(
      w.starts_with('…') && w.contains("N. of Viṣṇu") && !main,
      "{w}"
    );
    let sea = window("the ocean", &["ocean".into()]);
    assert_eq!(sea, ("the ocean".to_string(), true));
  }

  fn works() -> Works {
    let work = |(id, slug): (i32, &str)| Dictionary {
      id,
      slug: slug.into(),
      name: slug.into(),
      short_name: slug.into(),
      kind: DictKind::Thesaurus,
      src_lang: Lang::Sa,
      tgt_lang: Lang::Sa,
      description: None,
      attribution: None,
      entry_count: 1,
      sort_order: id,
    };
    let slugs = [(1, "amarakosha"), (2, "abhidhanaratnamala"), (3, "apte-en")];
    Works(slugs.map(work).to_vec())
  }

  fn row(dictionary_id: i32, headword: &str, senses: &[&str], data: Value) -> WordRow {
    WordRow {
      id: dictionary_id,
      dictionary_id,
      headword: headword.into(),
      senses: senses.iter().map(|s| s.to_string()).collect(),
      data: Some(data),
      gloss_en: None,
      exact: true,
    }
  }

  #[test]
  fn reads_dictionary_entries() {
    let got = |found: &[Found]| -> Vec<(String, u8, String)> {
      let of = |f: &Found| (f.word.clone(), f.tier, f.gloss.clone());
      found.iter().map(of).collect()
    };
    let w = |word: &str, tier: u8, gloss: &str| (word.to_string(), tier, gloss.to_string());
    let siva = row(
      1,
      "शिव",
      &[
        "शिव नपुं।<br>शुभम्<br><b>समानार्थकाः</b> <a data-q=\"शुभ\">शुभ</a>",
        "शिव पुं।<br>शिवः<br><b>समानार्थकाः</b> <a data-q=\"शम्भु\">शम्भु</a><br><b>पत्नी</b> \
         <a data-q=\"पार्वती\">पार्वती</a>, <a data-q=\"शिवस्य गणः\">शिवस्य गणः</a><br>\
         <b>पदार्थ-विभागः</b> <a data-q=\"द्रव्यम्\">द्रव्यम्</a>",
      ],
      json!({ "synonyms": [["शुभ", "शिव"], ["शम्भु", "शिव"]] }),
    );
    let found = synonyms(&works(), &siva);
    assert_eq!(
      got(&found),
      [
        w("शुभ", 0, "= शुभम्"),
        w("शिव", 0, "= शुभम्"),
        w("शम्भु", 0, "= शिवः"),
        w("शिव", 0, "= शिवः"),
        w("पार्वती", 2, "related to शिवः पत्नी"),
      ]
    );
    let own = own_synset(&found, &sounds(&query_keys("shiva")));
    assert_eq!(
      own,
      HashSet::from(["SaMBu".to_string(), "Siva".to_string()])
    );
    // Words of one verse; not those of the kāṇḍa of homonyms.
    let html = "<b>सहपठिताः</b> <a data-q=\"कमल\">कमल</a>";
    let verse = |v: &str| row(2, "पद्म", &[html], json!({ "verses": [v] }));
    let found = synonyms(&works(), &verse("3.679"));
    assert_eq!(got(&found), [w("कमल", 2, "listed with पद्म (3.679)")]);
    assert!(synonyms(&works(), &verse("5.812")).is_empty());
    let sea = row(
      3,
      "sea",
      &[
        "<b>Sea</b> <span class=\"sa\">सागरः, जल-धिः</span>; ‘go to sea’ <span class=\"sa\">नाविकः</span>",
      ],
      Value::Null,
    );
    let found = translations(&works(), &sea);
    let tiers: Vec<(&str, u8)> = found.iter().map(|f| (f.word.as_str(), f.tier)).collect();
    assert_eq!(tiers, [("सागरः", 1), ("जलधिः", 1), ("नाविकः", 2)]);
  }

  fn propose(input: Value) -> Value {
    let refs = References::from([(
      "govinda".to_string(),
      vec![Reference {
        key: "govinda".into(),
        entry_id: 7,
        dictionary_id: 1,
        headword: "गोविन्द".into(),
        dict: "mw".into(),
      }],
    )]);
    verify(&serde_json::from_value(input).unwrap(), &refs)
  }

  fn item(text: &str) -> Value {
    json!({ "text": text, "iast": "", "meaning": "m" })
  }

  fn errors(out: &Value) -> Vec<&str> {
    let errors = out["errors"].as_array().unwrap();
    assert_eq!(out["ok"], errors.is_empty());
    errors.iter().map(|e| e.as_str().unwrap()).collect()
  }

  #[test]
  fn proposes_words() {
    let out = propose(json!({
      "kind": "words", "title": "Viṣṇu", "target_pattern": "_ _ . _ _ .",
      "revises_tool_call_id": "call_1",
      "items": [item("वातालयाधीश"), item("शेषाद्रिसंतृप्त"),
        { "text": "प्रह्लादसंसेव्य", "iast": "prahlāda-saṃsevya", "meaning": "served by Prahlāda",
          "vigraha": " ", "source_words": ["गोविन्द", "क्ष्वङ्कफ"] }],
    }));
    assert!(errors(&out).is_empty(), "{out}");
    assert_eq!(out["target_pattern"], "GGLGGL");
    assert_eq!(out["target_pattern_pretty"], "— — ⏑ — — ⏑");
    assert_eq!(out["revises_tool_call_id"], "call_1");
    assert_eq!(out["original_scansion"], Value::Null);
    let items = &out["items"];
    assert_eq!(items[0]["iast"], "vātālayādhīśa");
    assert_eq!(items[0]["lines"][0]["ganas"], "त त");
    assert_eq!(items[0]["attestation"], "compound");
    assert_eq!(items[0]["boundary_warnings"], json!([]));
    assert_eq!(items[2]["iast"], "prahlāda-saṃsevya");
    assert_eq!(items[2]["vigraha"], Value::Null);
    assert_eq!(items[2]["boundary_warnings"].as_array().unwrap().len(), 1);
    assert_eq!(
      items[2]["references"],
      json!([{ "word": "गोविन्द", "entry_id": 7, "dict": "mw" }])
    );
    assert!(out["warnings"][0].as_str().unwrap().contains("क्ष्वङ्कफ"));

    let out = propose(json!({
      "kind": "words", "title": "Viṣṇu", "target_pattern": "त त",
      "items": [item("गोविन्द"), item("गोविन्दः"), item("गोविन्द"), item(" "),
                { "text": "रामः", "iast": "", "meaning": "" }],
    }));
    let e = errors(&out);
    assert_eq!(
      e[0],
      "Item #1 (गोविन्द) scans as GGL (— — ⏑), expected GGLGGL (— — ⏑ — — ⏑): length 3 vs expected \
       6 (actual: G G L, expected: G G L G G L)"
    );
    assert!(
      e.iter()
        .any(|e| e.starts_with("Item #3 (गोविन्द) repeats item #1")),
      "{e:?}"
    );
    assert!(e.contains(&"Item #4 has no text"), "{e:?}");
    assert!(e.contains(&"Item #5 (रामः) has no meaning"), "{e:?}");
    assert_eq!(out["items"][0]["attestation"], "dictionary");
    // The stem's entry stands for the nominative.
    assert_eq!(out["items"][1]["attestation"], "dictionary");
    assert_eq!(out["items"][4]["attestation"], "kosha");

    let out = propose(json!({
      "kind": "words", "title": "", "target_pattern": "Q", "target_meter": "foo", "items": [],
    }));
    assert_eq!(errors(&out).len(), 4, "{out}");
  }

  fn replacement(text: &str, line: &str) -> Value {
    json!({ "text": text, "iast": "", "meaning": "m", "full_line": line })
  }

  #[test]
  fn proposes_replacements() {
    let propose = |target: Value, items: Value| {
      propose(json!({
        "kind": "replacements", "title": "t", "original_text": "गोविन्द पद्माक्ष नमो नमस्ते।",
        "replaced_span": "पद्माक्ष", "target_meter": target, "target_pattern": "GGL",
        "items": items,
      }))
    };
    for target in [json!("indravajrā"), Value::Null] {
      let out = propose(
        target.clone(),
        json!([
          replacement("कञ्जाक्ष", "गोविन्द कञ्जाक्ष नमो नमस्ते"),
          replacement("वैकुण्ठ", "गोविन्द वैकुण्ठ नमो नमस्ते"),
        ]),
      );
      assert!(errors(&out).is_empty(), "{out}");
      assert_eq!(out["original_scansion"]["meter"]["name"], "इन्द्रवज्रा");
      assert_eq!(
        out["original_scansion"]["lines"][0]["text"],
        "गोविन्द पद्माक्ष नमो नमस्ते"
      );
      assert_eq!(out["items"][0]["meter"]["name"], "इन्द्रवज्रा");
      assert_eq!(
        out["items"][0]["full_line_scansion"]["pattern"],
        "GGLGGLLGLGG"
      );

      let out = propose(
        target,
        json!([
          replacement("श्रीकान्त", "गोविन्द श्रीकान्त नमो नमस्ते"),
          replacement("अब्जाक्ष", "गोविन्द अब्जाक्ष नमो नमस्ते"),
          replacement("अब्जाक्ष", "गोविन्दाब्जाक्ष नमो नमस्ते"),
          item("लक्ष्मीश"),
          replacement("केशव", "गोविन्द केशव नमो नमस्ते"),
        ]),
      );
      let e = errors(&out);
      let has = |start: &str, part: &str| {
        let found = e.iter().any(|e| e.starts_with(start) && e.contains(part));
        assert!(found, "{start} … {part}: {e:?}");
      };
      has("Item #1 (श्रीकान्त) has a full_line", "— — — — — ⏑ ⏑ — ⏑ — —");
      has("Item #2 (अब्जाक्ष) leaves sandhi undone", "गोविन्द अब्जाक्ष");
      has("Item #3 (अब्जाक्ष) has a full_line", "10 syllables");
      has("Item #4 (लक्ष्मीश) needs full_line", "");
      has("Item #5 (केशव) scans as GLL", "syllable 2 is L, expected G");
    }
  }

  #[test]
  fn checks_replacements_in_their_place() {
    // The slot is guru at its end only through what follows.
    let out = propose(json!({
      "kind": "replacements", "title": "t", "target_pattern": "G L G",
      "items": [replacement("माधव", "माधव प्रभो")],
    }));
    assert!(errors(&out).is_empty(), "{out}");
    // No known meter: a single line keeps its pattern.
    let line = |new: &str| {
      propose(json!({
        "kind": "replacements", "title": "t", "original_text": "सागरम् अद्य पश्यामि भोः सखे त्वम्",
        "items": [replacement(new, &format!("{new} अद्य पश्यामि भोः सखे त्वम्"))],
      }))
    };
    assert!(errors(&line("नीरधिम्")).is_empty());
    assert_eq!(errors(&line("जलधिम्")).len(), 1);
    // One line of an āryā keeps its mātrās.
    let arya = "आ परितोषाद्विदुषां न साधु मन्ये प्रयोगविज्ञानम्।\n\
                बलवदपि शिक्षितानामात्मन्यप्रत्ययं चेतः॥";
    let line = |new: &str| {
      propose(json!({
        "kind": "replacements", "title": "t", "original_text": arya, "target_meter": "āryā",
        "items": [replacement(new, &format!("बलवदपि शिक्षितानामात्मन्यप्रत्ययं {new}"))],
      }))
    };
    assert!(errors(&line("चित्तम्")).is_empty(), "{}", line("चित्तम्"));
    assert_eq!(errors(&line("मानसम्")).len(), 1);
  }

  #[test]
  fn proposes_verses() {
    let verse = |meter: &str, text: &str| {
      propose(json!({
        "kind": "verses", "title": "t", "target_meter": meter, "items": [item(text)],
      }))
    };
    let gita = "धर्मक्षेत्रे कुरुक्षेत्रे समवेता युयुत्सवः।\nमामकाः पाण्डवाश्चैव किमकुर्वत सञ्जय॥";
    let out = verse("anushtubh", gita);
    assert!(errors(&out).is_empty(), "{out}");
    assert_eq!(out["target_meter"], "अनुष्टुप्");
    assert_eq!(out["items"][0]["meter"]["fit"], "full");
    assert_eq!(out["items"][0]["lines"].as_array().unwrap().len(), 2);
    assert_eq!(out["warnings"], json!([]));

    let out = verse("anushtubh", &gita.replace("युयुत्सवः", "योद्धुकामाः"));
    let e = errors(&out);
    assert!(e[0].starts_with("Item #1 (धर्मक्षेत्रे"), "{e:?}");
    assert!(
      e[0].contains("is not in अनुष्टुप्: pāda 2: syllables 5–7 are"),
      "{e:?}"
    );

    let pada = "गोविन्द कञ्जाक्ष नमो नमस्ते";
    let four = [pada; 4].join("\n");
    let out = verse("इन्द्रवज्रा", &four);
    assert!(errors(&out).is_empty(), "{out}");
    let bad = four.replacen("कञ्जाक्ष", "माधव", 1);
    let out = verse("इन्द्रवज्रा", &bad);
    let e = errors(&out);
    assert!(
      e[0].contains("line 1: syllable 5 is L, expected G"),
      "{e:?}"
    );
    assert!(e[0].contains("line 4: — — ⏑"), "{e:?}");

    // By pattern: every pāda, the last syllable free; half a verse is said to be one.
    let out = propose(json!({
      "kind": "verses", "title": "t", "target_pattern": "त त ज ग ग",
      "items": [item(&format!("{pada} {pada}")), item(&bad)],
    }));
    let e = errors(&out);
    assert!(
      e.len() == 1 && e[0].starts_with("Item #2") && e[0].contains("line 1:"),
      "{e:?}"
    );
    assert!(
      out["warnings"][0]
        .as_str()
        .unwrap()
        .contains("only part of a verse")
    );
  }
}
