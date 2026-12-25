//! Sandhi between words (vidyut-sandhi): the rule table and phonetic split candidates.
//!
//! Joining words is done by the grammar instead ([`super::prakriya::join_words`]), which knows
//! more than the phonetic table (e.g. वाक् + ईशः → वागीशः).
//!
//! Splitting is purely phonetic: every way a chunk could have come from two words. It
//! over-generates on purpose; the API marks the parts that are words in the dictionaries.

use super::kosha::{self, PadaInfo};
use super::{Result, err, to_deva, to_slp1};
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::LazyLock;
use utoipa::ToSchema;
use vidyut_sandhi::{Kind, SplitsMap, Splitter};

const RULES_CSV: &str = include_str!("data/sandhi/rules.csv");

/// (first, second, result) in SLP1.
static RULES: LazyLock<Vec<(&'static str, &'static str, &'static str)>> = LazyLock::new(|| {
  RULES_CSV
    .lines()
    .skip(1)
    .filter_map(|l| {
      let mut it = l.splitn(3, ',');
      Some((it.next()?, it.next()?, it.next()?))
    })
    .collect()
});

/// Same as `Splitter::from_csv` (which only reads files): each result maps back to its pair, and a
/// result with a space also matches without it.
static SPLITTER: LazyLock<Splitter> = LazyLock::new(|| build_splitter(true));

/// Splitter for whole readings (cheda's Viterbi segmenter and the [`Lattice`]): drops the
/// space-removed `ay`/`Ay` forms of `e`/`E` + vowel (8.3.19 usually elides `y` with a space in
/// external sandhi), which otherwise split causative futures like `गमयिष्यति` into `गमे + इष्यति`
/// and `कृपयाविष्टम्` into `कृपे + आविष्टम्`. `O → Av` (`वागर्थाविव`) stays.
static CHEDA_SPLITTER: LazyLock<Splitter> = LazyLock::new(|| build_splitter(false));

fn build_splitter(join_ay: bool) -> Splitter {
  let mut map = SplitsMap::new();
  for &(first, second, result) in RULES.iter() {
    map.insert(result.to_string(), (first.to_string(), second.to_string()));
    let skip_joined = !join_ay
      && matches!(first, "e" | "E")
      && (result.starts_with("ay ") || result.starts_with("Ay "));
    if !skip_joined {
      let joined = result.replace(' ', "");
      if joined != result {
        map.insert(joined, (first.to_string(), second.to_string()));
      }
    }
  }
  Splitter::from_map(map)
}

/// The rule table in SLP1: (first, second, result).
pub(crate) fn rule_table() -> &'static [(&'static str, &'static str, &'static str)] {
  &RULES
}

/// The splitter over the embedded rule table for cheda.
pub(crate) fn cheda_splitter() -> &'static Splitter {
  &CHEDA_SPLITTER
}

#[derive(Serialize, ToSchema)]
pub struct SandhiRule {
  /// End of the first word.
  pub first: String,
  /// Start of the second word.
  pub second: String,
  pub result: String,
}

/// The whole rule table (vowels, visarga, final m / n and stops), in Devanagari.
pub fn rules() -> Vec<SandhiRule> {
  RULES
    .iter()
    .map(|&(f, s, r)| SandhiRule {
      first: sound(f),
      second: sound(s),
      result: to_deva(r),
    })
    .collect()
}

/// A rule side in Devanagari: lone vowels as independent letters (अ, इ), consonants with virāma.
fn sound(slp1: &str) -> String {
  to_deva(slp1)
}

#[derive(Serialize, ToSchema, Clone)]
pub struct SplitCandidate {
  pub left: String,
  pub right: String,
}

/// A word-final `s` / `r` (how the table writes visarga) reads as visarga.
pub fn pada_final(slp1: &str) -> String {
  match slp1.strip_suffix(['s', 'r']) {
    Some(x) if !x.is_empty() => format!("{x}H"),
    _ => slp1.to_string(),
  }
}

/// Most chunks split at once (a śloka).
pub const MAX_CHUNKS: usize = 24;

/// The text's space-separated chunks in SLP1 (letters and avagraha only).
pub fn chunks(text: &str) -> Result<Vec<String>> {
  let chunks = passage_chunks(text)?;
  if chunks.len() > MAX_CHUNKS {
    return err("Enter at most 24 words (a verse) at a time");
  }
  Ok(chunks)
}

/// The same without a limit, for the passages of a longer text.
pub fn passage_chunks(text: &str) -> Result<Vec<String>> {
  let slp = to_slp1(text)?;
  let chunks: Vec<String> = slp
    .split_whitespace()
    .map(|c| {
      c.chars()
        .filter(|&c| c.is_ascii_alphabetic() || c == '\'')
        .collect::<String>()
    })
    .filter(|c| !c.is_empty())
    .collect();
  if chunks.is_empty() {
    return err("Enter a word or phrase");
  }
  Ok(chunks)
}

/// Dictionary key of a part: its letters (no avagraha).
pub fn word_key(slp1: &str) -> String {
  slp1.chars().filter(|c| c.is_ascii_alphabetic()).collect()
}

const VOWELS: &str = "aAiIuUfFxXeEoO";

