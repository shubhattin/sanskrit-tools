//! The results of a search: what the form can be, then a card per work.

use super::*;
use crate::cards;

/// Entries of one work shown in a search.
const PER_WORK: usize = 20;

pub(super) fn page(
  s: &Store,
  q: &str,
  english: bool,
  works: Option<Vec<i64>>,
) -> rusqlite::Result<Page> {
  let some = works.is_some();
  let r = s.search(q, english, works, PER_WORK)?;
  let hits: i64 = r.groups.iter().map(|g| g.total).sum();
  let mut blocks = Vec::new();
  if !english {
    if let Some(c) = cards::card(s, q, &r.vidyut_forms, &r.forms) {
      blocks.push(Block::Grammar(Box::new(c)));
    } else if r.vidyut_forms.is_empty()
      && r.forms.is_empty()
      && sans_dict::translit::has_devanagari(q)
      && let Ok(w) = s.word(q)
      && let Some(split) = w.split
    {
      blocks.push(Block::Parts {
        word: q.to_string(),
        parts: split.parts.iter().map(|p| p.text.clone()).collect(),
      });
    }
  }
  if r.groups.is_empty() {
    let grammar = !blocks.is_empty();
    blocks.push(Block::Note(match (grammar, some) {
      (true, _) => {
        format!("The grammar knows “{q}”, but no dictionary searched has an entry for it.")
      }
      (_, true) => format!("No entry for “{q}” in the chosen dictionaries."),
      _ => format!("No entry for “{q}”. Try another spelling, or the English side."),
    }));
  }
  if !r.did_you_mean.is_empty() {
    blocks.push(Block::Links {
      label: "Did you mean".into(),
      items: r
        .did_you_mean
        .iter()
        .map(|w| (w.clone(), Route::search(w.clone())))
        .collect(),
    });
  }
  let mut places = Vec::new();
  for g in r.groups {
    places.push(Place {
      name: g.dictionary.short_name.clone(),
      kind: g.dictionary.kind.clone(),
      count: g.total,
      at: blocks.len(),
    });
    let entries = g
      .entries
      .into_iter()
      .map(|h| {
        let mut e = entry::block(s, h.entry);
        e.match_kind = Some(h.match_kind);
        e.snippet = h.snippet.as_deref().map(Rich::snippet);
        e.fold = true;
        e
      })
      .collect();
    entry::card(&mut blocks, g.dictionary, entries, g.total);
  }
  let title = if hits > 0 {
    let n = places.len();
    format!(
      "{hits} {} in {n} {}",
      if hits == 1 { "entry" } else { "entries" },
      if n == 1 { "work" } else { "works" }
    )
  } else {
    String::new()
  };
  Ok(Page {
    title,
    blocks,
    places,
    focus: None,
  })
}
