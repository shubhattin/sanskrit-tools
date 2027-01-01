//! What an inflected word is, as the website's grammar card says it
//! (`frontend/src/components/vidyut/grammar-card.tsx`): vidyut's grammar and the inflection tables
//! read the word on their own; each stem or root is shown once, and on its lines the readings with
//! who gives them. A source that differs gets a line of its own.

use crate::labels;
use crate::page::{DhatuTab, Kind, NounTab, Route, bare_root, kind_of};
use crate::store::Store;
use crate::types::FormAnalysis;
use sans_dict::translit::has_devanagari;
use sans_dict::vidyut::kosha::{PadaInfo, PadaKind};
use sans_dict::vidyut::prakriya::*;
use std::collections::HashSet;

/// A reading, a term per axis (`पुं`, `प्रथमा`, `एक॰`); once joined, several per axis.
pub type Terms = Vec<Vec<String>>;

#[derive(Clone, Debug)]
pub struct Card {
  /// The form all words are of; none when they differ
  pub form: Option<String>,
  pub words: Vec<Word>,
  /// How many of them are likely: the rest is folded
  pub likely: usize,
}

#[derive(Clone, Debug)]
pub struct Word {
  pub kind: Kind,
  /// Named when the words of a card are of different forms (rama: राम, रम)
  pub form: Option<String>,
  pub lemma: String,
  /// The root of a kṛdanta, and its suffix where vidyut names it
  pub root: Option<String>,
  pub krt: Option<String>,
  pub lines: Vec<Line>,
}

#[derive(Clone, Debug)]
pub struct Line {
  pub readings: Vec<Terms>,
  pub sources: Vec<Source>,
}

#[derive(Clone, Debug)]
pub enum Source {
  Vidyut {
    /// The derivation of each reading
    derive: Vec<(String, Route)>,
    forms: Option<Route>,
  },
  Table {
    name: &'static str,
    curated: bool,
    /// `2 of 4`, when the table has only some of the line's readings
    part: Option<String>,
    to: Option<Route>,
  },
}

struct Found<'a> {
  key: String,
  kind: Kind,
  lemma: String,
  root: Option<String>,
  krt: Option<String>,
  form: Option<String>,
  vidyut: Vec<&'a PadaInfo>,
  tables: Vec<&'a FormAnalysis>,
}

/// The tables' names of genders and numbers.
fn table_terms(t: &str) -> &'static [&'static str] {
  match t {
    "पुमान्" => &["पुं"],
    "स्त्रीः" => &["स्त्री"],
    "नपुंसकम्" => &["नपुं"],
    "त्रिषु" | "सर्वम्" => &["पुं", "स्त्री", "नपुं"],
    "एकः" | "एकवचनम्" => &["एक॰"],
    "द्वौ" | "द्विवचनम्" => &["द्वि॰"],
    "बहवः" | "बहुवचनम्" => &["बहु॰"],
    _ => &[],
  }
}

/// `पुमान् · प्रथमा · एकः; …` as readings; none when it is not all gender · case · number.
fn table_readings(analysis: &str) -> Option<Vec<Vec<String>>> {
  let mut out = Vec::new();
  for r in analysis.split("; ") {
    let p: Vec<&str> = r.trim_start_matches("Any · ").split(" · ").collect();
    let [gender, case, number] = p[..] else {
      return None;
    };
    let (lingas, vacana) = (table_terms(gender), table_terms(number).first()?);
    let known = VibhaktiId::ALL.iter().any(|v| labels::vibhakti(*v) == case);
    if lingas.is_empty() || !known {
      return None;
    }
    out.extend(
      lingas
        .iter()
        .map(|l| vec![l.to_string(), case.to_string(), vacana.to_string()]),
    );
  }
  Some(out)
}

/// The place of a term among its axis' others.
fn rank(t: &str) -> usize {
  let mut all: Vec<&str> = vec!["पुं", "स्त्री", "नपुं"];
  all.extend(VibhaktiId::ALL.iter().map(|v| labels::vibhakti(*v)));
  all.extend(LakaraId::ALL.iter().map(|v| labels::lakara(*v)));
  all.extend(["प्रथम॰", "मध्यम॰", "उत्तम॰", "एक॰", "द्वि॰", "बहु॰"]);
  all.iter().position(|x| *x == t).unwrap_or(usize::MAX)
}