fn is_vowel(c: char) -> bool {
  VOWELS.contains(c)
}

/// Every two-word split of a chunk that undoes a sandhi rule, in order of the split point.
pub fn two_word(chunk: &str, limit: usize) -> Vec<SplitCandidate> {
  let mut splits: Vec<SplitCandidate> = Vec::new();
  for i in 0..chunk.len() {
    for s in SPLITTER.split_at(chunk, i) {
      // One-letter parts (ऋ + आमोऽस्ति) are noise, never the intended reading.
      if s.kind() != Kind::Standard || !s.is_valid() || s.first().len() < 2 || s.second().len() < 2
      {
        continue;
      }
      let c = SplitCandidate {
        left: to_deva(&pada_final(s.first())),
        right: to_deva(s.second()),
      };
      if !splits
        .iter()
        .any(|x| x.left == c.left && x.right == c.right)
      {
        splits.push(c);
      }
    }
  }
  splits.truncate(limit);
  splits
}

const VOICELESS: &str = "kKcCwWtTpPSzs";

/// Two words can simply touch (no sandhi change) only if the first ends the way a word can
/// before that sound: a vowel before a consonant; visarga before k/p/sibilants; anusvāra before
/// a consonant; or one final consonant (no cluster) that agrees in voicing with the next sound.
fn plain_cut(f: &str, r: &str) -> bool {
  let mut tail = f.chars().rev();
  let (Some(a), Some(b)) = (tail.next(), r.chars().next()) else {
    return false;
  };
  let before = tail.next();
  let voiced_next = is_vowel(b) || !(VOICELESS.contains(b) || b == 'H');
  match a {
    a if is_vowel(a) => !is_vowel(b) && b != '\'',
    'H' => "kKpPSzs".contains(b),
    'M' => !is_vowel(b),
    _ if !before.is_some_and(is_vowel) => false,
    'k' | 'w' | 't' | 'p' => VOICELESS.contains(b),
    'g' | 'q' | 'd' | 'b' | 'r' => voiced_next,
    'N' | 'R' | 'n' | 'm' => true,
    _ => false,
  }
}

/// Ways the text can split at one place: the sound at `at` is where the words meet (a sandhi
/// rule produced it), or the words simply touch just before it. `(first word, rest)` in SLP1.
pub fn splits_at(chunk: &str, at: usize) -> Vec<(String, String)> {
  splits_by(&SPLITTER, chunk, at)
}

fn splits_by(splitter: &Splitter, chunk: &str, at: usize) -> Vec<(String, String)> {
  let mut out: Vec<(String, String)> = Vec::new();
  let mut push = |f: String, r: String| {
    if !out.contains(&(f.clone(), r.clone())) {
      out.push((f, r));
    }
  };
  if at >= chunk.len() || !chunk.is_char_boundary(at) {
    return out;
  }
  if at >= 1 {
    let (f, r) = chunk.split_at(at);
    if plain_cut(f, r) && word_key(f).len() >= 2 && !word_key(r).is_empty() {
      // Pada form of the first word: anusvāra is a final m; final r is visarga.
      let f = match f.strip_suffix('M') {
        Some(x) => format!("{x}m"),
        None => pada_final(f),
      };
      push(f, r.to_string());
    }
  }
  for s in splitter.split_at(chunk, at) {
    if s.kind() == Kind::Standard
      && s.is_valid()
      && word_key(s.first()).len() >= 2
      && !word_key(s.second()).is_empty()
    {
      push(pada_final(s.first()), s.second().to_string());
    }
  }
  out
}

/// A chunk's last word as it was before sandhi with the next chunk changed its final sound: ओ →
/// अः (रामो वनं), ं → म् (वनं गच्छति), a voiced stop → voiceless (वाग् देवी), र् → ः (पुनर् आगतः).
pub fn final_variants(word: &str) -> Vec<String> {
  let Some(last) = word.chars().last() else {
    return vec![];
  };
  let stem = &word[..word.len() - last.len_utf8()];
  if stem.is_empty() {
    return vec![];
  }
  match last {
    'o' => vec![format!("{stem}aH")],
    'M' => vec![format!("{stem}m")],
    'r' => vec![format!("{stem}H")],
    'g' => vec![format!("{stem}k")],
    'q' => vec![format!("{stem}w")],
    'd' => vec![format!("{stem}t")],
    'b' => vec![format!("{stem}p")],
    _ => vec![],
  }
}

