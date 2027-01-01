//! The glossary of grammatical terms: the website's (`frontend/src/lib/grammar-terms.ts`), copied
//! into `terms.json` by `desktop/scripts/terms.ts`.

use serde::Deserialize;
use std::collections::HashMap;
use std::sync::LazyLock;

#[derive(Debug, Deserialize)]
pub struct Term {
  /// Its Devanagari name
  pub sa: String,
  #[serde(default)]
  pub iast: Option<String>,
  pub en: String,
  pub hi: String,
  /// What kind of term it is, in English: `Vibhakti · case`
  pub category: String,
  #[serde(default)]
  pub note: Option<String>,
  /// Other spellings in use (`प्रथम॰`, `पुमान्`, `P`)
  #[serde(default)]
  aliases: Vec<String>,
}

static TERMS: LazyLock<Vec<Term>> = LazyLock::new(|| {
  serde_json::from_str(include_str!("terms.json")).expect("the glossary is valid")
});

/// One spelling for look-up: single spaces, no closing punctuation, final ं as म्.
fn normalize(raw: &str) -> String {
  let clean: String = raw
    .chars()
    .filter(|c| !matches!(c, '\u{200b}'..='\u{200d}' | '\u{feff}'))
    .collect();
  let s = clean.split_whitespace().collect::<Vec<_>>().join(" ");
  let s = s.trim_end_matches(|c: char| c.is_whitespace() || ":।॥॰.,;".contains(c));
  let s = match s.strip_suffix('ं') {
    Some(x) => format!("{x}म्"),
    None => s.to_string(),
  };
  s.to_lowercase()
}

/// Without the case ending of the citation form: `तत्पुरुषः` → `तत्पुरुष`, `sūtram` → `sūtra`.
fn bare(s: &str) -> String {
  let cut = ["ः", "म्", "ḥ"]
    .iter()
    .find_map(|e| s.strip_suffix(e))
    .unwrap_or(s);
  match cut.strip_suffix("am") {
    Some(x) => format!("{x}a"),
    None => cut.to_string(),
  }
}

/// Exact names win over IAST ones, and both over names without their case ending.
static INDEX: LazyLock<HashMap<String, usize>> = LazyLock::new(|| {
  let mut map = HashMap::new();
  let mut add = |name: String, i: usize| {
    if !name.is_empty() {
      map.entry(name).or_insert(i);
    }
  };
  let all = || TERMS.iter().enumerate();
  all().for_each(|(i, t)| add(normalize(&t.sa), i));
  for (i, t) in all() {
    t.aliases.iter().for_each(|a| add(normalize(a), i));
  }
  for (i, t) in all() {
    t.iast.iter().for_each(|a| add(normalize(a), i));
  }
  for (i, t) in all() {
    for n in [&t.sa].into_iter().chain(&t.iast).chain(&t.aliases) {
      add(bare(&normalize(n)), i);
    }
  }
  map
});

/// The entry of a term as the app prints it: `प्रथमा`, `प्रथम॰`, `गणः १`, `पुमान्`, or the
/// Dhātupāṭha's `P` / `A` / `U`.
pub fn lookup(raw: &str) -> Option<&'static Term> {
  let name = normalize(raw);
  let i = INDEX.get(&name).or_else(|| INDEX.get(&bare(&name)))?;
  TERMS.get(*i)
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn names_as_printed() {
    for (raw, sa) in [
      ("प्रथमा", "प्रथमा"),
      ("पुमान्", "पुंलिङ्गम्"),
      ("एकवचनम्", "एकवचनम्"),
      ("एक॰", "एकवचनम्"),
      ("गणः १", "भ्वादिः"),
      ("भ्वादिः", "भ्वादिः"),
      ("लट्", "लट्"),
      ("adhyāya", "अध्यायः"),
    ] {
      let t = lookup(raw).unwrap_or_else(|| panic!("{raw}"));
      assert!(
        t.sa.starts_with(sa.trim_end_matches('ः')),
        "{raw}: {}",
        t.sa
      );
      assert!(!t.en.is_empty() && !t.hi.is_empty());
    }
    assert!(lookup("रामः").is_none() && lookup("").is_none());
  }
}