/// Readings that differ on one axis only, joined: `पुं / स्त्री · प्रथमा / द्वितीया · बहु॰`.
fn compact(readings: &[Vec<String>]) -> Vec<Terms> {
  let mut rows: Vec<Terms> = readings
    .iter()
    .map(|r| r.iter().map(|t| vec![t.clone()]).collect())
    .collect();
  // case or person first, then gender or lakāra, then the rest
  for axis in [1, 0, 2, 3] {
    let mut merged: Vec<Terms> = Vec::new();
    for row in rows {
      let same = merged
        .iter()
        .position(|m| m.len() == row.len() && (0..row.len()).all(|i| i == axis || m[i] == row[i]));
      match same {
        Some(i) => {
          for t in row.into_iter().nth(axis).unwrap_or_default() {
            if !merged[i][axis].contains(&t) {
              merged[i][axis].push(t);
            }
          }
        }
        None => merged.push(row),
      }
    }
    rows = merged;
  }
  for t in rows.iter_mut().flatten() {
    t.sort_by_key(|x| rank(x));
    if t.len() == 3 && t[0] == "पुं" {
      *t = vec!["त्रिषु".into()];
    }
  }
  rows
}

/// The word of vidyut's a table's analysis is about: same stem (and root, for homonyms) or root.
fn same_word<'w, 'a>(words: &'w mut [Found<'a>], f: &FormAnalysis) -> Option<&'w mut Found<'a>> {
  let root_is = |w: &Found, r: &str| w.root.as_deref().is_some_and(|x| bare_root(x) == r);
  let i = if f.source == "heritage_conj" {
    words
      .iter()
      .position(|w| w.kind == Kind::Verb && w.lemma == f.lemma)
      // गत्वा: listed by Heritage under its root
      .or_else(|| {
        words.iter().position(|w| {
          w.kind == Kind::Avyaya && root_is(w, &f.lemma) && f.analysis.contains("अव्यय")
        })
      })
  } else {
    let same = |w: &Found| w.kind != Kind::Verb && w.lemma == f.lemma;
    words
      .iter()
      .position(|w| {
        same(w)
          && match &f.root {
            Some(r) => root_is(w, r),
            None => w.root.is_none(),
          }
      })
      .or_else(|| words.iter().position(same))
  };
  i.map(|i| &mut words[i])
}

fn collect<'a>(vidyut: &'a [PadaInfo], tables: &'a [FormAnalysis], q: &str) -> Vec<Found<'a>> {
  let mut words: Vec<Found> = Vec::new();
  for a in vidyut {
    let key = format!("{:?}|{}|{:?}|{:?}", a.kind, a.lemma, a.dhatu, a.krt);
    if let Some(w) = words.iter_mut().find(|w| w.key == key) {
      w.vidyut.push(a);
      continue;
    }
    words.push(Found {
      key,
      kind: kind_of(a.kind),
      lemma: a.lemma.clone(),
      root: a.krt.as_ref().and(a.dhatu.clone()),
      krt: a.krt.clone(),
      form: None,
      vidyut: vec![a],
      tables: vec![],
    });
  }
  for f in tables {
    if let Some(w) = same_word(&mut words, f) {
      w.tables.push(f);
      w.form.get_or_insert_with(|| f.form.clone());
      if w.root.is_none() {
        w.root = f.root.clone();
      }
      continue;
    }
    let verb = f.source == "heritage_conj";
    words.push(Found {
      key: format!("table|{verb}|{}|{:?}", f.lemma, f.root),
      kind: if verb { Kind::Verb } else { Kind::Noun },
      lemma: f.lemma.clone(),
      root: f.root.clone(),
      krt: None,
      form: Some(f.form.clone()),
      vidyut: vec![],
      tables: vec![f],
    });
  }
  // The word as its own stem says nothing new.
  words.retain(|w| !w.tables.is_empty() || w.kind == Kind::Verb || w.krt.is_some() || w.lemma != q);
  // Words vidyut and a table agree on come first, then vidyut's order (likeliest first).
  let curated = |w: &Found| {
    w.tables
      .first()
      .is_some_and(|t| t.source == "ashtadhyayi_shabda")
  };
  let tier = |w: &Found| match (w.vidyut.is_empty(), w.tables.is_empty()) {
    (true, _) => 2 - curated(w) as usize,
    (_, true) => 2,
    _ => !(w.kind == Kind::Verb || curated(w)) as usize,
  };
  let place = |w: &Found| {
    let v = w
      .vidyut
      .first()
      .and_then(|a| vidyut.iter().position(|x| std::ptr::eq(x, *a)));
    let t = w
      .tables
      .first()
      .and_then(|a| tables.iter().position(|x| std::ptr::eq(x, *a)));
    v.into_iter().chain(t).min()
  };
  words.sort_by_key(|w| (tier(w), place(w)));
  words
}

