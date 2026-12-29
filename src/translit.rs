//! Transliteration + search-key normalization.
//!
//! - **SLP1** (one ASCII char per phoneme, case-sensitive) is the canonical
//!   search key. Conversions go through `vidyut-lipi`.
//! - **Loose key**: lowercase ASCII fold of SLP1 that forgives vowel length,
//!   aspiration spelled as `h`, retroflex/dental, sibilants, nasals, ṛ/ḷ,
//!   visarga and doubled consonants. Used for trigram "did you mean".
//! - Query interpretation: Devanagari → SLP1; IAST (diacritics) → SLP1; plain
//!   ASCII is read as lipilekhika "Normal", Harvard-Kyoto, ITRANS and SLP1.
//! - **Spellings**: works write one word in several ways (संचार / सञ्चार, धर्म /
//!   धर्म्म). [`canon_key`] maps them to one key, [`spellings`] lists them for a
//!   lookup, [`near_spellings`] adds looser pairs (तत्त्व / तत्व).

use std::cell::RefCell;
use unicode_normalization::UnicodeNormalization;
use vidyut_lipi::{Lipika, Scheme};

thread_local! {
  static LIPIKA: RefCell<Lipika> = RefCell::new(Lipika::new());
}

pub fn convert(text: &str, from: Scheme, to: Scheme) -> String {
  LIPIKA.with(|l| l.borrow_mut().transliterate(text, from, to))
}

pub fn nfc(s: &str) -> String {
  s.nfc().collect()
}

pub fn has_devanagari(s: &str) -> bool {
  s.chars().any(|c| ('\u{0900}'..='\u{097F}').contains(&c))
}

const IAST_MARKS: &str = "āīūṛṝḷḹṃḥṅñṭḍṇśṣĀĪŪṚṜḶṂḤṄÑṬḌṆŚṢṁṀ\u{310}";

pub fn has_iast(s: &str) -> bool {
  s.chars().any(|c| IAST_MARKS.contains(c))
}

/// Keep only SLP1 phoneme letters (drops spaces, punctuation, accents,
/// avagraha, digits, candrabindu).
pub fn clean_slp1(s: &str) -> String {
  s.chars().filter(|c| c.is_ascii_alphabetic()).collect()
}

/// Devanagari (or mixed) text → cleaned SLP1 key.
pub fn deva_key(deva: &str) -> String {
  clean_slp1(&convert(&nfc(deva), Scheme::Devanagari, Scheme::Slp1))
}

pub fn slp1_to_deva(slp1: &str) -> String {
  convert(slp1, Scheme::Slp1, Scheme::Devanagari)
}

pub fn iast_key(iast: &str) -> String {
  // ṁ (ISO 15919) and m̐ are anusvāra too; vidyut-lipi knows only ṃ.
  let iast = nfc(&iast.to_lowercase())
    .replace('ṁ', "ṃ")
    .replace("m\u{310}", "ṃ");
  clean_slp1(&convert(&iast, Scheme::Iast, Scheme::Slp1))
}

pub fn hk_key(hk: &str) -> String {
  clean_slp1(&convert(hk, Scheme::HarvardKyoto, Scheme::Slp1))
}

/// Loose fold of an SLP1 key (see module docs). Output is lowercase ASCII.
pub fn loose_key(slp1: &str) -> String {
  let mut out = String::with_capacity(slp1.len() + 4);
  for c in slp1.chars() {
    let rep: &str = match c {
      'A' => "a",
      'I' => "i",
      'U' => "u",
      'E' => "e",
      'O' => "o",
      // ṛ is commonly typed `ri` (krishna, rishi)
      'f' | 'F' => "ri",
      'x' | 'X' => "l",
      'K' => "kh",
      'G' => "gh",
      'C' => "ch",
      'J' => "jh",
      'w' => "t",
      'W' => "th",
      'q' => "d",
      'Q' => "dh",
      'T' => "th",
      'D' => "dh",
      'P' => "ph",
      'B' => "bh",
      'N' | 'Y' | 'R' | 'M' | 'm' => "n",
      'S' | 'z' => "s",
      'H' | '~' | '\'' => "",
      'L' => "l",
      'V' | 'Z' => "",
      c if c.is_ascii_lowercase() => {
        out.push(c);
        continue;
      }
      _ => "",
    };
    out.push_str(rep);
  }
  // Collapse doubled letters (tattva/tatva, archaic सर्व्व).
  let mut collapsed = String::with_capacity(out.len());
  let mut prev = '\0';
  for c in out.chars() {
    if c != prev {
      collapsed.push(c);
    }
    prev = c;
  }
  collapsed
}

fn push_unique(v: &mut Vec<String>, s: String) {
  if !s.is_empty() && !v.contains(&s) {
    v.push(s);
  }
}

/// lipilekhika "Normal" (the user's typing scheme) → SLP1.
pub fn normal_key(ascii: &str) -> String {
  let deva = lipilekhika::transliterate(
    ascii,
    lipilekhika::Script::Normal,
    lipilekhika::Script::Devanagari,
    None,
  );
  deva_key(&deva)
}

/// All SLP1 interpretations of a user query, most likely first, and after them
/// the same with loosely typed nasals put right ([`typed_nasals`]).
pub fn query_keys(q: &str) -> Vec<String> {
  let mut keys = read_query(q);
  for i in 0..keys.len() {
    for fixed in typed_nasals(&keys[i]) {
      push_unique(&mut keys, fixed);
    }
  }
  keys
}

/// Devanagari query → keys. ꣳ is anusvāra and so is ँ (सँस्कार), except in an
/// upadeśa, where ँ marks a vowel that is dropped (एधँ, दृशिँर्): both readings
/// are kept, the likelier first.
fn deva_query(q: &str) -> Vec<String> {
  let q = q.replace('\u{A8F3}', "ं");
  let mut keys = Vec::new();
  let marked = deva_key(&q);
  let read = deva_key(&q.replace('ँ', "ं"));
  if q.trim_end_matches(['र', 'ष', '्']).ends_with('ँ') {
    push_unique(&mut keys, marked);
    push_unique(&mut keys, read);
  } else {
    push_unique(&mut keys, read);
    push_unique(&mut keys, marked);
  }
  keys
}

