//! One word, in short, for a panel beside what is being read: what form it is, and the
//! dictionaries on it, one at a time (the website's `word-details.tsx`, `dictionary-panel.tsx`).

use super::*;
use crate::cards;
use crate::labels;
use sans_dict::vidyut::kosha::PadaInfo;
use sans_dict::vidyut::prakriya;
use std::collections::HashSet;

/// `अनु + शुच् + णिच्` → its upasargas and root, as dictionaries write them.
fn root_parts(label: &str) -> Vec<String> {
  label
    .split(" + ")
    .filter(|p| !p.is_empty() && !matches!(*p, "णिच्" | "सन्" | "यङ्" | "यङ्लुक्"))
    .map(|p| if p == "आङ्" { "आ" } else { p }.to_string())
    .collect()
}

/// The headwords to try for an analysis, in order: the stem, the prefixed root, the bare root.
fn heads_of(a: &PadaInfo) -> Vec<String> {
  let verb = a.kind == PadaKind::Tinanta;
  let root = root_parts(if verb {
    &a.lemma
  } else {
    a.dhatu.as_deref().unwrap_or("")
  });
  let mut out = Vec::new();
  if !verb {
    out.push(a.lemma.clone());
  }
  if root.len() > 1 {
    let joined = prakriya::join_root(&root)
      .ok()
      .and_then(|j| j.into_iter().next());
    out.extend(joined.map(|j| j.replace(' ', "")));
  }
  if verb || cards::shows_origin(a) {
    out.extend(root.into_iter().next_back());
  }
  out
}

/// Whether an article is on a word of this class (या the root for याति, या the noun for याम्):
/// roots open with `cl. 2. P.` (MW) or `2 P.`, `I. 1 P.` (Apte), indeclinables with `ind.`.
fn is_kin(e: &EntryBlock, kind: Option<Kind>) -> bool {
  let start: String = e
    .senses
    .first()
    .map(|s| s.text.chars().take(160).collect())
    .unwrap_or_default();
  if kind == Some(Kind::Avyaya) {
    return start.contains("ind.");
  }
  let class = |t: &str| t.trim_start().starts_with(|c: char| c.is_ascii_digit());
  let voice = |t: &str| {
    let t = t
      .trim_start_matches(|c: char| c.is_ascii_digit())
      .trim_start();
    t.starts_with("P.") || t.starts_with("A.") || t.starts_with("U.") || t.starts_with("Ā")
  };
  let apte = start
    .trim_start_matches(|c: char| !c.is_alphanumeric())
    .trim_start_matches(['I', 'V', 'X', '.', ' ']);
  let root = start.split("cl.").skip(1).any(class)
    || start.split("Nom.").skip(1).any(|t| {
      let t = t.trim_start();
      t.starts_with('P') || t.starts_with('Ā')
    })
    || (class(apte) && voice(apte));
  root == (kind == Some(Kind::Verb))
}

struct Head {
  text: String,
  /// The entries headed by it, by work
  works: Vec<(Dictionary, Vec<EntryBlock>)>,
}

fn look_up(s: &Store, text: &str, works: Option<Vec<i64>>, kind: Option<Kind>) -> Head {
  let found = s
    .search(text, false, works, 20)
    .map(|r| r.groups)
    .unwrap_or_default();
  let works = found.into_iter().filter_map(|g| {
    let exact = g.entries.into_iter().filter(|h| h.match_kind == "exact");
    let (kin, other): (Vec<_>, Vec<_>) = exact
      .map(|h| entry::block(s, h.entry))
      .partition(|e| is_kin(e, kind));
    let all: Vec<EntryBlock> = kin.into_iter().chain(other).collect();
    (!all.is_empty()).then_some((g.dictionary, all))
  });
  Head {
    text: text.to_string(),
    works: works.collect(),
  }
}

