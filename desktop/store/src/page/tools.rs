//! The tools on a text typed in: sandhi, a passage word by word, the meter.

use super::*;
use crate::labels;
use sans_dict::vidyut::{chandas, prakriya, sandhi};

fn word(p: &sandhi::Part) -> Word {
  let a = p.analyses.first();
  Word {
    text: p.text.clone(),
    known: p.known,
    kind: a.map(|a| kind_of(a.kind)),
    lemma: a.map_or_else(String::new, |a| a.lemma.clone()),
    detail: match a {
      Some(a) => labels::tags(a).join(" "),
      None if p.dictionary => "in the dictionaries".into(),
      None => "not known".into(),
    },
    to: Route::read(p.text.clone(), a.map(|a| a.key.clone())),
  }
}

fn sandhi_tabs(text: &str, join: bool) -> Block {
  Block::Choices {
    label: String::new(),
    style: Style::Tabs,
    items: vec![
      Choice::new("सन्धिविच्छेदः", !join, Route::Split(text.into())).hint("Split"),
      Choice::new("सन्धिः", join, Route::Join(text.into())).hint("Join"),
    ],
  }
}

pub(super) fn split(s: &Store, text: &str) -> Result<Page, String> {
  let mut blocks = vec![sandhi_tabs(text, false)];
  if text.trim().is_empty() {
    return Ok(Page::new("", blocks));
  }
  for c in s.sandhi_split(text)? {
    blocks.push(Block::Title {
      text: c.chunk,
      sub: String::new(),
      tags: vec![],
    });
    for r in &c.readings {
      blocks.push(Block::Reading {
        words: r.parts.iter().map(word).collect(),
        share: Some(r.likelihood),
      });
    }
    let two: Vec<(String, Route)> = c
      .splits
      .iter()
      .filter(|x| x.left_known && x.right_known)
      .take(24)
      .map(|x| {
        (
          format!("{} + {}", x.left, x.right),
          Route::Join(format!("{} {}", x.left, x.right)),
        )
      })
      .collect();
    if !two.is_empty() {
      blocks.push(Block::Links {
        label: "Two words".into(),
        items: two,
      });
    }
  }
  Ok(Page::new(text, blocks))
}

pub(super) fn join(text: &str) -> Result<Page, String> {
  let mut blocks = vec![sandhi_tabs(text, true)];
  let words: Vec<String> = text
    .split(|c: char| c.is_whitespace() || c == '+')
    .filter(|w| !w.is_empty())
    .map(String::from)
    .collect();
  if words.len() < 2 {
    blocks.push(Block::Note(
      "Give two or more words, with spaces between them: न इति, तत् शिवः".into(),
    ));
    return Ok(Page::new(text, blocks));
  }
  let all = prakriya::join_words(&words).map_err(|e| e.to_string())?;
  let spec = WordSpec::Vakya {
    words: words.clone(),
  };
  for j in &all {
    blocks.push(Block::Title {
      text: j.clone(),
      sub: words.join(" + "),
      tags: vec![],
    });
  }
  blocks.push(Block::Actions(vec![(
    Act::Derive,
    "Derivation".into(),
    Route::derive(spec, None),
  )]));
  Ok(Page::new(text, blocks))
}

/// The lines of a passage, at daṇḍas and line breaks, each at most `sandhi::MAX_CHUNKS` words.
fn passage_lines(text: &str) -> Vec<String> {
  let mut out = Vec::new();
  for line in text.split(['\n', '।', '॥', '|']) {
    let words: Vec<&str> = line
      .split_whitespace()
      .filter(|w| sans_dict::translit::has_devanagari(w))
      .collect();
    // verse numbers alone are no line
    let words: Vec<&str> = words
      .into_iter()
      .filter(|w| w.chars().any(|c| !('०'..='९').contains(&c)))
      .collect();
    out.extend(words.chunks(sandhi::MAX_CHUNKS).map(|c| c.join(" ")));
  }
  out
}

