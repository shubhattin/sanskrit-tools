//! English full text: the web API's `to_tsvector('english', …)` pipeline and `ts_rank_cd` in Rust.
//!
//! The exporter indexes each gloss as its snowball lexemes (FTS5, contentless) and stores the
//! lexeme ids with their positions (`gloss_lex`), so a search ranks its candidates without
//! stemming them again. Tokenizing is Unicode-aware: a word in curly quotes (‘fire’) or before an
//! em dash is still `fire` (the web API's database misses those, issue #28).

use std::collections::HashSet;

/// Postgres' `english.stop`.
pub const STOP: &[&str] = &[
  "i",
  "me",
  "my",
  "myself",
  "we",
  "our",
  "ours",
  "ourselves",
  "you",
  "your",
  "yours",
  "yourself",
  "yourselves",
  "he",
  "him",
  "his",
  "himself",
  "she",
  "her",
  "hers",
  "herself",
  "it",
  "its",
  "itself",
  "they",
  "them",
  "their",
  "theirs",
  "themselves",
  "what",
  "which",
  "who",
  "whom",
  "this",
  "that",
  "these",
  "those",
  "am",
  "is",
  "are",
  "was",
  "were",
  "be",
  "been",
  "being",
  "have",
  "has",
  "had",
  "having",
  "do",
  "does",
  "did",
  "doing",
  "a",
  "an",
  "the",
  "and",
  "but",
  "if",
  "or",
  "because",
  "as",
  "until",
  "while",
  "of",
  "at",
  "by",
  "for",
  "with",
  "about",
  "against",
  "between",
  "into",
  "through",
  "during",
  "before",
  "after",
  "above",
  "below",
  "to",
  "from",
  "up",
  "down",
  "in",
  "out",
  "on",
  "off",
  "over",
  "under",
  "again",
  "further",
  "then",
  "once",
  "here",
  "there",
  "when",
  "where",
  "why",
  "how",
  "all",
  "any",
  "both",
  "each",
  "few",
  "more",
  "most",
  "other",
  "some",
  "such",
  "no",
  "nor",
  "not",
  "only",
  "own",
  "same",
  "so",
  "than",
  "too",
  "very",
  "s",
  "t",
  "can",
  "will",
  "just",
  "don",
  "should",
  "now",
];

pub struct En {
  st: rust_stemmers::Stemmer,
  stop: HashSet<&'static str>,
}

impl Default for En {
  fn default() -> Self {
    Self::new()
  }
}

impl En {
  pub fn new() -> En {
    En {
      st: rust_stemmers::Stemmer::create(rust_stemmers::Algorithm::English),
      stop: STOP.iter().copied().collect(),
    }
  }

  fn push(&self, w: &str, pos: u32, out: &mut Vec<(u32, String)>) {
    let w = w.to_lowercase();
    if !self.stop.contains(w.as_str()) {
      out.push((pos, self.st.stem(&w).into_owned()));
    }
  }

  /// (position, lexeme); stop words take a position, as in `to_tsvector`. A hyphenated word
  /// gives itself, then its parts (`sacrificial-fire` → 1 sacrificial-fir, 2 sacrifici, 3 fire).
  pub fn lexemes(&self, text: &str) -> Vec<(u32, String)> {
    let mut out = Vec::new();
    let mut pos = 0;
    for chunk in text.split(|c: char| !(c.is_alphanumeric() || c == '-')) {
      let parts: Vec<&str> = chunk.split('-').filter(|p| !p.is_empty()).collect();
      if parts.is_empty() {
        continue;
      }
      if parts.len() > 1
        && !chunk.starts_with('-')
        && !chunk.ends_with('-')
        && !chunk.contains("--")
      {
        pos += 1;
        self.push(chunk, pos, &mut out);
      }
      for p in parts {
        pos += 1;
        self.push(p, pos, &mut out);
      }
    }
    out
  }

  /// The query's lexemes, each once (all must match).
  pub fn query(&self, q: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (_, l) in self.lexemes(q) {
      if !out.contains(&l) {
        out.push(l);
      }
    }
    out
  }

