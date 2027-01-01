//! Inflection tables in their stored form (`docs/api.md`, `ParadigmTable`): a shared layout with
//! the cells as text, and the analysis of a form's cells. Used by the importer, the API and the
//! desktop app.
//!
//! Tables: `{"group"?, "title"?, "label"?, "cols": [..], "rows": [{"label", "cells": [[forms]]}],
//! "note"?}` or `{"group"?, "title"?, "list": [{"label", "text", "forms": [..]}]}` (one cell per
//! item); cells are numbered row-major across the tables.

use serde_json::Value;

/// Split grid-only tables into a shared layout (cells emptied, structure and
/// labels kept) and the cell contents as text: cells joined by `|`, forms
/// within a cell by `,`; the `note` of the first table follows as JSON on a
/// second line. `None` when the tables contain lists or a form uses a separator
/// character (then the full JSON is stored).
pub fn split_layout(tables: &Value) -> Option<(Value, String)> {
  let mut layout = tables.clone();
  let mut cells: Vec<String> = Vec::new();
  let mut note = None;
  for (i, t) in layout.as_array_mut()?.iter_mut().enumerate() {
    if t.get("list").is_some() {
      return None;
    }
    if let Some(n) = t.as_object_mut()?.remove("note") {
      if i > 0 {
        return None;
      }
      note = Some(n);
    }
    for r in t.get_mut("rows")?.as_array_mut()? {
      for c in r.get_mut("cells")?.as_array_mut()? {
        let forms: Vec<&str> = c.as_array()?.iter().filter_map(|f| f.as_str()).collect();
        if forms.iter().any(|f| f.contains(['|', ',', '\n'])) {
          return None;
        }
        cells.push(forms.join(","));
        *c = Value::Array(vec![]);
      }
    }
  }
  let mut text = cells.join("|");
  if let Some(n) = note {
    text.push('\n');
    text.push_str(&n.to_string());
  }
  Some((layout, text))
}

/// Inverse of [`split_layout`].
pub fn expand_layout(layout: &Value, forms: &str) -> Value {
  let mut out = layout.clone();
  let (forms, note) = match forms.split_once('\n') {
    Some((f, n)) => (f, serde_json::from_str::<Value>(n).ok()),
    None => (forms, None),
  };
  if let Some(n) = note
    && let Some(t) = out.get_mut(0).and_then(|t| t.as_object_mut())
  {
    t.insert("note".into(), n);
  }
  let mut it = forms.split('|');
  if let Some(ts) = out.as_array_mut() {
    for t in ts {
      for r in t
        .get_mut("rows")
        .and_then(|r| r.as_array_mut())
        .into_iter()
        .flatten()
      {
        for c in r
          .get_mut("cells")
          .and_then(|c| c.as_array_mut())
          .into_iter()
          .flatten()
        {
          let cell = it.next().unwrap_or("");
          *c = Value::Array(
            cell
              .split(',')
              .filter(|f| !f.is_empty())
              .map(|f| Value::String(f.to_string()))
              .collect(),
          );
        }
      }
    }
  }
  out
}

/// Human-readable analysis of the given cells (e.g. `पुमान् · तृतीया · एकः`).
pub fn describe_cells(tables: &Value, cells: &[i16]) -> String {
  let mut idx: i16 = 0;
  let mut out: Vec<String> = Vec::new();
  let Some(ts) = tables.as_array() else {
    return String::new();
  };
  for t in ts {
    let s = |k: &str| t.get(k).and_then(|v| v.as_str()).filter(|s| !s.is_empty());
    if let Some(list) = t.get("list").and_then(|v| v.as_array()) {
      for it in list {
        if cells.contains(&idx) {
          let parts: Vec<&str> = [s("group"), it.get("label").and_then(|v| v.as_str())]
            .into_iter()
            .flatten()
            .collect();
          out.push(parts.join(" · "));
        }
        idx += 1;
      }
      continue;
    }
    let cols: Vec<&str> = t
      .get("cols")
      .and_then(|v| v.as_array())
      .map(|a| a.iter().filter_map(|c| c.as_str()).collect())
      .unwrap_or_default();
    for r in t
      .get("rows")
      .and_then(|v| v.as_array())
      .into_iter()
      .flatten()
    {
      let rl = r.get("label").and_then(|v| v.as_str()).unwrap_or("");
      for (ci, _) in r
        .get("cells")
        .and_then(|v| v.as_array())
        .into_iter()
        .flatten()
        .enumerate()
      {
        if cells.contains(&idx) {
          let parts: Vec<&str> = [
            s("group"),
            s("title"),
            s("label"),
            Some(rl),
            cols.get(ci).copied(),
          ]
          .into_iter()
          .flatten()
          .filter(|p| !p.is_empty())
          .collect();
          out.push(parts.join(" · "));
        }
        idx += 1;
      }
    }
  }
  out.join("; ")
}