/// The ways a chunk's last word can end, given the sound the next chunk starts with, each with an
/// extra cost: as written, with the final sound of [`final_variants`], and with one that sandhi
/// dropped or changed across the space (राम इच्छति, समवेता युयुत्सवः, तन् न).
fn finals(word: &str, next: Option<char>) -> Vec<(String, f32)> {
  let restored = final_variants(word);
  let mut out = Vec::new();
  // वनं is only a spelling of वनम्: one reading.
  if restored.is_empty() || !word.ends_with('M') {
    out.push((word.to_string(), 0.0));
  }
  out.extend(restored.into_iter().map(|w| (w, 0.0)));
  let (Some(next), Some(last)) = (next, word.chars().last()) else {
    return out;
  };
  let stem = &word[..word.len() - last.len_utf8()];
  if stem.is_empty() {
    return out;
  }
  let vowel = is_vowel(next);
  match last {
    // Two vowels would have joined, so something stood between them.
    'a' if vowel && next != 'a' => {
      out[0].1 = 0.3;
      out.extend([(format!("{stem}aH"), 0.0), (format!("{stem}e"), 0.2)]);
    }
    'A' if vowel => {
      out[0].1 = 0.3;
      out.extend([(format!("{stem}AH"), 0.0), (format!("{stem}E"), 0.2)]);
    }
    'A' if !VOICELESS.contains(next) => out.push((format!("{stem}AH"), 0.5)),
    'n' if "nm".contains(next) => out.push((format!("{stem}t"), 0.5)),
    'c' | 'j' | 'l' if next == last => out.push((format!("{stem}t"), 0.0)),
    'S' if "cC".contains(next) => out.push((format!("{stem}H"), 0.0)),
    's' if "tT".contains(next) => out.push((format!("{stem}H"), 0.0)),
    _ => {}
  }
  out
}

/// Longest chunk the optimizer segments (SLP1 letters); longer ones only get two-word splits.
const LATTICE_MAX_LEN: usize = 48;
/// Most remaining texts explored, as a guard: a chunk has one or two for each of its sounds (43 for
/// 39 letters), however many ways lead to them.
const LATTICE_MAX_NODES: usize = 600;

/// All the ways a chunk can be cut into words: from each remaining text, the possible
/// (first word, rest) splits. Built once per chunk; [`readings`] then scores paths through it.
pub struct Lattice {
  root: String,
  /// The sound the next chunk of the text starts with.
  next: Option<char>,
  edges: HashMap<String, Vec<(String, String)>>,
}

pub fn lattice(chunk: &str) -> Lattice {
  lattice_before(chunk, None)
}

/// The same for a chunk of a text, before one that starts with the sound `next`.
pub fn lattice_before(chunk: &str, next: Option<char>) -> Lattice {
  let mut edges: HashMap<String, Vec<(String, String)>> = HashMap::new();
  // Breadth first: were the guard to stop it, the early splits would all be there.
  let mut todo = VecDeque::from([chunk.to_string()]);
  while let Some(rest) = todo.pop_front() {
    if edges.contains_key(&rest) || edges.len() >= LATTICE_MAX_NODES {
      continue;
    }
    let mut out = Vec::new();
    if rest.len() <= LATTICE_MAX_LEN {
      for at in 1..rest.len() {
        for (first, second) in splits_by(&CHEDA_SPLITTER, &rest, at) {
          // Progress: the rest must get shorter, so paths end.
          if second.len() < rest.len() && word_key(&second).len() >= 2 {
            todo.push_back(second.clone());
            out.push((first, second));
          }
        }
      }
    }
    edges.insert(rest, out);
  }
  Lattice {
    root: chunk.to_string(),
    next,
    edges,
  }
}

impl Lattice {
  /// Every word that can appear in a reading (dictionary keys), for one lookup.
  pub fn words(&self) -> HashSet<String> {
    let mut w = HashSet::new();
    for (rest, out) in &self.edges {
      w.extend(finals(rest, self.next).iter().map(|(v, _)| word_key(v)));
      for (first, _) in out {
        w.insert(word_key(first));
      }
    }
    w
  }
}

/// Dictionary lookup for a key (SLP1 letters): a headword or inflected form in the site's
/// dictionaries. The splitter adds vidyut's kosha (every form the grammar generates) itself.
pub type InDictionary<'a> = &'a dyn Fn(&str) -> bool;

#[derive(Serialize, Deserialize, ToSchema, Clone, Debug)]
pub struct Part {
  pub text: String,
  /// A word: in the dictionaries or generated by the grammar (vidyut's kosha).
  pub known: bool,
  /// A headword or inflected form in the dictionaries.
  pub dictionary: bool,
  /// What the form can be (vidyut's kosha), likeliest first; empty when the grammar has no such
  /// form.
  pub analyses: Vec<PadaInfo>,
}

impl Part {
  pub fn new(slp1: &str, dict: InDictionary) -> Self {
    let k = word_key(slp1);
    let analyses = kosha::usual_analyses(&k);
    let dictionary = dict(&k);
    Part {
      text: to_deva(slp1),
      known: dictionary || !analyses.is_empty() || kosha::contains(&k),
      dictionary,
      analyses,
    }
  }
}

#[derive(Serialize, Deserialize, ToSchema, Clone, Debug)]
pub struct Reading {
  pub parts: Vec<Part>,
  /// `तथा✓ + एव✓` (✓ = known): the reading in one line.
  pub label: String,
  /// This is cheda's segmentation (vidyut's statistical segmenter).
  pub cheda: bool,
  /// Share of the chunk's readings (0–1, all together 1), by the optimizer's cost and cheda's vote:
  /// a rough ranking, not a probability. Never rises down the list.
  pub likelihood: f32,
  #[serde(skip)]
  cost: f32,
}

