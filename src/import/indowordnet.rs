//! IndoWordNet, Sanskrit–Hindi–English (`dict_data/v2/iwn/ehs.tsv`): one row
//! per Hindi synset with the Sanskrit synset and the linked English one.

use super::markup::{escape, link};
use super::sources::{KeyKind, Rec};
use crate::translit::{deva_key, has_devanagari, nfc};
use anyhow::{Context, Result};
use regex::Regex;
use serde_json::json;
use std::path::Path;
use std::sync::LazyLock;

pub const FILE: &str = "v2/iwn/ehs.tsv";

pub fn parse(dir: &Path) -> Result<Vec<Rec>> {
  let p = dir.join(FILE);
  let text = std::fs::read_to_string(&p)
    .with_context(|| format!("reading {p:?} (run scripts/fetch-indic-dict.sh)"))?;
  Ok(text.lines().skip(1).filter_map(row).collect())
}

/// A cell: CSV quotes removed (`"a ""b"""` → `a "b"`), and the quotes that the
/// Sanskrit columns carry inside them too.
fn cell(s: &str) -> String {
  let s = s.trim();
  let s = match s.strip_prefix('"').and_then(|t| t.strip_suffix('"')) {
    Some(inner) => inner.replace("\"\"", "\""),
    None => s.to_string(),
  };
  nfc(s.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}' || c == '\u{a0}'))
}

/// `बलि, चर्व् (चर्वति)` → words without quotes and stray punctuation.
fn words(s: &str) -> Vec<String> {
  let mut out: Vec<String> = Vec::new();
  for w in s.split([',', ';']) {
    let w = w
      .trim_matches(|c: char| c.is_whitespace() || "\"'.-_+/।\u{200c}\u{200d}\u{feff}".contains(c))
      .replace('_', " ");
    if has_letters(&w) && !out.contains(&w) {
      out.push(w);
    }
  }
  out
}

fn has_letters(s: &str) -> bool {
  has_devanagari(s) && s.chars().any(|c| ('\u{0904}'..='\u{0939}').contains(&c))
}

/// `विजि [आ.प.]`, `चर्व् (चर्वति)` → the word itself, for lookup.
fn bare(w: &str) -> String {
  static NOTE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s*[\(\[][^)\]]*[)\]]?").unwrap());
  let b = NOTE.replace_all(w, "").trim().to_string();
  if has_letters(&b) { b } else { w.to_string() }
}

/// Definition and example of a gloss: `def; "example"` (Sanskrit) or
/// `def:"example"` (Hindi). Quotes are unreliable: only a paired one inside an
/// example is kept.
fn gloss(s: &str, sep: char) -> (String, String) {
  let clean = |s: &str| -> String {
    let s = s.trim_matches(|c: char| c.is_whitespace() || "\";:-/*".contains(c));
    let s = match s.matches('"').count() % 2 {
      0 => s.to_string(),
      _ => s.replace('"', ""),
    };
    if has_letters(&s) { s } else { String::new() }
  };
  match s.split_once(sep) {
    Some((d, e)) if has_letters(d) => (clean(d), clean(e)),
    _ => (clean(s), String::new()),
  }
}

fn gloss_html(s: &str, sep: char) -> String {
  let text = |s: &str| escape(s).replace("&#39;", "'").replace("&quot;", "\"");
  match gloss(s, sep) {
    (d, e) if e.is_empty() => text(&d),
    (d, e) => format!("{} “{}”", text(&d), text(&e)),
  }
}