fn read_query(q: &str) -> Vec<String> {
  let q = nfc(q.trim());
  let mut keys = Vec::new();
  if q.is_empty() {
    return keys;
  }
  if has_devanagari(&q) {
    return deva_query(&q);
  }
  if has_iast(&q) {
    push_unique(&mut keys, iast_key(&q));
    return keys;
  }
  let lower_only = !q.chars().any(|c| c.is_ascii_uppercase());
  push_unique(&mut keys, normal_key(&q));
  push_unique(&mut keys, hk_key(&q));
  push_unique(
    &mut keys,
    clean_slp1(&convert(&q, Scheme::Itrans, Scheme::Slp1)),
  );
  // Raw SLP1 only when it uses SLP1-specific capitals (aBi, kfzRa).
  if !lower_only {
    push_unique(&mut keys, clean_slp1(&q));
  } else {
    // All-lowercase input is also valid SLP1 (no long vowels / aspirates).
    push_unique(&mut keys, clean_slp1(&q));
  }
  keys
}

/// Headword-ending variants used as a fallback (Apte lists nominals declined:
/// ज्ञानम् vs MW ज्ञान; visarga/stem variants; पुनर् → पुनः). They come from the
/// key's canonical spelling: look them up through [`spellings`].
pub fn ending_variants(key: &str) -> Vec<String> {
  let key = canon_key(key);
  let mut v = Vec::new();
  if let Some(stem) = key.strip_suffix('m').or_else(|| key.strip_suffix('H')) {
    push_unique(&mut v, stem.to_string());
  }
  if let Some(stem) = key.strip_suffix(['r', 's'])
    && stem.bytes().last().is_some_and(is_vowel)
  {
    push_unique(&mut v, format!("{stem}H"));
  }
  if key.ends_with('a') || key.ends_with('A') || key.ends_with('i') || key.ends_with('u') {
    push_unique(&mut v, format!("{key}m"));
    push_unique(&mut v, format!("{key}H"));
  }
  v
}

/// `-r` and `-s` stems for a final visarga (पुनः → पुनर्, मनः → मनस्). Used only
/// when neither the inflection tables nor the kosha read the word (e.g. `forms=0`),
/// so ordinary `-a` nominatives like कः or आयः do not pull in कस् / आयस्.
pub fn visarga_stems(key: &str) -> Vec<String> {
  let key = canon_key(key);
  match key.strip_suffix('H') {
    Some(stem) if !stem.is_empty() => vec![format!("{stem}r"), format!("{stem}s")],
    _ => Vec::new(),
  }
}

/// Lookup keys for a Dhātupāṭha root: the clean root (`mfd`), the upadeśa
/// (`mrada` from म्रदँ) and the root with an added `a` when it ends in a
/// consonant (works cite म्रद for म्रद्).
pub fn root_variants(root: &str, upadesha: &str) -> Vec<String> {
  let mut v = Vec::new();
  push_unique(&mut v, root.to_string());
  push_unique(&mut v, upadesha.to_string());
  if root.bytes().last().is_some_and(|c| !is_vowel(c)) {
    push_unique(&mut v, format!("{root}a"));
  }
  v
}

// ---- Spelling variants --------------------------------------------------------------------------

fn is_vowel(c: u8) -> bool {
  b"aAiIuUfFxXeEoO".contains(&c)
}

fn is_sibilant(c: u8) -> bool {
  matches!(c, b'S' | b'z' | b's')
}

/// The nasal of a stop's class.
fn nasal_of_stop(c: u8) -> Option<u8> {
  match c {
    b'k' | b'K' | b'g' | b'G' => Some(b'N'),
    b'c' | b'C' | b'j' | b'J' => Some(b'Y'),
    b'w' | b'W' | b'q' | b'Q' => Some(b'R'),
    b't' | b'T' | b'd' | b'D' => Some(b'n'),
    b'p' | b'P' | b'b' | b'B' => Some(b'm'),
    _ => None,
  }
}

/// The stops of a nasal's class (and the nasal itself): what an anusvāra written for it stands before.
fn class_of_nasal(n: u8) -> &'static str {
  match n {
    b'N' => "kKgGN",
    b'Y' => "cCjJY",
    b'R' => "wWqQR",
    b'n' => "tTdDn",
    b'm' => "pPbBm",
    _ => "",
  }
}

/// (unaspirated, aspirated) stops.
const ASPIRATES: [(u8, u8); 10] = [
  (b'k', b'K'),
  (b'g', b'G'),
  (b'c', b'C'),
  (b'j', b'J'),
  (b'w', b'W'),
  (b'q', b'Q'),
  (b't', b'T'),
  (b'd', b'D'),
  (b'p', b'P'),
  (b'b', b'B'),
];

/// What a consonant is doubled with after `r` (धर्म्म, अर्द्ध): itself, or its unaspirated stop. `r`
/// and `h` never double (8.4.46), a sibilant not before a vowel (8.4.49), and no headword has it
/// before a consonant either.
fn doubled_with(c: u8) -> Option<u8> {
  if let Some((plain, _)) = ASPIRATES.iter().find(|(_, a)| *a == c) {
    return Some(*plain);
  }
  b"kgcjwqtdpbNYRnmylv".contains(&c).then_some(c)
}

/// What is written in two ways at a [`Site`]. The order is that of [`expand`]: the first kinds are
/// the ones works differ in most.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
  /// संचार ↔ सञ्चार, संमान ↔ सम्मान (8.3.23, 8.4.58–59)
  Nasal,
  /// दुःसह ↔ दुस्सह (8.3.34, 8.3.36)
  Sibilant,
  /// परिच्छेद ↔ परिछेद (6.1.73–76)
  Chcha,
  /// धर्म ↔ धर्म्म, अर्ध ↔ अर्द्ध (8.4.46, 8.4.53, 8.4.65)
  Doubled,
  /// समम् ↔ समं (8.3.23)
  Final,
  /// तत्त्व ↔ तत्व, पत्त्र ↔ पत्र, उज्ज्वल ↔ उज्वल (8.4.47)
  NearDoubled,
  /// दुःस्थ ↔ दुस्थ (8.3.36, vārttika)
  NearVisarga,
  /// दुःख ↔ दुष्ख (8.3.41)
  NearZ,
  /// अग्निमीळे ↔ अग्निमीडे, प्रळय ↔ प्रलय
  NearL,
}