impl Reading {
  pub fn new(parts: Vec<Part>, cheda: bool) -> Self {
    let label = parts
      .iter()
      .map(|p| format!("{}{}", p.text, if p.known { "✓" } else { "" }))
      .collect::<Vec<_>>()
      .join(" + ");
    let cost = parts
      .iter()
      .map(|p| {
        let k = word_key(&to_slp1(&p.text).unwrap_or_default());
        word_cost(&k, p.dictionary, p.known)
      })
      .sum();
    Reading {
      parts,
      label,
      cheda,
      likelihood: 1.0,
      cost,
    }
  }

  fn words(&self) -> Vec<&str> {
    self.parts.iter().map(|p| p.text.as_str()).collect()
  }
}

/// Cost of one word: dictionary words are cheapest, other forms the grammar generates a little
/// dearer, very short words dearer still (one-syllable words match almost anywhere; but not the
/// common particles); unknown stretches are expensive. See [`word_cost`].
fn part_cost(slp1: &str, dict: InDictionary) -> f32 {
  let k = word_key(slp1);
  let dictionary = dict(&k);
  word_cost(&k, dictionary, dictionary || kosha::contains(&k))
}

/// The short words a text is full of: likelier than any other word, not matches by chance.
const PARTICLES: [&str; 5] = ["ca", "na", "vA", "hi", "tu"];

/// An unknown stretch up to this long can well be one word, a name or a compound (SLP1 letters).
const UNKNOWN_WORD_LEN: usize = 11;
const UNKNOWN_COST: f32 = 3.0;
/// Beyond that, each letter costs more than it does in known words (about 0.2: a word of five or six
/// letters for 1), so the longer the stretch, the likelier a reading that finds words in it. Not
/// much more, or two unknown stretches would come cheaper than one.
const UNKNOWN_LETTER_COST: f32 = 0.3;

fn word_cost(key: &str, dictionary: bool, known: bool) -> f32 {
  if PARTICLES.contains(&key) {
    return 0.8;
  }
  if !known {
    let over = key.len().saturating_sub(UNKNOWN_WORD_LEN);
    return UNKNOWN_COST + UNKNOWN_LETTER_COST * over as f32;
  }
  let base = if dictionary { 1.0 } else { 1.2 };
  let short = if key.len() <= 2 { 1.2 } else { 0.0 };
  base + short
}

/// What cheda's vote is worth in cost.
const CHEDA_BONUS: f32 = 1.0;

/// The same words up to the last one's final sound (समवेता, समवेताः).
fn same_but_final(a: &Reading, b: &Reading) -> bool {
  let (Some((x, a)), Some((y, b))) = (a.parts.split_last(), b.parts.split_last()) else {
    return false;
  };
  let key = |p: &Part| word_key(&to_slp1(&p.text).unwrap_or_default());
  let stem = |k: &str| k.trim_end_matches(['H', 'M', 'm']).to_string();
  let (x, y) = (stem(&key(x)), stem(&key(y)));
  let cut = |k: &str| k.trim_end_matches(is_vowel).to_string();
  a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.text == b.text) && cut(&x) == cut(&y)
}

/// Puts the readings in order, likeliest first, and sets their `likelihood`. cheda's vote is for the
/// words; it sees one chunk alone, so it has no say in how the next word changed the last sound.
fn rank(readings: Vec<Reading>) -> Vec<Reading> {
  let voted: Vec<bool> = match readings.iter().find(|r| r.cheda) {
    Some(cheda) => readings.iter().map(|r| same_but_final(r, cheda)).collect(),
    None => vec![false; readings.len()],
  };
  let mut ranked: Vec<(f32, Reading)> = readings
    .into_iter()
    .zip(voted)
    .map(|(r, voted)| {
      let vote = if voted { CHEDA_BONUS } else { 0.0 };
      (r.cost - vote, r)
    })
    .collect();
  ranked.sort_by(|a, b| a.0.total_cmp(&b.0));
  let best = ranked.first().map_or(0.0, |r| r.0);
  let total: f32 = ranked.iter().map(|(c, _)| (best - c).exp()).sum();
  ranked
    .into_iter()
    .map(|(c, r)| Reading {
      likelihood: ((best - c).exp() / total * 1000.0).round() / 1000.0,
      ..r
    })
    .collect()
}

/// A way to read a rest of the chunk as words.
#[derive(Clone)]
struct Path {
  cost: f32,
  /// How common its words are together ([`kosha::commonness`]).
  common: f32,
  words: Vec<String>,
}

impl Path {
  /// Cheapest first, then fewest words. Then the commonest: the vowels at a joint can be long or
  /// short (कृपय, कृपया + अविष्टम्, आविष्टम्) and the forms are often all words, which cost the same.
  fn better(&self, other: &Path) -> Ordering {
    // Sums of the same costs in another order differ in the last bits.
    let cost = |p: &Path| (p.cost * 1000.0).round();
    (cost(self).total_cmp(&cost(other)))
      .then(self.words.len().cmp(&other.words.len()))
      .then(other.common.total_cmp(&self.common))
  }
}

/// A search for the best readings of a chunk; each rest and each word is worked out once.
struct Search<'a> {
  lat: &'a Lattice,
  dict: InDictionary<'a>,
  /// Readings kept of each rest.
  k: usize,
  paths: HashMap<String, Vec<Path>>,
  /// Cost and commonness.
  words: HashMap<String, (f32, f32)>,
}