  /// The gloss around the first words searched for, `\u{1}`…`\u{2}` around each (what
  /// `ts_headline` with `MaxWords=24, MinWords=8` gives, roughly).
  pub fn snippet(&self, gloss: &str, q: &[String]) -> String {
    let words: Vec<(usize, usize)> = word_spans(gloss);
    let hit = |w: &(usize, usize)| {
      let l = self.lexemes(&gloss[w.0..w.1]);
      l.iter().any(|(_, x)| q.contains(x))
    };
    let marks: Vec<bool> = words.iter().map(hit).collect();
    let Some(first) = marks.iter().position(|m| *m) else {
      return gloss.chars().take(160).collect();
    };
    let from = first.saturating_sub(6);
    let to = (from + 24).min(words.len());
    let mut out = String::new();
    if from > 0 {
      out.push_str("… ");
    }
    let start = words[from].0;
    let end = words[to - 1].1;
    let mut at = start;
    for (i, w) in words.iter().enumerate().take(to).skip(from) {
      out.push_str(&gloss[at..w.0]);
      if marks[i] {
        out.push('\u{1}');
        out.push_str(&gloss[w.0..w.1]);
        out.push('\u{2}');
      } else {
        out.push_str(&gloss[w.0..w.1]);
      }
      at = w.1;
    }
    out.push_str(&gloss[at..end]);
    if to < words.len() {
      out.push_str(" …");
    }
    out
  }
}

fn word_spans(s: &str) -> Vec<(usize, usize)> {
  let mut out = Vec::new();
  let mut start = None;
  for (i, c) in s.char_indices() {
    if c.is_alphanumeric() || c == '-' {
      if start.is_none() {
        start = Some(i);
      }
    } else if let Some(st) = start.take() {
      out.push((st, i));
    }
  }
  if let Some(st) = start {
    out.push((st, s.len()));
  }
  out
}

/// Postgres `calc_rank_cd` (tsrank.c) for an AND query, all weights D, normalization 1 (divide by
/// the log of the document length). `items`: (position, query term) of the document's matching
/// lexemes, by position.
pub fn rank_cd(items: &[(u32, usize)], n: usize, doclen: usize) -> f64 {
  let mut wdoc = 0.0;
  let mut start = 0;
  let mut seen = vec![false; n];
  loop {
    seen.iter_mut().for_each(|s| *s = false);
    let mut cnt = 0;
    let mut end = None;
    for (j, it) in items.iter().enumerate().skip(start) {
      if !seen[it.1] {
        seen[it.1] = true;
        cnt += 1;
      }
      if cnt == n {
        end = Some(j);
        break;
      }
    }
    let Some(e) = end else { break };
    seen.iter_mut().for_each(|s| *s = false);
    let mut cnt = 0;
    let mut b = e;
    let mut j = e as isize;
    while j >= start as isize {
      let t = items[j as usize].1;
      if !seen[t] {
        seen[t] = true;
        cnt += 1;
      }
      if cnt == n {
        b = j as usize;
        break;
      }
      j -= 1;
    }
    let (p, q) = (items[b].0 as f64, items[e].0 as f64);
    let mut noise = (q - p) - (e - b) as f64;
    if noise < 0.0 {
      noise = ((e - b) / 2) as f64;
    }
    // Cpos = extent length / Σ 1/weight = 0.1 for weight D
    wdoc += 0.1 / (1.0 + noise);
    start = b + 1;
  }
  if doclen > 0 {
    wdoc /= ((doclen + 1) as f64).ln();
  }
  wdoc as f32 as f64
}

pub fn varint(mut x: u64, out: &mut Vec<u8>) {
  while x >= 0x80 {
    out.push((x as u8) | 0x80);
    x >>= 7;
  }
  out.push(x as u8);
}

pub fn read_varint(b: &[u8], i: &mut usize) -> u64 {
  let mut x = 0u64;
  let mut s = 0;
  while *i < b.len() {
    let v = b[*i];
    *i += 1;
    x |= ((v & 0x7f) as u64) << s;
    if v < 0x80 {
      break;
    }
    s += 7;
  }
  x
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn curly_quotes_and_dashes() {
    let en = En::new();
    let l: Vec<String> = en
      .lexemes("m. ‘Kāma's enemy’, god of fire—the sun")
      .into_iter()
      .map(|x| x.1)
      .collect();
    assert!(l.contains(&"enemi".to_string()));
    assert!(l.contains(&"fire".to_string()));
    assert!(l.contains(&"kāma".to_string()));
    assert!(!l.contains(&"the".to_string()));
  }

  #[test]
  fn hyphenated() {
    let en = En::new();
    let l = en.lexemes("sacrificial-fire");
    assert_eq!(l.len(), 3);
    assert_eq!(l[2], (3, "fire".to_string()));
  }

  #[test]
  fn rank_prefers_dense() {
    // one occurrence in a short gloss beats one in a long gloss
    assert!(rank_cd(&[(1, 0)], 1, 3) > rank_cd(&[(1, 0)], 1, 40));
    // adjacent terms beat distant ones
    assert!(rank_cd(&[(1, 0), (2, 1)], 2, 10) > rank_cd(&[(1, 0), (7, 1)], 2, 10));
  }

  #[test]
  fn snippet_marks() {
    let en = En::new();
    let s = en.snippet("the god of fire, Agni", &en.query("fire"));
    assert!(s.contains("\u{1}fire\u{2}"));
  }
}