/// A place in a key with two spellings: the bytes `at..end` can be `usual` or `other` (a letter or
/// nothing).
#[derive(Clone, Copy, Debug)]
struct Site {
  kind: Kind,
  at: usize,
  end: usize,
  usual: Option<u8>,
  other: Option<u8>,
}

impl Site {
  /// The letter [`canon_key`] writes: anusvāra inside a word, nothing doubled, `H`, a final `m`.
  fn canon(&self) -> Option<u8> {
    match self.kind {
      Kind::Nasal | Kind::Chcha => self.other,
      _ => self.usual,
    }
  }
}

/// The key with a letter chosen at every site (sites in order, not overlapping).
fn render(k: &str, sites: &[Site], letter: impl Fn(usize, &Site) -> Option<u8>) -> String {
  let mut out = String::with_capacity(k.len() + sites.len());
  let mut from = 0;
  for (i, s) in sites.iter().enumerate() {
    out.push_str(&k[from..s.at]);
    out.extend(letter(i, s).map(char::from));
    from = s.end;
  }
  out.push_str(&k[from..]);
  out
}

/// The places of a key where works differ in spelling only, in order. `whole`: the key is a whole
/// word, so that its final `m` can be anusvāra; otherwise it is a prefix.
///
/// Read from the end, since what follows decides. A site next to a site would change what the other
/// is, so of odd runs (`annt`) only one letter counts: [`canon_key`] stays idempotent.
fn sites(key: &str, whole: bool) -> Vec<Site> {
  let k = key.as_bytes();
  let mut out = Vec::new();
  let mut i = k.len();
  if whole
    && let [.., v, b'm' | b'M'] = k
    && is_vowel(*v)
  {
    i -= 1;
    out.push(Site {
      kind: Kind::Final,
      at: i,
      end: i + 1,
      usual: Some(b'm'),
      other: Some(b'M'),
    });
  }
  // Where the letters before `i` that double `c` start, if they follow `r`.
  let doubling_after_r = |i: usize, c: u8, d: u8| {
    let run = k[..i].iter().rev().take_while(|&&x| x == c || x == d);
    let start = i - run.count();
    (start > 0 && k[start - 1] == b'r').then_some(start)
  };
  // The letter after `i`, unless it is a site.
  let mut next: Option<u8> = None;
  while i > 0 {
    i -= 1;
    let c = k[i];
    let nasal = next
      .filter(|_| i > 0 && is_vowel(k[i - 1]))
      .and_then(|n| nasal_of_stop(n).or(b"NYRnm".contains(&n).then_some(n)));
    let site = if let Some(n) = nasal.filter(|&n| c == n || c == b'M') {
      Some(Site {
        kind: Kind::Nasal,
        at: i,
        end: i + 1,
        usual: Some(n),
        other: Some(b'M'),
      })
    } else if let Some(d) = doubled_with(c)
      && let Some(at) = doubling_after_r(i, c, d)
    {
      Some(Site {
        kind: Kind::Doubled,
        at,
        end: i,
        usual: None,
        other: Some(d),
      })
    } else if c == b'C' {
      let at = i - usize::from(i > 0 && k[i - 1] == b'c');
      (at > 0 && is_vowel(k[at - 1])).then_some(Site {
        kind: Kind::Chcha,
        at,
        end: i,
        usual: Some(b'c'),
        other: None,
      })
    } else if is_sibilant(c) && i >= 2 && (k[i - 1] == b'H' || k[i - 1] == c) && is_vowel(k[i - 2])
    {
      Some(Site {
        kind: Kind::Sibilant,
        at: i - 1,
        end: i,
        usual: Some(b'H'),
        other: Some(c),
      })
    } else {
      None
    };
    next = match site {
      Some(s) => {
        i = s.at;
        out.push(s);
        None
      }
      None => Some(c),
    };
  }
  out.reverse();
  out
}

/// One key for all spellings of a word: anusvāra for a nasal before a stop or nasal, no doubling
/// after `r` (runs of any length go), visarga before a sibilant, single `C` after a vowel, final
/// `m`. For comparing and grouping keys; look words up with [`spellings`].
pub fn canon_key(key: &str) -> String {
  render(key, &sites(key, true), |_, s| s.canon())
}

/// The key itself, then the other ways to write it at these sites, the usual letters first. More
/// than `cap` (a long compound): only those that write all sites of a kind alike, as a work does,
/// or whose first nasal alone is anusvāra (MW's संकल्प… with ङ्क further in the word).
fn expand(key: &str, sites: &[Site], cap: usize) -> Vec<String> {
  let mut out = vec![key.to_string()];
  if sites.is_empty() {
    return out;
  }
  // Sites as bits, in the order of their kinds: nasals vary first.
  let mut order: Vec<usize> = (0..sites.len()).collect();
  order.sort_by_key(|&i| sites[i].kind);
  if sites.len() < usize::BITS as usize && 1 << sites.len() <= cap {
    let mut bit = vec![0; sites.len()];
    for (b, &i) in order.iter().enumerate() {
      bit[i] = b;
    }
    for mask in 0..1usize << sites.len() {
      let v = render(key, sites, |i, s| {
        if mask >> bit[i] & 1 == 1 {
          s.other
        } else {
          s.usual
        }
      });
      if v != key {
        out.push(v);
      }
    }
  } else {
    let mut kinds: Vec<Kind> = order.iter().map(|&i| sites[i].kind).collect();
    kinds.dedup();
    let first_nasal = order.first().filter(|&&i| sites[i].kind == Kind::Nasal);
    for mask in 0..1usize << kinds.len() {
      let other = |s: &Site| {
        let bit = kinds.iter().position(|k| *k == s.kind);
        bit.is_some_and(|b| mask >> b & 1 == 1)
      };
      let style = |only: Option<&usize>| {
        render(key, sites, |i, s| {
          if other(s) || only == Some(&i) {
            s.other
          } else {
            s.usual
          }
        })
      };
      push_unique(&mut out, style(None));
      if first_nasal.is_some() && mask & 1 == 0 {
        push_unique(&mut out, style(first_nasal));
      }
    }
  }
  // An odd run (rttt) is not among the spellings: it is one more.
  out.truncate(cap);
  out
}