impl Search<'_> {
  fn word(&mut self, slp1: &str) -> (f32, f32) {
    let key = word_key(slp1);
    if let Some(&found) = self.words.get(&key) {
      return found;
    }
    let of = (part_cost(&key, self.dict), kosha::commonness(&key));
    self.words.insert(key, of);
    of
  }

  fn best(&mut self, rest: &str) -> Vec<Path> {
    if let Some(p) = self.paths.get(rest) {
      return p.clone();
    }
    let lat = self.lat;
    let mut paths: Vec<Path> = Vec::new();
    // Every rest runs to the chunk's end, so it can be the last word as is or with its final
    // sound restored (रामो → रामः before a space).
    for (w, extra) in finals(rest, lat.next) {
      let (cost, common) = self.word(&w);
      paths.push(Path {
        cost: cost + extra,
        common,
        words: vec![w],
      });
    }
    for (first, second) in lat.edges.get(rest).into_iter().flatten() {
      let (cost, common) = self.word(first);
      for tail in self.best(second) {
        paths.push(Path {
          cost: cost + tail.cost,
          common: common + tail.common,
          words: std::iter::once(first.clone()).chain(tail.words).collect(),
        });
      }
    }
    paths.sort_by(Path::better);
    let mut seen = HashSet::new();
    paths.retain(|p| seen.insert(p.words.join(" ")));
    paths.truncate(self.k);
    self.paths.insert(rest.to_string(), paths.clone());
    paths
  }
}

/// The `k` best ways to read a chunk as words (fewest unknown letters, then fewest parts, then the
/// commonest words).
pub fn readings(lat: &Lattice, dict: InDictionary, k: usize) -> Vec<Reading> {
  readings_of(lat, &lat.root, dict, k)
}

/// Same, for a rest of the chunk that is in the lattice (or a fresh one).
pub fn readings_of(lat: &Lattice, rest: &str, dict: InDictionary, k: usize) -> Vec<Reading> {
  let mut search = Search {
    lat,
    dict,
    k,
    paths: HashMap::new(),
    words: HashMap::new(),
  };
  search
    .best(rest)
    .into_iter()
    .map(|p| Reading {
      cost: p.cost,
      ..Reading::new(p.words.iter().map(|w| Part::new(w, dict)).collect(), false)
    })
    .collect()
}

/// Adds cheda's segmentation of the chunk to the optimizer's readings (or marks the same reading;
/// kept even past `k`) and ranks them all: cheda weighs how common words and their sequences are,
/// which the optimizer cannot, so its vote counts, but not against a much simpler reading. Each of
/// its words leads with the analysis cheda chose.
pub fn with_cheda(
  readings: Vec<Reading>,
  chunk: &str,
  dict: InDictionary,
  k: usize,
) -> Vec<Reading> {
  rank(dedupe(add_cheda(readings, chunk, dict, k)))
}

/// A word with its final sound as it is before a pause (विनयाद् → विनयात्, धर्मं → धर्मम्), to
/// tell readings apart that differ only in how sandhi left a final sound.
pub fn canonical(deva: &str) -> String {
  let k = word_key(&to_slp1(deva).unwrap_or_default());
  let Some(last) = k.chars().last() else {
    return k;
  };
  let stem = &k[..k.len() - 1];
  if stem.is_empty() {
    return k;
  }
  let to = match last {
    'g' => 'k',
    'q' => 'w',
    'd' => 't',
    'b' => 'p',
    'M' => 'm',
    'r' | 's' => 'H',
    c => c,
  };
  format!("{stem}{to}")
}

/// Drops readings that repeat an earlier one up to final sounds (keeping cheda's spelling, which
/// restores them).
fn dedupe(readings: Vec<Reading>) -> Vec<Reading> {
  let mut out: Vec<(Vec<String>, Reading)> = Vec::new();
  for r in readings {
    let key: Vec<String> = r.parts.iter().map(|p| canonical(&p.text)).collect();
    match out.iter_mut().find(|(k, _)| *k == key) {
      Some((_, kept)) if r.cheda && !kept.cheda => *kept = r,
      Some(_) => {}
      None => out.push((key, r)),
    }
  }
  out.into_iter().map(|(_, r)| r).collect()
}

fn add_cheda(
  mut readings: Vec<Reading>,
  chunk: &str,
  dict: InDictionary,
  k: usize,
) -> Vec<Reading> {
  // As written and with the final sound restored (रामो → रामः, but विष्णो stays): the
  // segmentation with fewer words wins, ties go to the text as written.
  let Some(words) = std::iter::once(chunk.to_string())
    .chain(final_variants(chunk))
    .filter_map(|c| kosha::segment(&c))
    .min_by_key(|w| w.len())
  else {
    return readings;
  };
  let parts: Vec<Part> = words
    .iter()
    .map(|w| {
      let mut p = Part::new(&pada_final(&w.text), dict);
      if let Some(chosen) = &w.pada {
        p.analyses.retain(|a| a != chosen);
        p.analyses.insert(0, chosen.clone());
      }
      p
    })
    .collect();
  let cheda = Reading::new(parts, true);
  match readings.iter().position(|r| r.words() == cheda.words()) {
    Some(i) => {
      readings[i] = Reading {
        cost: readings[i].cost,
        ..cheda
      }
    }
    None => {
      readings.truncate(k.saturating_sub(1));
      readings.push(cheda);
    }
  }
  readings
}

