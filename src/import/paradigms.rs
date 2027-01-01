//! Inflection tables → `paradigms` + `paradigm_forms`.
//!
//! Sources:
//! - Sanskrit Heritage (Gérard Huet) StarDict HTML, Devanagari (`san-san`) files:
//!   declensions A1–A5 (nominal stems per gender), B (kṛdanta stems `stem@root`)
//!   and conjugations (`grammar-…`, every derivation / lakāra / voice, plus
//!   kṛdanta and avyaya lists).
//! - The curated declensions of ashtadhyayi.com, read by
//!   [`super::ashtadhyayi::parse_shabdas`] and built by [`declension`].
//!
//! Display structure (`tables` JSON), cells numbered row-major across tables:
//! `{"group"?, "title"?, "label"?, "cols": [..], "rows": [{"label", "cells": [[forms]]}], "note"?}`
//! or `{"group"?, "title"?, "list": [{"label", "text", "forms": [..]}]}` (one cell per item).
//! `note` is what the source says about the word (`docs/api.md`, `ParadigmNote`).

use super::markup::strip_tags;
use super::stardict;
use crate::translit::{deva_key, nfc};
use anyhow::Result;
use regex::Regex;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::Path;
use std::sync::LazyLock;

// The table layout helpers are shared with the desktop app.
pub use crate::paradigm_layout::{describe_cells, expand_layout, split_layout};

pub struct Paradigm {
  pub lemma: String,
  pub root: Option<String>,
  pub label: Option<String>,
  pub tables: Value,
  /// SLP1 form → cell numbers
  pub forms: Vec<(String, Vec<i16>)>,
}

#[derive(Default)]
struct Builder {
  tables: Vec<Value>,
  forms: HashMap<String, Vec<i16>>,
  order: Vec<String>,
  next_cell: i16,
}

impl Builder {
  fn add_form(&mut self, form: &str, cell: i16) {
    let k = deva_key(form);
    if k.is_empty() {
      return;
    }
    let v = self.forms.entry(k.clone()).or_insert_with(|| {
      self.order.push(k);
      Vec::new()
    });
    if !v.contains(&cell) {
      v.push(cell);
    }
  }

  fn cell(&mut self) -> i16 {
    let c = self.next_cell;
    self.next_cell = self.next_cell.saturating_add(1);
    c
  }

  fn finish(mut self) -> (Value, Vec<(String, Vec<i16>)>) {
    let forms = self
      .order
      .iter()
      .map(|k| (k.clone(), self.forms.remove(k).unwrap_or_default()))
      .collect();
    (Value::Array(self.tables), forms)
  }
}