/// Most spellings [`spellings`] gives for one key.
pub const MAX_SPELLINGS: usize = 64;

/// The ways works write a word (SLP1 key), the key itself first: they differ in spelling only, by
/// rules that hold for every word ([`canon_key`] is the same for all).
pub fn spellings(key: &str) -> Vec<String> {
  expand(key, &sites(key, true), MAX_SPELLINGS)
}

/// A key as the inflection tables end it: they write a final `m`, never anusvāra.
fn final_m(key: &str) -> String {
  match key.strip_suffix('M') {
    Some(x) if x.bytes().last().is_some_and(is_vowel) => format!("{x}m"),
    _ => key.to_string(),
  }
}

/// [`spellings`] for `paradigm_forms`, which has no final anusvāra.
pub fn form_spellings(form: &str) -> Vec<String> {
  let form = final_m(form);
  expand(&form, &sites(&form, false), MAX_SPELLINGS)
}

/// [`spellings`] for forms generated by a grammar (vidyut's kosha): a final `m`, and no doubling
/// after `r` unless the form has it.
pub fn grammar_spellings(form: &str) -> Vec<String> {
  let form = final_m(form);
  let mut sites = sites(&form, false);
  sites.retain(|s| s.kind != Kind::Doubled || s.at < s.end);
  expand(&form, &sites, MAX_SPELLINGS)
}

/// The nasal spellings only (संचार, सञ्चार; final म् / ं), at most 8: for lookups of thousands of
/// words at once.
pub fn nasal_spellings(key: &str) -> Vec<String> {
  let mut sites = sites(key, true);
  sites.retain(|s| matches!(s.kind, Kind::Nasal | Kind::Final));
  expand(key, &sites, 8)
}

/// Most spellings [`near_spellings`] gives for one key.
const MAX_NEAR_SPELLINGS: usize = 32;

/// The places of a key where works differ in ways that are not mere spelling, in order.
fn near_sites(key: &str) -> Vec<Site> {
  let k = key.as_bytes();
  let at = |i: usize| k.get(i).copied().unwrap_or(0);
  let voiceless = |c: u8| b"kKcCwWtTpP".contains(&c);
  let mut out = Vec::new();
  let mut push = |kind, at, end, usual, other| {
    out.push(Site {
      kind,
      at,
      end,
      usual,
      other,
    });
  };
  for i in 0..k.len() {
    let c = k[i];
    // The other kinds come after a vowel.
    let Some(v) = i.checked_sub(1).map(at).filter(|&v| is_vowel(v)) else {
      if c == b'L' {
        push(Kind::NearL, i, i + 1, Some(b'q'), Some(b'l'));
      }
      continue;
    };
    match c {
      b'L' => push(Kind::NearL, i, i + 1, Some(b'q'), Some(b'l')),
      b'q' if is_vowel(at(i + 1)) => push(Kind::NearL, i, i + 1, Some(b'q'), Some(b'L')),
      b't' | b'j' => {
        let double = at(i + 1) == c;
        let glide = at(i + 1 + usize::from(double));
        if glide == b'v' || (c == b't' && glide == b'r') {
          push(Kind::NearDoubled, i, i + usize::from(double), Some(c), None);
        }
      }
      b'H' if is_sibilant(at(i + 1)) && voiceless(at(i + 2)) => {
        push(Kind::NearVisarga, i, i + 1, Some(b'H'), None);
      }
      b'H' | b'z' if b"iu".contains(&v) && b"kKpP".contains(&at(i + 1)) => {
        push(Kind::NearZ, i, i + 1, Some(b'H'), Some(b'z'));
      }
      b'S' | b'z' | b's' if b"aiu".contains(&v) && voiceless(at(i + 1)) => {
        push(Kind::NearVisarga, i, i, Some(b'H'), None);
      }
      _ => {}
    }
  }
  out
}

/// Pairs that are often, not always, one word: तत्त्व / तत्व, दुःस्थ / दुस्थ, दुःख / दुष्ख, ळ / ड or ल. In
/// all their [`spellings`], without those of the key itself.
pub fn near_spellings(key: &str) -> Vec<String> {
  let canon = canon_key(key);
  let mut near: Vec<String> = Vec::new();
  // दुस्स्थ shows its visarga only in the canonical spelling.
  let bases: &[&str] = if canon == key {
    &[key]
  } else {
    &[key, canon.as_str()]
  };
  for &base in bases {
    for v in expand(base, &near_sites(base), MAX_NEAR_SPELLINGS) {
      if canon_key(&v) != canon {
        push_unique(&mut near, v);
      }
    }
  }
  let mut out = near.clone();
  for v in &near {
    if out.len() >= MAX_NEAR_SPELLINGS {
      break;
    }
    for s in spellings(v) {
      push_unique(&mut out, s);
    }
  }
  out.truncate(MAX_NEAR_SPELLINGS);
  out
}

/// What a typed key is meant for when its nasals are not those Sanskrit has there: a nasal takes
/// the class of the stop after it and is anusvāra before a sibilant or `h` (shankara, panca, samhita;
/// 8.3.24, 8.4.58); सम् is सं at the start before a semivowel (samyoga), as सम्राज् is not inside a word
/// (रम्य, अम्ल).
fn typed_nasals(key: &str) -> Vec<String> {
  let fixed = map_before_next(key, |c, next| match (c, nasal_of_stop(next)) {
    (b'N' | b'Y' | b'R' | b'n' | b'm', Some(n)) => n,
    (b'n' | b'm', None) if is_sibilant(next) || next == b'h' => b'M',
    _ => c,
  });
  let sam = fixed
    .strip_prefix("sam")
    .filter(|rest| rest.starts_with(['y', 'r', 'l', 'v']))
    .map(|rest| format!("saM{rest}"));
  let mut out = Vec::new();
  if fixed != key {
    out.push(fixed);
  }
  out.extend(sam);
  out
}

/// The key with `letter(it, the next one or 0)` for every letter.
fn map_before_next(key: &str, letter: impl Fn(u8, u8) -> u8) -> String {
  let k = key.as_bytes();
  let next = |i: usize| k.get(i + 1).copied().unwrap_or(0);
  (key.char_indices())
    .map(|(i, c)| match u8::try_from(c) {
      Ok(b) if b.is_ascii() => char::from(letter(b, next(i))),
      _ => c,
    })
    .collect()
}