#[derive(Serialize, ToSchema, Clone)]
pub struct Varna {
  /// The sound in Devanagari (त्, अ, ः).
  pub text: String,
  /// Position to pass to the split-at API.
  pub at: usize,
}

#[derive(Serialize, ToSchema, Clone)]
pub struct Akshara {
  pub varnas: Vec<Varna>,
}

/// The chunk as syllables (akṣaras), each broken into its sounds (varṇas).
pub fn aksharas(chunk: &str) -> Vec<Akshara> {
  let mut out: Vec<Akshara> = Vec::new();
  let mut cur: Vec<Varna> = Vec::new();
  for (at, c) in chunk.char_indices() {
    let text = match c {
      '\'' => "ऽ".to_string(),
      c => to_deva(&c.to_string()),
    };
    let v = Varna { text, at };
    if is_vowel(c) {
      cur.push(v);
      out.push(Akshara {
        varnas: std::mem::take(&mut cur),
      });
    } else if matches!(c, 'H' | 'M' | '~' | '\'') && cur.is_empty() && !out.is_empty() {
      out.last_mut().expect("checked").varnas.push(v);
    } else {
      cur.push(v);
    }
  }
  if !cur.is_empty() {
    match out.last_mut() {
      Some(last) => last.varnas.extend(cur),
      None => out.push(Akshara { varnas: cur }),
    }
  }
  out
}

#[cfg(test)]
mod tests {
  use super::*;

  fn pairs(text: &str) -> Vec<String> {
    two_word(&chunks(text).unwrap()[0], 50)
      .iter()
      .map(|c| format!("{}+{}", c.left, c.right))
      .collect()
  }

  #[test]
  fn readings_differing_in_final_sounds_merge() {
    kosha::load();
    let c = &chunks("विनयाद्याति").unwrap()[0];
    let none = |_: &str| false;
    let rs = with_cheda(readings(&lattice(c), &none, 5), c, &none, 5);
    let labels: Vec<&str> = rs.iter().map(|r| r.label.as_str()).collect();
    assert!(labels.contains(&"विनयात्✓ + याति✓"), "{labels:?}");
    assert!(!labels.contains(&"विनयाद्✓ + याति✓"), "{labels:?}");
  }

  #[test]
  fn splits_and_rules() {
    assert!(pairs("तथैव").contains(&"तथा+एव".to_string()));
    assert!(pairs("रामोऽस्ति").contains(&"रामः+अस्ति".to_string()));
    assert!(rules().len() > 1000);
  }

  #[test]
  fn optimizer_reads_known_words() {
    let known: HashSet<&str> = ["taTA", "eva", "Darma", "kzetre", "kuru", "rAmaH", "asti"]
      .into_iter()
      .collect();
    let is_known = |k: &str| known.contains(k);
    let read = |t: &str| {
      let c = chunks(t).unwrap().remove(0);
      readings(&lattice(&c), &is_known, 3)[0]
        .parts
        .iter()
        .map(|p| p.text.clone())
        .collect::<Vec<_>>()
        .join(" + ")
    };
    assert_eq!(read("तथैव"), "तथा + एव");
    // The kosha knows the compound as one word.
    assert!(["धर्मक्षेत्रे", "धर्म + क्षेत्रे"].contains(&read("धर्मक्षेत्रे").as_str()));
    assert_eq!(read("रामोऽस्ति"), "रामः + अस्ति");
    assert_eq!(read("रामो"), "रामः");
    let syl = aksharas(&chunks("रामः").unwrap()[0]);
    let s: Vec<String> = syl
      .iter()
      .map(|s| s.varnas.iter().map(|v| v.text.clone()).collect::<String>())
      .collect();
    assert_eq!(s, vec!["र्आ", "म्अः"]);
  }

  #[test]
  fn kosha_reads_inflected_forms() {
    let is_known = |_: &str| false;
    let c = chunks("दत्तोद्भवनम्").unwrap().remove(0);
    let r = with_cheda(readings(&lattice(&c), &is_known, 5), &c, &is_known, 5);
    let labels: Vec<&str> = r.iter().map(|r| r.label.as_str()).collect();
    assert!(r.iter().any(|r| r.cheda), "{labels:?}");
    assert_eq!(r[0].parts.last().unwrap().text, "उद्भवनम्", "{labels:?}");
    assert!(
      r[0]
        .parts
        .last()
        .unwrap()
        .analyses
        .iter()
        .any(|a| a.lemma == "उद्भवन")
    );
  }

  #[test]
  fn verbs_with_an_upasarga_the_kosha_does_not_list() {
    let none = |_: &str| false;
    let first = |text: &str| {
      let c = &chunks(text).unwrap()[0];
      with_cheda(readings(&lattice(c), &none, 5), c, &none, 5).remove(0)
    };
    for (word, lemma) in [
      ("अनुशोचन्ति", "अनु + शुच्"),
      ("अन्वशोचः", "अनु + शुच्"),
      ("समुपैति", "सम् + उप + इ"),
    ] {
      let r = first(word);
      assert_eq!(r.label, format!("{word}✓"));
      let a = &r.parts[0].analyses[0];
      assert_eq!(a.lemma, lemma, "{word}");
      assert!(a.word.is_some());
    }
    assert_eq!(first("नानुशोचन्ति").label, "न✓ + अनुशोचन्ति✓");
    // च is च, not a root noun of चि.
    assert!(first("च").parts[0].analyses.iter().all(|a| a.krt.is_none()));
  }