fn row(line: &str) -> Option<Rec> {
  let f: Vec<String> = line.split('\t').map(cell).collect();
  let [
    _,
    _,
    _,
    pos,
    en,
    en_gloss,
    hi,
    hi_gloss,
    sa,
    sa_gloss,
    link_type,
  ] = f.as_slice()
  else {
    return None;
  };
  let sa = words(sa);
  let headword = bare(sa.first()?);
  let hi = words(hi);
  let en: Vec<String> = en
    .split(',')
    .map(|w| w.trim().replace('_', " "))
    .filter(|w| !w.is_empty())
    .collect();
  let en_words = en.join(", ");
  let pos = pos.to_lowercase();
  let label = match pos.as_str() {
    "adjective" => "adj.",
    "adverb" => "adv.",
    p => p,
  };

  let mut lines = Vec::new();
  // The English synset may be a wider term than the Sanskrit one.
  let wider = match link_type.as_str() {
    "Hypernymy" => " <small>(broader term)</small>",
    _ => "",
  };
  lines.push(format!(
    "<i>{label}</i> <b>{}</b>{wider} — {}",
    escape(&en_words),
    escape(en_gloss)
  ));
  let list = sa
    .iter()
    .map(|w| link(w, &bare(w)))
    .collect::<Vec<_>>()
    .join(", ");
  let labelled = |label: &str, list: String, gloss: String| match gloss.is_empty() {
    true => format!("<b>{label}</b> {list}"),
    false => format!("<b>{label}</b> {list} — {gloss}"),
  };
  lines.push(labelled("संस्कृतम्", list, gloss_html(sa_gloss, ';')));
  if !hi.is_empty() {
    lines.push(labelled(
      "हिन्दी",
      escape(&hi.join(", ")),
      gloss_html(hi_gloss, ':'),
    ));
  }
  Some(Rec {
    headword,
    senses: vec![lines.join("<br>")],
    data: Some(json!({
      "pos": pos,
      "en": en,
      "sa": sa,
      "hi": hi,
      "link_type": link_type,
    })),
    gloss_en: Some(format!("{en_words} — {en_gloss}")),
    keys: sa
      .iter()
      .skip(1)
      .map(|w| (deva_key(&bare(w)), KeyKind::Syn))
      .collect(),
    ..Default::default()
  })
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn rows() {
    let line = "100\tADJECTIVE\t975187\tADJECTIVE\texperienced, well_versed\thaving experience; \
      \"\"x\"\"\tअनुभवी,जानकार\t\"जिसे अनुभव हो:\"\"एक अनुभवी व्यक्ति ।\"\"\"\t\
      \"\"\"अनुभविन्, पक्व (पच्), कोविद\"\"\"\t\"\"\"यस्य अनुभवः अस्ति।; \"\"अनुभविनः आवश्यकता\"\"\"\"\"\tHypernymy";
    let r = row(line).unwrap();
    assert_eq!(r.headword, "अनुभविन्");
    assert_eq!(
      r.keys,
      [
        ("pakva".into(), KeyKind::Syn),
        ("kovida".into(), KeyKind::Syn)
      ]
    );
    assert!(
      r.gloss_en
        .unwrap()
        .starts_with("experienced, well versed — having experience")
    );
    assert!(r.senses[0].contains(
      "<b>experienced, well versed</b> <small>(broader term)</small> — having experience"
    ));
    assert!(r.senses[0].contains(
      r#"<a data-q="पक्व">पक्व (पच्)</a>, <a data-q="कोविद">कोविद</a> — यस्य अनुभवः अस्ति। “अनुभविनः आवश्यकता”"#
    ));
    assert!(r.senses[0].ends_with("<b>हिन्दी</b> अनुभवी, जानकार — जिसे अनुभव हो “एक अनुभवी व्यक्ति ।”"));
    // Without a Sanskrit synset there is nothing to look up.
    assert!(
      row(
        "1\tNOUN\t5\tNOUN\tfolk_dance\tx\tडांडिया\ty\t\"\"\" \"\"\"\t\"\"\" ; \"\"\"\"\"\"\"\tDirect"
      )
      .is_none()
    );
  }

  #[test]
  fn glosses() {
    assert_eq!(
      gloss("\"शब्दः।; \"सर्वे अधावन्\"।\"\"", ';'),
      ("शब्दः।".into(), "सर्वे अधावन्।".into())
    );
    assert_eq!(gloss("\" ; \"\"\"", ';'), (String::new(), String::new()));
    assert_eq!(
      gloss("\" न हि जातो न जायेऽहम्\"", ';').0,
      "न हि जातो न जायेऽहम्"
    );
  }
}