/// The page with all forms of what an analysis is of, `form` marked in it.
pub fn forms_route(s: &Store, a: &PadaInfo, form: Option<&str>) -> Option<Route> {
  let mark = form.map(String::from);
  match a.word.as_ref()? {
    WordSpec::Subanta { stem, linga, .. } => Some(Route::Noun {
      stem: stem.clone(),
      linga: *linga,
      tab: NounTab::Forms,
      mark,
    }),
    WordSpec::Tinanta { dhatu, prayoga, .. } => Some(Route::Dhatu {
      id: s.dhatu_by_number(&dhatu.code).ok()??,
      tab: DhatuTab::Tinanta,
      prayoga: *prayoga,
      sanadi: dhatu.sanadi.clone(),
      upasargas: dhatu.upasargas.clone(),
      work: None,
      mark,
    }),
    _ => None,
  }
}

fn vidyut_source(s: &Store, all: &[&PadaInfo], form: Option<&str>) -> Source {
  let derive = all.iter().filter_map(|a| {
    let spec = a.word.clone()?;
    Some((labels::tags(a).join(" · "), Route::derive(spec, form)))
  });
  Source::Vidyut {
    derive: derive.collect(),
    forms: all.iter().find_map(|a| forms_route(s, a, form)),
  }
}

/// A word's lines. Sources whose readings are among another's share its line.
fn lines(s: &Store, w: &Found, form: Option<&str>) -> Vec<Line> {
  // the readings of each source: all of a line's, and how many of them a source has
  struct Draft {
    readings: Vec<Vec<String>>,
    /// (order, how many, source)
    sources: Vec<(usize, usize, Source)>,
  }
  let table = |f: &FormAnalysis| {
    let curated = f.source == "ashtadhyayi_shabda";
    let source = Source::Table {
      name: if curated {
        "Aṣṭādhyāyī"
      } else {
        "Heritage"
      },
      curated,
      part: None,
      to: f.paradigm_ids.first().map(|id| Route::Paradigm {
        id: *id,
        mark: Some(f.form.clone()),
      }),
    };
    (if curated { 1 } else { 2 }, source)
  };
  let owned = |a: &&PadaInfo| labels::tags(a).iter().map(|t| t.to_string()).collect();
  let mut drafts: Vec<Draft> = Vec::new();
  let mut nominal: Vec<(Vec<Vec<String>>, usize, Source)> = Vec::new();
  if !w.vidyut.is_empty() {
    let r: Vec<Vec<String>> = w.vidyut.iter().map(owned).collect();
    let source = vidyut_source(s, &w.vidyut, form);
    if w.kind == Kind::Noun {
      nominal.push((r, 0, source));
    } else {
      let n = r.len();
      drafts.push(Draft {
        readings: r,
        sources: vec![(0, n, source)],
      });
    }
  }
  for f in &w.tables {
    let (order, source) = table(f);
    match table_readings(&f.analysis) {
      Some(r) => nominal.push((r, order, source)),
      None => drafts.push(Draft {
        readings: f
          .analysis
          .split("; ")
          .map(|r| r.split(" · ").map(String::from).collect())
          .collect(),
        sources: vec![(order, usize::MAX, source)],
      }),
    }
  }
  nominal.sort_by_key(|n| std::cmp::Reverse(n.0.len()));
  let first = drafts.len();
  for (readings, order, source) in nominal {
    let own: HashSet<&Vec<String>> = readings.iter().collect();
    let n = own.len();
    let home = drafts[first..]
      .iter_mut()
      .find(|d| own.iter().all(|r| d.readings.contains(r)));
    match home {
      Some(d) => d.sources.push((order, n, source)),
      None => drafts.push(Draft {
        readings,
        sources: vec![(order, n, source)],
      }),
    }
  }
  // what more sources give first
  drafts.sort_by_key(|d| std::cmp::Reverse(d.sources.len()));
  let line = |mut d: Draft| {
    let size = d.readings.iter().collect::<HashSet<_>>().len();
    d.sources.sort_by_key(|x| x.0);
    Line {
      readings: compact(&d.readings),
      sources: d
        .sources
        .into_iter()
        .map(|(_, n, mut source)| {
          if let Source::Table { part, .. } = &mut source
            && n < size
          {
            *part = Some(format!("{n} of {size}"));
          }
          source
        })
        .collect(),
    }
  };
  drafts.into_iter().map(line).collect()
}

