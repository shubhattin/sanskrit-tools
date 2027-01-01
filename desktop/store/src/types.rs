//! What the store answers with: the same shapes as the web API's (`docs/api.md`), as plain Rust.

use sans_dict::vidyut::kosha::PadaInfo;
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct Dictionary {
  pub id: i64,
  pub slug: String,
  pub name: String,
  pub short_name: String,
  /// `lexicon` | `thesaurus` | `dhatu_work` | `sutra_commentary` | `concordance`
  pub kind: String,
  pub src_lang: String,
  pub tgt_lang: String,
  pub description: Option<String>,
  pub attribution: Option<String>,
  pub sort_order: i64,
  pub entry_count: i64,
}

#[derive(Clone, Debug, Serialize)]
pub struct Entry {
  pub id: i64,
  pub dictionary_id: i64,
  pub seq: i64,
  pub headword: String,
  /// Sanitized HTML fragments, one per sense ([`crate::markup`] reads them).
  pub senses: Vec<String>,
  pub data: Option<serde_json::Value>,
  pub sutra_id: Option<String>,
  pub dhatu_id: Option<i64>,
}

/// How a search found an entry: `exact` | `form` | `fuzzy` | `prefix` | `fulltext`.
#[derive(Clone, Debug, Serialize)]
pub struct EntryHit {
  pub entry: Entry,
  pub match_kind: &'static str,
  /// English mode: the gloss around the words searched for, `\u{1}`…`\u{2}` around each.
  pub snippet: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct DictionaryHits {
  pub dictionary: Dictionary,
  pub entries: Vec<EntryHit>,
  /// All the entries found in this work (more than `entries` when cut at the limit).
  pub total: i64,
}

#[derive(Clone, Debug, Serialize)]
pub struct FormAnalysis {
  /// The analysed form (Devanagari)
  pub form: String,
  pub lemma: String,
  pub root: Option<String>,
  /// e.g. `पुमान् · तृतीया · एकः; नपुंसकम् · तृतीया · एकः`
  pub analysis: String,
  /// `ashtadhyayi_shabda` | `heritage_decl` | `heritage_kridanta` | `heritage_conj`
  pub source: String,
  /// Paradigms containing the form (first is the primary one)
  pub paradigm_ids: Vec<i64>,
  pub cells: Vec<Vec<i16>>,
  #[serde(skip)]
  pub lemma_key: String,
  #[serde(skip)]
  pub root_key: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct SearchResponse {
  pub query: String,
  pub slp1: Vec<String>,
  /// `sa` | `en`
  pub mode: &'static str,
  pub groups: Vec<DictionaryHits>,
  pub forms: Vec<FormAnalysis>,
  /// The query's readings by vidyut's kosha, likeliest first.
  pub vidyut_forms: Vec<PadaInfo>,
  pub did_you_mean: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Suggestion {
  pub headword: String,
  pub slp1: String,
  pub count: i64,
}

#[derive(Clone, Debug, Serialize)]
pub struct BrowseItem {
  pub id: i64,
  pub seq: i64,
  pub headword: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Sutra {
  /// `a.p.nnn`, e.g. `1.1.001`
  pub id: String,
  pub adhyaya: i64,
  pub pada: i64,
  pub num: i64,
  pub text: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct SutraDetail {
  pub sutra: Sutra,
  pub prev: Option<Sutra>,
  pub next: Option<Sutra>,
  /// The commentaries, meanings, vārttikas … of the sūtra, by work.
  pub works: Vec<WorkEntries>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Dhatu {
  pub id: i64,
  /// `gg.nnnn`, vidyut's code too (`01.0001`)
  pub number: String,
  pub upadesha: String,
  pub root: String,
  pub artha: String,
  pub gana: i64,
  /// `P` | `A` | `U`
  pub pada: Option<String>,
  pub it: Option<String>,
  pub extra: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct DhatuDetail {
  pub dhatu: Dhatu,
  pub works: Vec<WorkEntries>,
}

#[derive(Clone, Debug, Serialize)]
pub struct WorkEntries {
  pub dictionary: Dictionary,
  pub entries: Vec<Entry>,
}

#[derive(Clone, Debug, Serialize)]
pub struct ParadigmSummary {
  pub id: i64,
  pub source: String,
  pub lemma: String,
  pub root: Option<String>,
  pub label: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Paradigm {
  pub id: i64,
  pub source: String,
  pub lemma: String,
  pub root: Option<String>,
  pub label: Option<String>,
  /// `ParadigmTable[]` of `docs/api.md` (see `sans_dict::paradigm_layout`)
  pub tables: serde_json::Value,
}