pub(super) fn cheda(s: &Store, text: &str) -> Result<Page, String> {
  if text.trim().is_empty() {
    return Ok(Page::default());
  }
  if text.chars().count() > MAX_PASSAGE {
    return Err(format!(
      "The passage is too long (at most {MAX_PASSAGE} characters)."
    ));
  }
  let lines = passage_lines(text);
  if lines.is_empty() {
    return Err("There is no Devanagari text to read.".into());
  }
  let workers = std::thread::available_parallelism()
    .map(|n| n.get())
    .unwrap_or(2)
    .clamp(1, 6);
  let next = std::sync::atomic::AtomicUsize::new(0);
  let done = std::sync::Mutex::new(vec![None; lines.len()]);
  std::thread::scope(|scope| {
    for _ in 0..workers.min(lines.len()) {
      scope.spawn(|| {
        loop {
          let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
          let Some(l) = lines.get(i) else { break };
          let words = s.sandhi_split(l).map(|chunks| {
            let best = chunks.iter().filter_map(|c| c.readings.first());
            best
              .flat_map(|r| r.parts.iter().map(word))
              .collect::<Vec<Word>>()
          });
          done.lock().unwrap()[i] = Some(words);
        }
      });
    }
  });
  let mut blocks = Vec::new();
  for (l, w) in lines.into_iter().zip(done.into_inner().unwrap()) {
    blocks.push(heading(l, ""));
    blocks.push(match w {
      Some(Ok(words)) => Block::Reading { words, share: None },
      Some(Err(e)) => Block::Error(e),
      None => Block::Error("This line could not be read.".into()),
    });
  }
  let title = text
    .split_whitespace()
    .take(4)
    .collect::<Vec<_>>()
    .join(" ");
  Ok(Page::new(title, blocks))
}

// ---- meter ----

fn meter_kind(k: chandas::MeterKind) -> &'static str {
  match k {
    chandas::MeterKind::Vrtta => "वृत्तम्",
    chandas::MeterKind::Jati => "जातिः",
    chandas::MeterKind::Anushtubh => "अनुष्टुप्",
  }
}

pub(super) fn verse(text: &str) -> Result<Page, String> {
  if text.trim().is_empty() {
    return Ok(Page::default());
  }
  let sc = chandas::identify(text).map_err(|e| e.to_string())?;
  let fit = |f: chandas::Fit| match f {
    chandas::Fit::Full => "the whole text fits",
    chandas::Fit::Pada => "whole pādas fit",
    chandas::Fit::Prefix => "fits the start of the meter",
  };
  let mut blocks = Vec::new();
  let title = sc
    .best
    .as_ref()
    .map(|m| m.name.clone())
    .unwrap_or_else(|| "Meter".into());
  match &sc.best {
    Some(m) => {
      let mut tags = vec![meter_kind(m.kind).to_string()];
      tags.extend(m.note.clone());
      blocks.push(Block::Title {
        text: m.name.clone(),
        sub: fit(m.fit).into(),
        tags,
      });
    }
    None => blocks.push(Block::Note("No known meter fits this text.".into())),
  }
  for l in sc.lines {
    blocks.push(Block::Scan {
      syllables: l.syllables.into_iter().map(|x| (x.text, x.guru)).collect(),
      ganas: l.ganas.join(" "),
      matras: l.matras,
    });
  }
  if !sc.others.is_empty() {
    let names = sc
      .others
      .iter()
      .map(|m| m.name.as_str())
      .collect::<Vec<_>>()
      .join(", ");
    blocks.push(Block::Note(format!("Also possible: {names}")));
  }
  blocks.push(Block::Actions(vec![(
    Act::Open,
    "All meters".into(),
    Route::Meters,
  )]));
  Ok(Page::new(title, blocks))
}

pub(super) fn meters() -> Page {
  let plain = |text: String| Cell {
    forms: vec![Form { text, to: None }],
    marked: false,
  };
  let join = |n: &[String], sep: &str| n.join(sep);
  let rows: Vec<(String, Vec<Cell>)> = chandas::meters()
    .into_iter()
    .map(|m| {
      let shape = if m.padas.is_empty() {
        let n: Vec<String> = m.matras.iter().map(|x| x.to_string()).collect();
        format!("{} mātrās", join(&n, " + "))
      } else {
        let p: Vec<String> = m.padas.iter().map(|p| p.ganas.join(" ")).collect();
        join(&p, " / ")
      };
      let n: Vec<String> = m.syllables.iter().map(|x| x.to_string()).collect();
      (m.name, vec![plain(shape), plain(join(&n, " / "))])
    })
    .collect();
  let mut blocks = vec![Block::Title {
    text: "छन्दांसि".into(),
    sub: format!("{} meters", rows.len()),
    tags: vec![],
  }];
  // A table is one block: cut it, so that only what is in view is laid out.
  blocks.extend(rows.chunks(25).map(|part| {
    Block::Table(Table {
      cols: vec!["गणाः".into(), "अक्षराणि".into()],
      rows: part.to_vec(),
      ..Default::default()
    })
  }));
  Page::new("छन्दांसि", blocks)
}