/// Words shown before the rest folds away.
const LIMIT: usize = 4;

/// The card of a searched word; none when the grammar and the tables have nothing to say on it.
pub fn card(s: &Store, q: &str, vidyut: &[PadaInfo], tables: &[FormAnalysis]) -> Option<Card> {
  let words = collect(vidyut, tables, q);
  // Kvip nouns (राम् ← रम्): grammatical, hardly ever meant
  let rare = |w: &Found| w.tables.is_empty() && matches!(w.krt.as_deref(), Some("क्विप्" | "क्व्प्"));
  let all: HashSet<String> = vidyut
    .iter()
    .map(|a| format!("{:?}|{}|{:?}|{:?}", a.kind, a.lemma, a.dhatu, a.krt))
    .collect();
  let (likely, unlikely): (Vec<Found>, Vec<Found>) = words.into_iter().partition(|w| !rare(w));
  // Only rare readings left: the word is its own stem (च), and they would mislead.
  if likely.is_empty() && unlikely.len() < all.len() {
    return None;
  }
  let n = if likely.is_empty() {
    unlikely.len()
  } else {
    likely.len()
  };
  let words: Vec<Found> = likely.into_iter().chain(unlikely).collect();
  if words.is_empty() {
    return None;
  }
  let typed = has_devanagari(q).then(|| q.to_string());
  let mut spelled: Vec<&String> = tables.iter().map(|f| &f.form).collect();
  spelled.sort();
  spelled.dedup();
  // Latin can stand for several words (rama: राम, रम): each then names its form
  let form = match spelled[..] {
    [] => typed,
    [one] => Some(one.clone()),
    _ => None,
  };
  let words: Vec<Word> = words
    .into_iter()
    .map(|w| Word {
      lines: lines(s, &w, form.as_deref().or(w.form.as_deref())),
      kind: w.kind,
      form: w.form.filter(|_| form.is_none()),
      lemma: w.lemma,
      root: w.root,
      krt: w.krt,
    })
    .collect();
  Some(Card {
    form,
    likely: n.min(LIMIT),
    words,
  })
}

/// Whether what a form can be is worth showing over its entry (`PadaKind` of none: no analysis).
pub fn shows_origin(a: &PadaInfo) -> bool {
  // an intensive root behind an ordinary word is a feat of the grammar, not where it comes from
  a.kind != PadaKind::Tinanta
    && a.krt.is_some()
    && a.dhatu.as_ref().is_some_and(|d| !d.contains("यङ्"))
}

#[cfg(test)]
mod tests {
  use super::*;

  fn said(r: &[Terms]) -> String {
    let one = |t: &Terms| t.iter().map(|a| a.join("/")).collect::<Vec<_>>().join(" ");
    r.iter().map(one).collect::<Vec<_>>().join("; ")
  }

  #[test]
  fn readings_are_joined() {
    let r =
      table_readings("पुमान् · प्रथमा · द्वौ; पुमान् · द्वितीया · द्वौ; नपुंसकम् · प्रथमा · एकः").unwrap();
    assert_eq!(said(&compact(&r)), "पुं प्रथमा/द्वितीया द्वि॰; नपुं प्रथमा एक॰");
    let r = table_readings("Any · सर्वम् · तृतीया · एकः").unwrap();
    assert_eq!(said(&compact(&r)), "त्रिषु तृतीया एक॰");
    assert!(table_readings("गणः १ · लट् · परस्मैपदे · प्रथम · एकः").is_none());
  }
}