  #[test]
  fn finals_dropped_before_the_next_word_come_back() {
    let none = |_: &str| false;
    let read = |text: &str| {
      let c = chunks(text).unwrap();
      let rs = readings(&lattice_before(&c[0], c[1].chars().next()), &none, 5);
      let rs = with_cheda(rs, &c[0], &none, 5);
      rs.into_iter()
        .filter(|r| r.parts.len() == 1)
        .map(|r| r.parts[0].text.clone())
        .collect::<Vec<_>>()
    };
    assert_eq!(read("समवेता युयुत्सवः")[..2], ["समवेता", "समवेताः"]);
    assert_eq!(read("पृथिव्या इव")[0], "पृथिव्याः");
    assert_eq!(read("राम इच्छति")[0], "रामः");
    assert!(read("वन इह").contains(&"वने".to_string()));
    // Nothing to restore.
    assert_eq!(read("विद्या ददाति")[0], "विद्या");
    assert_eq!(read("सीता पश्यति"), ["सीता"]);
  }

  /// The five best readings of a chunk, by the grammar alone.
  fn best(text: &str) -> Vec<Reading> {
    let none = |_: &str| false;
    let c = &chunks(text).unwrap()[0];
    with_cheda(readings(&lattice(c), &none, 5), c, &none, 5)
  }

  fn words(r: &Reading) -> String {
    r.words().join(" ")
  }

  #[test]
  fn long_fusions_come_apart() {
    // Gītā 2.1: कृपया + आविष्टम् + a compound no work lists.
    let whole = "कृपयाविष्टमश्रुपूर्णाकुलेक्षणम्";
    let rs = best(whole);
    let labels: Vec<&str> = rs.iter().map(|r| r.label.as_str()).collect();
    for r in &rs[..4] {
      assert!(words(r).starts_with("कृपया आविष्टम् अश्रुपूर्ण"), "{labels:?}");
      assert!(r.parts.iter().all(|p| p.known), "{labels:?}");
    }
    let unsplit = rs.iter().find(|r| r.parts.len() == 1).unwrap();
    assert!(
      unsplit.cheda && unsplit.likelihood < rs[3].likelihood / 2.0,
      "{labels:?}"
    );

    // Also were the compound one unknown stretch, and with cheda's vote for the chunk as it is.
    let unknown = |w: &str| word_cost(&word_key(&to_slp1(w).unwrap()), false, false);
    let known = word_cost("kfpayA", false, true) + word_cost("Avizwam", false, true);
    assert!(known + unknown("अश्रुपूर्णाकुलेक्षणम्") < unknown(whole) - CHEDA_BONUS);
  }

  #[test]
  fn joined_words_come_apart() {
    for (text, right) in [
      ("अशोच्यानन्वशोचस्त्वम्", "अशोच्यान् अन्वशोचः त्वम्"),
      ("गतासूनगतासूंश्च", "गतासून् अगतासून् च"),
      ("नानुशोचन्ति", "न अनुशोचन्ति"),
      ("वागर्थाविव", "वागर्थौ इव"),
      ("कश्मलमिदम्", "कश्मलम् इदम्"),
      ("कुतस्त्वा", "कुतः त्वा"),
      ("भूमावसपत्नमृद्धम्", "भूमौ असपत्नम् ऋद्धम्"),
      (
        "अनार्यजुष्टमस्वर्ग्यमकीर्तिकरमर्जुन",
        "अनार्यजुष्टम् अस्वर्ग्यम् अकीर्तिकरम् अर्जुन",
      ),
      (
        "ममापनुद्याद्यच्छोकमुच्छोषणमिन्द्रियाणाम्",
        "मम अपनुद्यात् यत् शोकम् उच्छोषणम् इन्द्रियाणाम्",
      ),
      (
        "अव्यक्तोऽयमचिन्त्योऽयमविकार्योऽयमुच्यते",
        "अव्यक्तः अयम् अचिन्त्यः अयम् अविकार्यः अयम् उच्यते",
      ),
    ] {
      let rs = best(text);
      assert_eq!(words(&rs[0]), right, "{text}");
    }
  }

  #[test]
  fn single_words_stay_whole() {
    for known in [
      "धर्मक्षेत्रे",
      "समुपस्थितम्",
      "दुर्योधनेन",
      "धृष्टद्युम्नेन",
      "पाञ्चजन्यम्",
      "तुङ्गभद्रायाः",
    ] {
      assert_eq!(best(known)[0].label, format!("{known}✓"));
    }
    // Names nobody lists, 8 to 14 letters: not cut into the short words found in them.
    for name in [
      "कुम्भघोणम्",
      "शृङ्गपुर्याम्",
      "मैक्समूलरः",
      "गोपालकृष्णन्",
      "चेन्नपट्टनम्",
      "विठ्ठलपन्तः",
      "झुञ्झुनूनगरे",
      "घृष्णेश्वरस्य",
    ] {
      assert_eq!(best(name)[0].label, name);
    }
    // Compounds of any length come apart only into their members.
    for (compound, members) in [
      ("देवदत्तशर्मा", "देवदत्त शर्मा"),
      ("पार्वतीपरमेश्वरौ", "पार्वती परमेश्वरौ"),
      ("मृत्युसंसारसागरात्", "मृत्यु संसारसागरात्"),
    ] {
      assert_eq!(words(&best(compound)[0]), members);
    }
  }