/// The key with `n` for every nasal before a stop, as the Dhātupāṭha teaches many roots (तुन्प,
/// ग्लुन्चु: 8.3.24 and 8.4.58 make it तुम्प, ग्लुञ्चु). `None` without such a nasal.
pub fn taught_nasals(key: &str) -> Option<String> {
  let taught = map_before_next(key, |c, next| match (c, nasal_of_stop(next)) {
    (b'M' | b'N' | b'Y' | b'R' | b'm', Some(_)) => b'n',
    _ => c,
  });
  (taught != key).then_some(taught)
}

/// The key with the nasal of the class for an anusvāra before a stop (अंक → अङ्क, पंच → पञ्च).
pub fn class_nasals(key: &str) -> String {
  map_before_next(key, |c, next| match (c, nasal_of_stop(next)) {
    (b'M', Some(n)) => n,
    _ => c,
  })
}

/// The other way round: anusvāra for a nasal before a stop of its class (अङ्क → अंक).
pub fn anusvaras(key: &str) -> String {
  map_before_next(key, |c, next| match nasal_of_stop(next) {
    Some(n) if n == c => b'M',
    _ => c,
  })
}

/// How a word with this nasal can also be written: anusvāra and a stop of its class (ङ → ंक, ंख, ंग,
/// ंघ). Empty for any other letter.
pub fn nasal_as_anusvara(nasal: u8) -> Vec<String> {
  class_of_nasal(nasal)
    .bytes()
    .filter(|&c| c != nasal)
    .map(|c| format!("M{}", char::from(c)))
    .collect()
}

/// Whether an SLP1 letter is a consonant (not a vowel, anusvāra or visarga).
pub fn is_consonant(c: u8) -> bool {
  c.is_ascii_alphabetic() && !is_vowel(c) && !matches!(c, b'M' | b'H')
}

/// Most spellings [`prefix_spellings`] gives.
const MAX_PREFIXES: usize = 8;

/// The ways the start of a word can be written, the typed prefix first. What follows is not typed
/// yet, so an anusvāra at the end can still become any nasal (सं → सङ्क…, सम्ब…), a nasal anusvāra, and
/// `r` + stop the doubling of an aspirate (अर्द् → अर्द्ध = अर्ध).
pub fn prefix_spellings(prefix: &str) -> Vec<String> {
  let mut ends: Vec<String> = Vec::new();
  for p in std::iter::once(prefix.to_string()).chain(typed_nasals(prefix)) {
    push_unique(&mut ends, p.clone());
    let Some(last) = p.bytes().last().filter(u8::is_ascii) else {
      continue;
    };
    let stem = &p[..p.len() - 1];
    let before = stem.bytes().last().unwrap_or(0);
    match last {
      b'M' if is_vowel(before) => {
        for n in ["N", "Y", "R", "n", "m"] {
          push_unique(&mut ends, format!("{stem}{n}"));
        }
      }
      b'N' | b'Y' | b'R' | b'n' | b'm' if is_vowel(before) => {
        push_unique(&mut ends, format!("{stem}M"));
      }
      _ if before == b'r' => {
        if let Some((_, aspirate)) = ASPIRATES.iter().find(|(plain, _)| *plain == last) {
          push_unique(&mut ends, format!("{stem}{}", char::from(*aspirate)));
        }
      }
      _ => {}
    }
  }
  let mut out: Vec<String> = Vec::new();
  let inner = ends
    .iter()
    .flat_map(|p| expand(p, &sites(p, false), MAX_PREFIXES));
  for p in ends.iter().cloned().chain(inner) {
    // धर्म्म… is among the words that start with धर्म.
    if !p.is_empty() && !out.iter().any(|o| p.starts_with(o.as_str())) {
      out.push(p);
    }
  }
  out.truncate(MAX_PREFIXES);
  out
}

/// The keys that start as [`prefix_spellings`] has it, as ranges (from, up to) to scan, the typed
/// prefix first. A nasal put for a typed final anusvāra (or the other way round) counts only where it
/// stands for it, before its class or at the end: सं finds सम्बन्ध and सम्, not समान.
pub fn prefix_ranges(prefix: &str) -> Vec<(String, String)> {
  // `~` sorts after every letter, `A` before every other.
  let starting = |p: &str| (p.to_string(), format!("{p}~"));
  let only = |p: &str| (p.to_string(), format!("{p}A"));
  let last = prefix.bytes().last().unwrap_or(0);
  let mut out = Vec::new();
  for (i, p) in prefix_spellings(prefix).iter().enumerate() {
    let end = p.bytes().last().unwrap_or(0);
    let class = match (last, end) {
      _ if i == 0 || end == last => "",
      (b'M', n) | (n, b'M') => class_of_nasal(n),
      _ => "",
    };
    if class.is_empty() {
      out.push(starting(p));
      continue;
    }
    if end == b'm' || (last == b'm' && end == b'M') {
      out.push(only(p));
    }
    out.extend(class.chars().map(|c| starting(&format!("{p}{c}"))));
  }
  out
}