pub(super) fn page(s: &Store, w: &WordView, works: Option<Vec<i64>>) -> Result<Page, String> {
  let text = w.text.trim();
  let known = s.word(text).ok();
  let part = known.as_ref().map(|k| &k.word);
  // homonymous roots give the same form again and again: each stem and place once
  let mut seen = HashSet::new();
  let analyses: Vec<&PadaInfo> = part
    .iter()
    .flat_map(|p| &p.analyses)
    .filter(|a| seen.insert((a.lemma.clone(), labels::tags(a))))
    .collect();
  let place = |a: &PadaInfo| (a.lemma.clone(), labels::tags(a));
  let picked = w.pick.as_ref().and_then(|k| {
    let all = part?.analyses.iter().find(|a| a.key == *k)?;
    analyses.iter().find(|a| place(a) == place(all))
  });
  let a = picked.or(analyses.first()).copied();
  let kind = a.map(|a| kind_of(a.kind));

  // where to look: the word itself when it may be a stem, and what it is a form of (a few forms are
  // headwords of some work too: they come last)
  let stem = !w.read
    && w.pick.is_none()
    && (analyses.is_empty() || analyses.iter().any(|a| a.lemma == text || a.is_bare_stem()));
  let mut names: Vec<String> = Vec::new();
  if stem || a.is_none() {
    names.push(text.to_string());
  }
  names.extend(a.map(heads_of).unwrap_or_default());
  names.push(text.to_string());
  if let Some(split) = known.as_ref().and_then(|k| k.split.as_ref()) {
    names.extend(split.parts.iter().map(|p| {
      let stem = p.analyses.first().filter(|a| a.kind != PadaKind::Tinanta);
      stem.map_or(p.text.clone(), |a| a.lemma.clone())
    }));
  }
  let mut once = HashSet::new();
  names.retain(|n| !n.is_empty() && once.insert(n.clone()));
  let heads: Vec<Head> = std::thread::scope(|t| {
    let jobs: Vec<_> = names
      .iter()
      .map(|n| {
        let works = works.clone();
        t.spawn(move || look_up(s, n, works, kind))
      })
      .collect();
    jobs.into_iter().filter_map(|j| j.join().ok()).collect()
  });
  // The word is a headword as it stands: what else its letters can be is no news.
  let own = stem
    && heads
      .first()
      .is_some_and(|h| h.text == text && !h.works.is_empty());

  let at = |pick: Option<String>, head: Option<String>, work: Option<i64>| {
    Route::Word(WordView {
      text: w.text.clone(),
      pick,
      read: w.read,
      head,
      work,
    })
  };
  let mut blocks = vec![Block::Title {
    text: text.to_string(),
    sub: match a {
      Some(a) if !own => {
        let from = match (&a.dhatu, &a.krt) {
          (Some(d), Some(k)) if cards::shows_origin(a) => format!(" ← {d} + {k}"),
          _ => String::new(),
        };
        let what = if a.kind == PadaKind::Tinanta {
          "root"
        } else {
          "from"
        };
        if a.lemma == text && from.is_empty() {
          String::new()
        } else {
          format!("{what} {}{from}", a.lemma)
        }
      }
      _ => String::new(),
    },
    tags: vec![],
  }];
  if let Some(a) = a {
    if !own {
      blocks.push(Block::Features(labels::plain_features(a)));
    }
    let mut acts = Vec::new();
    if let Some(r) = cards::forms_route(s, a, Some(text)) {
      let l = if a.kind == PadaKind::Tinanta {
        "Conjugation"
      } else {
        "Declension"
      };
      acts.push((Act::Forms, l.to_string(), r));
    }
    if let Some(spec) = a.word.clone().filter(|_| !own) {
      acts.push((
        Act::Derive,
        "Derivation".into(),
        Route::derive(spec, Some(text)),
      ));
    }
    acts.push((Act::Search, "Search".into(), Route::search(text)));
    blocks.push(Block::Actions(acts));
    let others: Vec<Choice> = analyses
      .iter()
      .enumerate()
      .filter(|(i, x)| (own || !std::ptr::eq(**x, a)) && (!own || x.lemma != text || *i > 0))
      .take(12)
      .map(|(_, x)| {
        // (the first is shown by asking for it as a form, not as the headword)
        let to = match at(Some(x.key.clone()), None, w.work) {
          Route::Word(v) if own => Route::Word(WordView { read: true, ..v }),
          r => r,
        };
        Choice::new(x.lemma.clone(), false, to).hint(labels::tags(x).join(" "))
      })
      .collect();
    if !others.is_empty() {
      blocks.push(Block::Fold {
        label: if own {
          "Also a form of other words".into()
        } else {
          format!(
            "It could also be {} other form{}",
            others.len(),
            if others.len() > 1 { "s" } else { "" }
          )
        },
        chosen: String::new(),
        groups: vec![(String::new(), others)],
      });
    }
  } else {
    let sanskrit = sans_dict::translit::has_devanagari(text);
    if let Some(split) = known.as_ref().and_then(|k| k.split.as_ref()) {
      blocks.push(Block::Parts {
        word: text.to_string(),
        parts: split.parts.iter().map(|p| p.text.clone()).collect(),
      });
    } else if sanskrit && !own {
      blocks.push(Block::Note(
        "The grammar does not make this form: a name, a phrase, or a part of a word.".into(),
      ));
    }
    blocks.push(Block::Actions(vec![(
      Act::Search,
      "Search".into(),
      Route::search(text),
    )]));
  }

  // the reader's pick, else the first headword the dictionaries have
  let shown = heads
    .iter()
    .position(|h| Some(&h.text) == w.head.as_ref())
    .or_else(|| heads.iter().position(|h| !h.works.is_empty()));
  if heads.len() > 1 && heads.iter().any(|h| !h.works.is_empty()) {
    let items = heads
      .iter()
      .enumerate()
      .filter(|(_, h)| !h.works.is_empty())
      .map(|(i, h)| {
        Choice::new(
          h.text.clone(),
          Some(i) == shown,
          at(w.pick.clone(), Some(h.text.clone()), w.work),
        )
      })
      .collect::<Vec<_>>();
    if items.len() > 1 {
      blocks.push(Block::Choices {
        label: String::new(),
        style: Style::Segment,
        items,
      });
    }
  }
  match shown
    .and_then(|i| heads.into_iter().nth(i))
    .filter(|h| !h.works.is_empty())
  {
    Some(h) => {
      let open = h
        .works
        .iter()
        .position(|x| Some(x.0.id) == w.work)
        .unwrap_or(0);
      if h.works.len() > 1 {
        blocks.push(Block::Choices {
          label: String::new(),
          style: Style::Chips,
          items: h
            .works
            .iter()
            .enumerate()
            .map(|(i, (d, _))| {
              Choice::new(
                d.short_name.clone(),
                i == open,
                at(w.pick.clone(), Some(h.text.clone()), Some(d.id)),
              )
            })
            .collect(),
        });
      }
      if let Some((d, entries)) = h.works.into_iter().nth(open) {
        let n = entries.len() as i64;
        entry::card(&mut blocks, d, entries, n);
      }
    }
    None => blocks.push(Block::Note(
      "Not a headword of the dictionaries searched.".into(),
    )),
  }
  Ok(Page::new(text, blocks))
}