  #[test]
  fn unknown_stretches_cost_by_length() {
    let unknown = |n: usize| word_cost(&"k".repeat(n), false, false);
    let known = word_cost("kfpayA", false, true);
    // A name costs less than three words found in it, a long fusion more than seven.
    assert!(unknown(8) == unknown(UNKNOWN_WORD_LEN) && unknown(12) < 3.0 * known);
    assert!(unknown(31) > 7.0 * known);
    // Two unknown stretches never beat a known word and the rest.
    for n in 2 * UNKNOWN_WORD_LEN..=LATTICE_MAX_LEN {
      let halves = unknown(n / 2) + unknown(n - n / 2);
      assert!(known + unknown(n - 6) < halves, "{n}");
    }
  }

  #[test]
  fn long_chunks_are_quick() {
    kosha::load();
    for text in [
      "अनार्यजुष्टमस्वर्ग्यमकीर्तिकरमर्जुन",
      "ममापनुद्याद्यच्छोकमुच्छोषणमिन्द्रियाणाम्",
      "पूर्वाभिमुखमुपविश्यैकाग्रचित्तेनानेनैवोक्तम्",
      "तस्मात्सर्वप्रयत्नेनैवमेवोपदिश्यतेऽस्माभिः",
      "आगमापायिनोऽनित्यास्तांस्तितिक्षस्वभारतेत्युवाच",
    ] {
      let c = &chunks(text).unwrap()[0];
      assert!((35..=LATTICE_MAX_LEN).contains(&c.len()), "{}", c.len());
      let none = |_: &str| false;
      let t = std::time::Instant::now();
      let lat = lattice_before(c, Some('y'));
      let rs = with_cheda(readings(&lat, &none, 5), c, &none, 5);
      // Some 50 ms each without optimizations.
      assert!(t.elapsed().as_secs() < 2, "{text}: {:?}", t.elapsed());
      assert!(rs[0].parts.len() >= 4, "{}", rs[0].label);
      // Explored whole: the guard is far off.
      assert!(lat.edges.len() < 2 * c.len(), "{}", lat.edges.len());
    }
  }

  #[test]
  fn likelihoods_follow_the_order() {
    let none = |_: &str| false;
    let c = &chunks("विनयं").unwrap()[0];
    let rs = with_cheda(readings(&lattice(c), &none, 5), c, &none, 5);
    assert!(rs.len() > 1);
    assert!(rs.windows(2).all(|w| w[0].likelihood >= w[1].likelihood));
    assert!((rs.iter().map(|r| r.likelihood).sum::<f32>() - 1.0).abs() < 0.01);
    assert!(rs[0].likelihood > 0.5);
  }

  /// `e` / `ai` → अय् / आय् never joins two words in cheda (causative futures are not गमे + इष्यति),
  /// but `au` → आव् does (वागर्थाविव).
  #[test]
  fn cheda_keeps_causative_futures_whole() {
    let none = |_: &str| false;
    let cheda = |text: &str| {
      let c = &chunks(text).unwrap()[0];
      with_cheda(readings(&lattice(c), &none, 5), c, &none, 5)
        .into_iter()
        .find(|r| r.cheda)
        .unwrap()
        .label
    };
    for whole in [
      "गमयिष्यति",
      "दर्शयिष्यति",
      "मोक्षयिष्यति",
      "मोक्षयिष्यामि",
      "कारयिष्यति",
    ] {
      assert_eq!(cheda(whole), format!("{whole}✓"));
    }
    assert_eq!(cheda("वागर्थाविव"), "वाक्✓ + अर्थौ✓ + इव✓");
    // The splitter for the sandhi page still knows both.
    assert!(pairs("वागर्थाविव").contains(&"वागर्थौ+इव".to_string()));
  }

  #[test]
  fn kosha_has_the_forms_of_our_fork() {
    for word in [
      "दधिभ्याम्",
      "दध्नाम्",
      "सुमहान्",
      "सुमहान्तौ",
      "आशीः",
      "आशीर्भिः",
      "राजश्रीः",
      "राजश्रियौ",
      "सुधियौ",
      "स्वयम्भुवौ",
    ] {
      let k = word_key(&to_slp1(word).unwrap());
      assert!(kosha::contains(&k), "{word}");
      assert!(!kosha::analyses(&k).is_empty(), "{word}");
    }
    for bogus in ["दधभ्याम्", "भवतुः", "राजश्र्यौ", "स्वयम्भ्वौ"]
    {
      let k = word_key(&to_slp1(bogus).unwrap());
      assert!(!kosha::contains(&k), "{bogus}");
    }
  }
}