/// Whether a key is written as only older works do: doubled after `r` (धर्म्म), or with a final
/// anusvāra (कमलं).
pub fn is_archaic(key: &str) -> bool {
  sites(key, true).iter().any(|s| match s.kind {
    Kind::Doubled => s.at < s.end,
    Kind::Final => key.ends_with('M'),
    _ => false,
  })
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn devanagari_keys() {
    assert_eq!(deva_key("अग्नि"), "agni");
    assert_eq!(deva_key("कृष्णः"), "kfzRaH");
    assert_eq!(deva_key("पलित-दर्शन"), "palitadarSana");
    assert_eq!(deva_key("ज्ञानम्"), "jYAnam");
  }

  #[test]
  fn loose() {
    assert_eq!(loose_key("kfzRaH"), "krisna");
    assert_eq!(loose_key("kfzRa"), loose_key(&query_keys("krishna")[0]));
    assert_eq!(loose_key("jYAnam"), "jnanan");
    assert_eq!(loose_key("tattva"), loose_key("tatva"));
    assert_eq!(loose_key("Siva"), loose_key("SivaH"));
    assert_eq!(loose_key("sarvva"), loose_key("sarva"));
  }

  #[test]
  fn queries() {
    assert_eq!(query_keys("अग्नि"), vec!["agni"]);
    assert_eq!(query_keys("kṛṣṇa"), vec!["kfzRa"]);
    assert!(
      query_keys("kRSNa").contains(&"kfzRa".to_string()),
      "{:?}",
      query_keys("kRSNa")
    );
    assert!(
      query_keys("kRShNa").contains(&"kfzRa".to_string()),
      "{:?}",
      query_keys("kRShNa")
    );
    assert!(
      query_keys("shiva").contains(&"Siva".to_string()),
      "{:?}",
      query_keys("shiva")
    );
    assert!(
      query_keys("dharma").contains(&"Darma".to_string()),
      "{:?}",
      query_keys("dharma")
    );
    assert!(query_keys("bhavati").contains(&"Bavati".to_string()));
    // jñ typed as "jn" is resolved by the loose key, not by exact SLP1.
    assert_eq!(loose_key(&query_keys("jnAna")[0]), loose_key("jYAna"));
  }

  #[test]
  fn query_nasals() {
    // ṁ, m̐, ँ and ꣳ are anusvāra.
    for q in [
      "saṁcāra",
      "saṃcāra",
      "sam\u{310}cāra",
      "SAṀCĀRA",
      "saMcAra",
      "संचार",
      "सꣳचार",
    ] {
      assert_eq!(query_keys(q)[0], "saMcAra", "{q}");
    }
    assert_eq!(query_keys("सꣳस्कार"), ["saMskAra"]);
    assert_eq!(query_keys("सँस्कार"), ["saMskAra", "saskAra"]);
    // … but in an upadeśa ँ marks a vowel that is dropped.
    assert_eq!(query_keys("एधँ"), ["eDa", "eDaM"]);
    assert_eq!(query_keys("दृशिँर्")[0], "dfSir");
    assert_eq!(deva_key("एधँ"), "eDa");

    // Loosely typed nasals: the right one comes after what was typed.
    for (q, key) in [
      ("shankara", "SaNkara"),
      ("panca", "paYca"),
      ("kantha", "kanTa"),
      ("samkalpa", "saNkalpa"),
      ("samyoga", "saMyoga"),
      ("samrakSaNa", "saMrakzaRa"),
      ("samvAda", "saMvAda"),
      ("samskAra", "saMskAra"),
      ("samhitA", "saMhitA"),
      ("samvancana", "saMvaYcana"),
      ("सन्गम", "saNgama"),
      ("saṃyoga", "saMyoga"),
    ] {
      let keys = query_keys(q);
      assert!(has(&keys, key), "{q}: {keys:?}");
    }
    assert_eq!(query_keys("samyoga")[0], "samyoga");
    // Not inside a word.
    for q in ["रम्य", "अम्ल", "साम्राज्य", "काम्य", "जन्म", "वाङ्मय"]
    {
      assert_eq!(query_keys(q), [deva_key(q)], "{q}");
    }
    assert_eq!(query_keys("सम्राज्"), ["samrAj", "saMrAj"]);
  }

  #[test]
  fn long_compounds_are_bounded() {
    // Eleven sites: 2048 spellings.
    let long = "saMkalpaDarmasaNkIrRasaMBinnAntaracCandaHsamarTam";
    let got = spellings(long);
    assert!(got.len() <= MAX_SPELLINGS, "{}", got.len());
    assert_eq!(got[0], long);
    assert_eq!(got, spellings(long), "the same on every call");
    assert!(has(&got, &canon_key(long)));
    for style in [
      // Nasals of the class (Apte's Hindi edition, Kaustubha)
      "saNkalpaDarmasaNkIrRasamBinnAntaracCandaHsamarTam",
      // the first anusvāra only (MW)
      "saMkalpaDarmasaNkIrRasamBinnAntaracCandaHsamarTam",
      // doubled after r (Vācaspatyam, Śabdasāgara), and final anusvāra (Kalpadruma)
      "saNkalpaDarmmasaNkIrRRasamBinnAntaracCandaHsamartTam",
      "saNkalpaDarmmasaNkIrRRasamBinnAntaracCandaHsamartTaM",
    ] {
      assert!(has(&got, style), "{style}");
      assert!(has(&spellings(style), &canon_key(long)), "{style}");
    }
    // Six sites are spelled out in full.
    let six = "saMcaraDarmaduHsahapariCedasaMDisUrya";
    assert_eq!(spellings(six).len(), MAX_SPELLINGS);
    assert!(spellings(&"saMkarmam".repeat(22)).len() <= MAX_SPELLINGS);
    assert!(near_spellings(&"satvaduHKanispfha".repeat(12)).len() <= MAX_NEAR_SPELLINGS);
    assert!(nasal_spellings(&"saMkarmam".repeat(6)).len() <= 8);
  }

  #[test]
  fn spellings_of_forms() {
    assert_eq!(form_spellings("samaM"), ["samam"]);
    assert_eq!(form_spellings("saMcAraM"), ["saMcAram", "saYcAram"]);
    assert_eq!(form_spellings("vArtA"), ["vArtA", "vArttA"]);
    // The kosha doubles nothing after r: only tried when the form has it.
    assert_eq!(grammar_spellings("DarmaM"), ["Darmam"]);
    assert_eq!(grammar_spellings("Darmmam"), ["Darmmam", "Darmam"]);
    assert_eq!(grammar_spellings("saYcAraH"), ["saYcAraH", "saMcAraH"]);
    // Nasals only, the rest as written.
    assert_eq!(nasal_spellings("DarmmaM"), ["DarmmaM", "Darmmam"]);
    assert_eq!(nasal_spellings("saMcAra"), ["saMcAra", "saYcAra"]);
    assert_eq!(nasal_spellings("duHsaha"), ["duHsaha"]);
  }

  #[test]
  fn near_pairs() {
    for (a, b) in [
      ("tattva", "tatva"),
      ("sattva", "satva"),
      ("pattra", "patra"),
      ("ujjvala", "ujvala"),
      ("duHsTa", "dusTa"),
      ("niHspfha", "nispfha"),
      ("duHKa", "duzKa"),
      ("nizkAma", "niHkAma"),
      ("agnimILe", "agnimIqe"),
    ] {
      assert!(has(&near_spellings(a), b), "{a}: {:?}", near_spellings(a));
      assert!(has(&near_spellings(b), a), "{b}: {:?}", near_spellings(b));
      assert!(!has(&spellings(a), b), "{a} {b}");
    }
    // ळ is ड or ल; it keeps its own canonical key.
    assert_eq!(near_spellings("praLaya"), ["praqaya", "pralaya"]);
    assert_eq!(canon_key("praLaya"), "praLaya");
    // In every spelling, but not the key's own.
    assert_eq!(near_spellings("tatvaM"), ["tattvaM", "tattvam"]);
    assert_eq!(near_spellings("dussTa"), ["dusTa"]);
    // Only after a vowel, and none where there is nothing of the kind.
    for k in ["mantra", "SAstra", "kartf", "saMcAra", "namaH", ""] {
      assert!(near_spellings(k).is_empty(), "{k}");
    }
  }

  #[test]
  fn prefixes() {
    assert_eq!(
      prefix_spellings("saM"),
      ["saM", "saN", "saY", "saR", "san", "sam"]
    );
    assert_eq!(prefix_spellings("saY"), ["saY", "saM"]);
    assert_eq!(prefix_spellings("saYcAr"), ["saYcAr", "saMcAr"]);
    // अर्द् → अर्ध; धर्म् has धर्म्म among its words.
    assert_eq!(prefix_spellings("ard"), ["ard", "arD"]);
    assert_eq!(prefix_spellings("arD"), ["arD", "ardD"]);
    assert_eq!(prefix_spellings("Darm"), ["Darm"]);
    assert_eq!(prefix_spellings("Darmm"), ["Darmm", "Darm"]);
    // Typed loosely.
    assert_eq!(prefix_spellings("Sank"), ["Sank", "SaNk", "SaMk"]);
    assert_eq!(prefix_spellings("samy"), ["samy", "saMy"]);
    assert_eq!(prefix_spellings("agn"), ["agn"]);
    assert!(prefix_spellings("").is_empty());
    assert_eq!(prefix_spellings("saMkaraMcaMpaMkaM").len(), MAX_PREFIXES);
  }

  #[test]
  fn ranges_of_prefixes() {
    let found = |typed: &str, word: &str| {
      let ranges = prefix_ranges(typed);
      ranges
        .iter()
        .any(|(lo, hi)| lo.as_str() <= word && word < hi.as_str())
    };
    for typed in ["saM", "saY", "ard", "Darmm", "agn", "a"] {
      let (lo, hi) = prefix_ranges(typed).swap_remove(0);
      assert_eq!((lo, hi), (typed.to_string(), format!("{typed}~")));
    }
    assert_eq!(prefix_ranges("agn").len(), 1);
    // Every spelling of a word that starts as typed.
    for (typed, words) in [
      (
        "saM",
        &[
          "saMyoga", "saMcAra", "saNgIta", "sambanDa", "sannyAsa", "sam",
        ][..],
      ),
      ("samaM", &["samaM", "samam", "samanta"]),
      ("kuM", &["kumBa", "kuNkuma", "kuYja", "kuRqa", "kunta"]),
      ("saY", &["saYcAra", "saMcAra"]),
      ("sam", &["saMpada", "saMBava", "saM", "samAna"]),
      ("san", &["saMtAna", "saMdeha", "sanAtana"]),
      ("saMbanD", &["sambanDa", "saMbanDa"]),
      ("ard", &["ardana", "arDa", "ardDa"]),
      ("Darmmak", &["Darmakzetra"]),
      ("Sank", &["SaNkara", "SaMkara"]),
      ("samy", &["saMyoga", "samyac"]),
    ] {
      for w in words {
        assert!(found(typed, w), "{typed} {w}");
      }
    }
    // The nasals only for the anusvāra typed.
    for (typed, word) in [
      ("saM", "samAna"),
      ("saM", "sanAtana"),
      ("saM", "samudra"),
      ("kaM", "kaRa"),
      ("saY", "saMyoga"),
      ("saY", "saMkara"),
      ("sam", "saMcAra"),
      ("sam", "saMyoga"),
      ("san", "saMcAra"),
      ("san", "saMpada"),
      ("samaM", "samamitra"),
      ("ard", "arGa"),
    ] {
      assert!(!found(typed, word), "{typed} {word}");
    }
  }

  #[test]
  fn archaic_spellings() {
    for k in ["Darmma", "ardDa", "kamalaM"] {
      assert!(is_archaic(k), "{k}");
    }
    for k in [
      "Darma", "arDa", "kamalam", "saMcAra", "saYcAra", "dussaha", "tattva", "",
    ] {
      assert!(!is_archaic(k), "{k}");
    }
  }

  #[test]
  fn taught() {
    for (key, taught) in [
      ("tumpa", "tunpa"),
      ("tuMpa", "tunpa"),
      ("gluYcu", "gluncu"),
      ("gluMcu", "gluncu"),
      ("aNka", "anka"),
    ] {
      assert_eq!(taught_nasals(key).as_deref(), Some(taught));
    }
    for key in ["gam", "vanda", "BU", "samaM", ""] {
      assert_eq!(taught_nasals(key), None, "{key}");
    }
  }

  #[test]
  fn endings() {
    let v = |k: &str| ending_variants(k);
    assert!(v("jYAnam").contains(&"jYAna".to_string()));
    assert!(v("jYAna").contains(&"jYAnam".to_string()));
    // A final anusvāra is a final m.
    assert_eq!(v("samaM"), v("samam"));
    assert_eq!(v("samaM"), ["sama"]);
    // पुनः → पुनर् / पुनस् only via visarga_stems; पुनर् → पुनः and मनस् → मनः stay in ending_variants.
    assert_eq!(v("punaH"), ["puna"]);
    assert_eq!(visarga_stems("punaH"), ["punar", "punas"]);
    assert_eq!(visarga_stems("kaH"), ["kar", "kas"]);
    assert!(visarga_stems("H").is_empty() && visarga_stems("sama").is_empty());
    assert_eq!(v("punar"), ["punaH"]);
    assert_eq!(v("manas"), ["manaH"]);
    // From the canonical spelling: looked up through `spellings`.
    assert_eq!(v("saYcAraH")[0], "saMcAra");
    assert!(spellings(&v("saMcAraH")[0]).contains(&"saYcAra".to_string()));
    assert!(v("H").is_empty() && v("s").is_empty() && v("").is_empty());
  }

  fn has(v: &[String], k: &str) -> bool {
    v.iter().any(|x| x == k)
  }

  /// Spellings of one word (issue #6) by rule.
  const SAME: &[&[&str]] = &[
    // final m
    &["samam", "samaM"],
    // anusvāra or the nasal of the stop's class
    &["saMcAra", "saYcAra"],
    &["saMkalpa", "saNkalpa"],
    &["kaMWa", "kaRWa"],
    &["saMDi", "sanDi"],
    &["saMbaMDa", "sambanDa", "saMbanDa", "sambaMDa"],
    &["aMga", "aNga"],
    // … or nasal
    &["saMnyAsa", "sannyAsa"],
    &["saMmAna", "sammAna"],
    &["vAMmaya", "vAmmaya"],
    // doubling after r
    &["Darma", "Darmma"],
    &["arDa", "ardDa"],
    &["sUrya", "sUryya"],
    &["mUrti", "mUrtti"],
    &["mUrCA", "mUrcCA"],
    &["mUrKa", "mUrkKa"],
    &["dIrGa", "dIrgGa"],
    &["garBa", "garbBa"],
    &["durga", "durgga"],
    &["pUrva", "pUrvva"],
    &["varRa", "varRRa"],
    &["UrDva", "UrdDva"],
    // visarga before a sibilant
    &["duHsaha", "dussaha"],
    &["niHSvAsa", "niSSvAsa"],
    &["niHzaRRa", "nizzaRRa", "niHzaMRa", "nizzaMRa"],
    &["niHsandeha", "nissandeha", "niHsaMdeha", "nissaMdeha"],
    // C after a vowel
    &["ACAdana", "AcCAdana"],
    &["pariCeda", "paricCeda"],
    // several at once
    &["Darmam", "DarmaM", "Darmmam", "DarmmaM"],
  ];

  #[test]
  fn spelling_classes() {
    for class in SAME {
      for k in *class {
        let got = spellings(k);
        assert_eq!(got[0], *k, "the key itself first");
        assert_eq!(canon_key(k), canon_key(class[0]), "{k}");
        let mut a: Vec<&str> = got.iter().map(String::as_str).collect();
        let mut b = class.to_vec();
        a.sort();
        b.sort();
        assert_eq!(a, b, "{k}");
      }
    }
    assert_eq!(canon_key("saYcAraM"), "saMcAram");
    assert_eq!(canon_key("DarmmaM"), "Darmam");
  }

  #[test]
  fn different_words_stay_apart() {
    for (a, b) in [
      ("sama", "samam"),
      ("ramya", "raMya"),
      ("amla", "aMla"),
      ("samrAj", "saMrAj"),
      ("tattva", "tatva"),
      ("patra", "pattra"),
      ("anna", "ana"),
      ("satya", "sattya"),
      ("agnimILe", "agnimIqe"),
      ("duHKa", "duzKa"),
      ("saMsAra", "sansAra"),
      ("karhi", "karhhi"),
      // A sibilant does not double after r (8.4.49).
      ("darSana", "darSSana"),
      ("gacCati", "gacati"),
      ("mAlA", "mALA"),
    ] {
      assert_ne!(canon_key(a), canon_key(b), "{a} {b}");
    }
    // Nothing to vary: the key alone, unchanged.
    for k in [
      "", "a", "m", "M", "agni", "deva", "vfkza", "saMskAra", "jYAna", "mantra",
    ] {
      if k != "mantra" {
        assert_eq!(spellings(k), [k]);
      }
      assert_eq!(canon_key(k), if k == "mantra" { "maMtra" } else { k });
    }
    // Not only SLP1: left alone.
    assert_eq!(spellings("धर्म x"), ["धर्म x"]);
  }

  #[test]
  fn canon_collapses_runs() {
    for (k, canon) in [
      ("mUrtttikalA", "mUrtikalA"),
      ("arddDa", "arDa"),
      ("arDDa", "arDa"),
      ("mUrcCita", "mUrCita"),
      ("karnnta", "karnta"),
      ("annta", "aMnta"),
    ] {
      assert_eq!(canon_key(k), canon);
      assert_eq!(canon_key(canon), canon);
      assert_eq!(spellings(k)[0], k);
    }
  }

  /// Every spelling of a key has its canonical key, canonical keys stay as they are, and the
  /// spellings are the same from wherever one starts.
  #[test]
  fn spellings_are_reversible() {
    // A small linear congruential generator: the same keys on every run.
    let mut seed = 6u64;
    let mut rand = move |n: usize| {
      seed = seed
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
      (seed >> 33) as usize % n
    };
    const LETTERS: &[u8] = b"aaaiurrrMMnnmmNYRHHssSztTdDcCkKpgyvhl";
    for _ in 0..60_000 {
      let len = 1 + rand(12);
      let k: String = (0..len)
        .map(|_| char::from(LETTERS[rand(LETTERS.len())]))
        .collect();
      let canon = canon_key(&k);
      assert_eq!(canon_key(&canon), canon, "{k}");
      let all = spellings(&k);
      assert_eq!(all[0], k);
      assert!(all.len() <= MAX_SPELLINGS, "{k}: {}", all.len());
      for (i, s) in all.iter().enumerate() {
        assert_eq!(canon_key(s), canon, "{k} → {s}");
        assert!(!all[..i].contains(s), "{k}: {s} twice");
      }
      let near = near_spellings(&k);
      assert!(near.len() <= MAX_NEAR_SPELLINGS);
      assert!(near.iter().all(|n| canon_key(n) != canon), "{k}: {near:?}");
      // A run of three has no way back; a full expansion reaches every other spelling.
      let from_canon = spellings(&canon);
      if from_canon.len() < 32 && has(&from_canon, &k) {
        for s in &all {
          assert!(has(&spellings(s), &k), "{s} → {k}");
        }
      }
    }
  }
}