static TOKEN: LazyLock<Regex> = LazyLock::new(|| {
  Regex::new(
    r#"(?s)<table border="1"[^>]*>(?P<table>.*?)</table>|<font color="green"><b>(?P<group>[^<]+)</b></font>|<b>-\s*(?P<tense>[^<]*?)\s*-</b>"#,
  )
  .unwrap()
});
static TR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)<tr>(.*?)</tr>").unwrap());
static TD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)<td[^>]*>(.*?)</td>").unwrap());
static BR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<br\s*/?>").unwrap());
static LIST_ITEM: LazyLock<Regex> = LazyLock::new(|| {
  Regex::new(
    r#"(?s)<font color="blue"><b>([^<]*)</b></font>\s*<br\s*/?>\s*<font color="red">(.*?)</font>"#,
  )
  .unwrap()
});
static HEAD_LABEL: LazyLock<Regex> =
  LazyLock::new(|| Regex::new(r#"\[<font color="red">([^<]+)</font>\]"#).unwrap());

fn clean(s: &str) -> String {
  nfc(
    strip_tags(s)
      .replace("&nbsp;", " ")
      .split_whitespace()
      .collect::<Vec<_>>()
      .join(" ")
      .trim(),
  )
}

fn opt(s: &Option<String>) -> Value {
  s.as_ref()
    .map(|x| Value::String(x.clone()))
    .unwrap_or(Value::Null)
}

/// Parse one Heritage payload into display tables + form index.
fn parse_heritage(body: &str) -> (Value, Vec<(String, Vec<i16>)>) {
  let mut b = Builder::default();
  let mut group: Option<String> = None;
  let mut title: Option<String> = None;
  for c in TOKEN.captures_iter(body) {
    if let Some(g) = c.name("group") {
      group = Some(clean(g.as_str()));
      title = None;
    } else if let Some(t) = c.name("tense") {
      title = Some(clean(t.as_str()));
    } else if let Some(t) = c.name("table") {
      let t = t.as_str();
      let rows: Vec<Vec<String>> = TR
        .captures_iter(t)
        .map(|r| TD.captures_iter(&r[1]).map(|d| d[1].to_string()).collect())
        .collect();
      if rows.is_empty() {
        // kṛdanta / avyaya list
        let mut items = Vec::new();
        for it in LIST_ITEM.captures_iter(t) {
          let cell = b.cell();
          let text = clean(&it[2]);
          let forms: Vec<String> = text
            .split_whitespace()
            .filter(|w| crate::translit::has_devanagari(w))
            .map(|w| w.to_string())
            .collect();
          for f in &forms {
            b.add_form(f, cell);
          }
          items.push(json!({ "label": clean(&it[1]), "text": text, "forms": forms }));
        }
        if !items.is_empty() {
          b.tables
            .push(json!({ "group": opt(&group), "title": opt(&title), "list": items }));
        }
        continue;
      }
      let has_cells = t.contains(r#"color="red""#);
      if !has_cells {
        // A one-cell header table (e.g. अप्रत्ययान्तधातु, णिच्)
        if let Some(first) = rows.first().and_then(|r| r.first()) {
          group = Some(clean(first));
          title = None;
        }
        continue;
      }
      let header = &rows[0];
      let label = header.first().map(|h| clean(h));
      let cols: Vec<String> = header.iter().skip(1).map(|h| clean(h)).collect();
      let mut out_rows = Vec::new();
      for r in rows.iter().skip(1) {
        if r.is_empty() {
          continue;
        }
        let row_label = clean(&r[0]);
        let mut cells = Vec::new();
        for d in r.iter().skip(1) {
          let cell = b.cell();
          let forms: Vec<String> = if d.contains(r#"color="red""#) {
            BR.split(d)
              .map(clean)
              .filter(|f| !f.is_empty() && f != "-")
              .collect()
          } else {
            vec![]
          };
          for f in &forms {
            b.add_form(f, cell);
          }
          cells.push(forms);
        }
        out_rows.push(json!({ "label": row_label, "cells": cells }));
      }
      b.tables.push(json!({
        "group": opt(&group), "title": opt(&title), "label": label, "cols": cols, "rows": out_rows
      }));
    }
  }
  b.finish()
}

const VIBHAKTIS: [&str; 8] = [
  "प्रथमा",
  "द्वितीया",
  "तृतीया",
  "चतुर्थी",
  "पञ्चमी",
  "षष्ठी",
  "सप्तमी",
  "सम्बोधनम्",
];
const VACANAS: [&str; 3] = ["एकवचनम्", "द्विवचनम्", "बहुवचनम्"];

/// Cells of a declension: eight cases (सम्बोधनम् last) × three numbers.
pub const DECLENSION_CELLS: usize = VIBHAKTIS.len() * VACANAS.len();

/// One declined stem from its cells in row-major order. The table is labelled
/// with the gender alone; `label` may say more, to tell homonyms apart.
pub fn declension(
  lemma: String,
  label: String,
  gender: &str,
  cells: &[Vec<String>],
  note: Value,
) -> Paradigm {
  debug_assert_eq!(cells.len(), DECLENSION_CELLS);
  let mut b = Builder::default();
  for forms in cells {
    let cell = b.cell();
    for f in forms {
      b.add_form(f, cell);
    }
  }
  let rows: Vec<Value> = VIBHAKTIS
    .iter()
    .zip(cells.chunks(VACANAS.len()))
    .map(|(label, cells)| json!({ "label": label, "cells": cells }))
    .collect();
  b.tables.push(json!({
    "group": null, "title": null, "label": gender, "cols": VACANAS, "rows": rows, "note": note
  }));
  let (tables, forms) = b.finish();
  Paradigm {
    lemma,
    root: None,
    label: Some(label),
    tables,
    forms,
  }
}

pub const HERITAGE_FILES: &[(&str, &str)] = &[
  (
    "heritage_decl",
    "Grammar/Declension-heritage_du_sanskrit_san-eng/Declension-A1-heritage_du_sanskrit_san-san",
  ),
  (
    "heritage_decl",
    "Grammar/Declension-heritage_du_sanskrit_san-eng/Declension-A2-heritage_du_sanskrit_san-san",
  ),
  (
    "heritage_decl",
    "Grammar/Declension-heritage_du_sanskrit_san-eng/Declension-A3-heritage_du_sanskrit_san-san",
  ),
  (
    "heritage_decl",
    "Grammar/Declension-heritage_du_sanskrit_san-eng/Declension-A4-heritage_du_sanskrit_san-san",
  ),
  (
    "heritage_decl",
    "Grammar/Declension-heritage_du_sanskrit_san-eng/Declension-A5-heritage_du_sanskrit_san-san",
  ),
  (
    "heritage_kridanta",
    "Grammar/Declension-heritage_du_sanskrit_san-eng/Declension-B-heritage_du_sanskrit_san-san",
  ),
  (
    "heritage_conj",
    "Grammar/Grammar-heritage_du_sanskrit_san-eng/grammar-heritage_du_sanskrit_san-san",
  ),
];

/// Parse one Heritage StarDict file.
pub fn parse_heritage_file(dir: &Path, base: &str, conj: bool) -> Result<Vec<Paradigm>> {
  let sd = stardict::load(&dir.join(base))?;
  Ok(
    sd.entries
      .iter()
      .filter_map(|(w, body)| {
        let (lemma, root) = match w.split_once('@') {
          Some((l, r)) => (nfc(l.trim()), Some(nfc(r.trim()))),
          None => (nfc(w.trim()), None),
        };
        let head = HEAD_LABEL.captures(body).map(|c| clean(&c[1]));
        let label = match (conj, head) {
          (true, Some(g)) => Some(format!("गणः {g}")),
          (_, h) => h,
        };
        let (tables, forms) = parse_heritage(body);
        (!forms.is_empty()).then_some(Paradigm {
          lemma,
          root,
          label,
          tables,
          forms,
        })
      })
      .collect(),
  )
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn declension_grid() {
    let html = r#"सुबन्तावली [<font color="red">पुमान्</font>] <b><i>rāma</i></b><p></p><div><table border="1" align="center"> <tr><td align="center"><font color="green"><b><i>पुमान्</i></b></font></td><td align="center"><font color="blue">एकः</font></td><td align="center"><font color="blue">द्वौ</font></td></tr> <tr><td align="center"><font color="blue">तृतीया</font></td><td><font color="red">रामेण </font></td><td><font color="red">रामाभ्याम् <br />रामभ्याम् </font></td></tr></table>"#;
    let (tables, forms) = parse_heritage(html);
    assert_eq!(forms[0], ("rAmeRa".to_string(), vec![0]));
    assert_eq!(forms.len(), 3);
    assert_eq!(describe_cells(&tables, &[0]), "पुमान् · तृतीया · एकः");
    assert_eq!(describe_cells(&tables, &[1]), "पुमान् · तृतीया · द्वौ");
  }

  #[test]
  fn layout_roundtrip() {
    let html = r#"[<font color="red">पुमान्</font>]<table border="1"> <tr><td><font color="green"><b><i>पुमान्</i></b></font></td><td><font color="blue">एकः</font></td><td><font color="blue">द्वौ</font></td></tr> <tr><td><font color="blue">प्रथमा</font></td><td><font color="red">रामः </font></td><td><font color="red">रामौ <br />रामाउ </font></td></tr> <tr><td><font color="blue">x</font></td><td></td><td><font color="red">-</font></td></tr></table>"#;
    let (tables, _) = parse_heritage(html);
    let (layout, forms) = split_layout(&tables).unwrap();
    assert_eq!(forms, "रामः|रामौ,रामाउ||");
    assert_eq!(expand_layout(&layout, &forms), tables);
  }

  #[test]
  fn declension_with_note() {
    let mut cells = vec![vec![]; DECLENSION_CELLS];
    cells[1] = vec!["द्वौ".to_string()];
    cells[7] = vec!["द्वाभ्याम्".to_string()];
    cells[10] = cells[7].clone();
    let note = json!({ "artha": "a|b, c\nd" });
    let p = declension("द्वि".into(), "पुमान् · x".into(), "पुमान्", &cells, note);
    assert_eq!(p.forms[1], ("dvAByAm".to_string(), vec![7, 10]));
    assert_eq!(
      describe_cells(&p.tables, &[7, 10]),
      "पुमान् · तृतीया · द्विवचनम्; पुमान् · चतुर्थी · द्विवचनम्"
    );
    let (layout, forms) = split_layout(&p.tables).unwrap();
    assert!(layout[0].get("note").is_none());
    assert_eq!(forms.lines().count(), 2);
    assert_eq!(expand_layout(&layout, &forms), p.tables);
  }

  #[test]
  fn conj_groups_and_lists() {
    let html = r#"<table border="1" align="center"><tr><td align="center"><font color="green"><b>णिच्</b></font></td></tr></table><b>- लट् -</b><table border="1" align="center"> <tr><td><font color="green"><b><i>परस्मैपदे</i></b></font></td><td><font color="blue">एकः</font></td></tr> <tr><td><font color="blue">प्रथम</font></td><td><font color="red">भावयति </font></td></tr></table><table border="0"><tr><td><font color="green"><b>अव्यय</b></font></td></tr></table><table border="1" align="center"><td align="center"><font color="blue"><b>क्त्वा</b></font><br /><font color="red"> भूत्वा</font><p></p></td></table>"#;
    let (tables, forms) = parse_heritage(html);
    assert_eq!(forms.len(), 2);
    assert_eq!(
      describe_cells(&tables, &[0]),
      "णिच् · लट् · परस्मैपदे · प्रथम · एकः"
    );
    assert_eq!(describe_cells(&tables, &[1]), "अव्यय · क्त्वा");
  }
}
