//! The app's screens without the UI: a [`Route`] says what is shown, [`load`] makes its [`Page`], a
//! list of [`Block`]s. Pure functions of the data, run off the UI thread and tested without a
//! window. Controls (tabs, gender, voice …) are links to other routes, so back and forward work
//! everywhere.

use crate::labels;
use crate::store::Store;
use crate::types::*;
use sans_dict::vidyut::kosha::{PadaInfo, PadaKind};
use sans_dict::vidyut::prakriya::{self, *};
use sans_dict::vidyut::{chandas, sandhi};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DhatuTab {
  Tinanta,
  Krdanta,
  Works,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Route {
  Home,
  Search {
    q: String,
    english: bool,
  },
  Entry(i64),
  /// The list of works
  Works,
  /// A work, at the entry with this seq
  Work {
    dict: i64,
    seq: i64,
  },
  Sutra(String),
  Dhatu {
    id: i64,
    tab: DhatuTab,
    prayoga: PrayogaId,
    sanadi: Vec<SanadiId>,
    upasargas: Vec<String>,
  },
  Paradigm(i64),
  /// Declension of a stem
  Noun {
    stem: StemArgs,
    linga: LingaId,
    taddhita: bool,
  },
  /// Step-by-step derivation
  Derive(WordSpec),
  /// Sandhi splits of a word or phrase
  Split(String),
  /// Words joined by sandhi
  Join(String),
  /// A passage, word by word
  Cheda(String),
  Chandas(String),
  Meters,
  About,
}

/// The parts of the app (its sidebar).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
  Search,
  Works,
  Sutras,
  Dhatus,
  Nouns,
  Sandhi,
  Cheda,
  Chandas,
  About,
}

impl Route {
  pub fn dhatu(id: i64) -> Route {
    Route::Dhatu {
      id,
      tab: DhatuTab::Tinanta,
      prayoga: PrayogaId::Kartari,
      sanadi: vec![],
      upasargas: vec![],
    }
  }
  pub fn noun(stem: &str, linga: LingaId) -> Route {
    Route::Noun {
      stem: StemArgs::Basic { stem: stem.into() },
      linga,
      taddhita: false,
    }
  }
  pub fn search(q: impl Into<String>) -> Route {
    Route::Search {
      q: q.into(),
      english: false,
    }
  }
  pub fn section(&self) -> Section {
    match self {
      Route::Home | Route::Search { .. } | Route::Entry(_) | Route::Paradigm(_) => Section::Search,
      Route::Works | Route::Work { .. } => Section::Works,
      Route::Sutra(_) => Section::Sutras,
      Route::Dhatu { .. } => Section::Dhatus,
      Route::Noun { .. } => Section::Nouns,
      Route::Derive(WordSpec::Tinanta { .. } | WordSpec::Dhatu { .. }) => Section::Dhatus,
      Route::Derive(WordSpec::Vakya { .. }) => Section::Sandhi,
      Route::Derive(_) => Section::Nouns,
      Route::Split(_) | Route::Join(_) => Section::Sandhi,
      Route::Cheda(_) => Section::Cheda,
      Route::Chandas(_) | Route::Meters => Section::Chandas,
      Route::About => Section::About,
    }
  }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
  Verb,
  Noun,
  Avyaya,
}

#[derive(Clone, Debug)]
pub struct Choice {
  pub label: String,
  pub on: bool,
  pub to: Route,
}

#[derive(Clone, Debug, Default)]
pub struct Cell {
  pub forms: Vec<String>,
  pub to: Option<Route>,
}

#[derive(Clone, Debug)]
pub struct Word {
  pub text: String,
  pub known: bool,
  pub kind: Option<Kind>,
  /// The stem or root, and its features
  pub lemma: String,
  pub detail: String,
  /// Other analyses than the one shown
  pub others: usize,
  pub to: Route,
}

#[derive(Clone, Debug)]
pub struct EntryBlock {
  pub entry: Entry,
  /// `exact` | `form` | `fuzzy` | `prefix` | `fulltext`
  pub match_kind: Option<&'static str>,
  pub snippet: Option<String>,
  /// Structured extras its senses do not show: (label, text)
  pub extra: Vec<(String, String)>,
  /// Cut short in a list: the entry's own page has all of it
  pub cut: bool,
}

#[derive(Clone, Debug)]
pub enum Block {
  Title {
    text: String,
    sub: String,
    tags: Vec<String>,
  },
  Heading {
    text: String,
    hint: String,
  },
  Note(String),
  Error(String),
  Choices {
    label: String,
    items: Vec<Choice>,
  },
  Links {
    label: String,
    items: Vec<(String, Route)>,
  },
  /// Jump to a block of this page: (label, count, block index)
  Jump(Vec<(String, i64, usize)>),
  Work {
    dict: Dictionary,
    shown: usize,
    total: i64,
  },
  Entry(Box<EntryBlock>),
  /// What a form can be
  Analysis {
    kind: Kind,
    lemma: String,
    root: Option<String>,
    detail: String,
    source: String,
    to: Option<Route>,
    lookup: Route,
  },
  Table {
    title: String,
    hint: String,
    cols: Vec<String>,
    rows: Vec<(String, Vec<Cell>)>,
  },
  /// A line of verse: (syllable, guru)
  Scan {
    syllables: Vec<(String, bool)>,
    ganas: String,
    matras: i32,
  },
  Step {
    n: usize,
    code: String,
    rule: String,
    terms: Vec<(String, bool)>,
    to: Option<Route>,
  },
  Reading {
    words: Vec<Word>,
    share: Option<f32>,
  },
}

#[derive(Clone, Debug, Default)]
pub struct Page {
  pub title: String,
  pub blocks: Vec<Block>,
}

/// Entries of one work shown in a search.
const PER_WORK: usize = 20;
/// An entry longer than this is cut in lists (bytes of its senses' HTML).
const CUT: usize = 2400;
/// Longest passage Cheda reads here.
pub const MAX_PASSAGE: usize = 12_000;

pub const UPASARGAS: [&str; 22] = [
  "प्र",
  "परा",
  "अप",
  "सम्",
  "अनु",
  "अव",
  "निस्",
  "निर्",
  "दुस्",
  "दुर्",
  "वि",
  "आ",
  "नि",
  "अधि",
  "अपि",
  "अति",
  "सु",
  "उत्",
  "अभि",
  "प्रति",
  "परि",
  "उप",
];

fn heading(text: impl Into<String>, hint: impl Into<String>) -> Block {
  Block::Heading {
    text: text.into(),
    hint: hint.into(),
  }
}

/// Makes the page of a route. `works`: the works search looks in (all when `None`).
pub fn load(store: &Store, route: &Route, works: Option<Vec<i64>>) -> Page {
  let route = route.clone();
  // vidyut is given whatever was typed: a panic there is that page's error, not the app's end.
  let made = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| page(store, &route, works)));
  match made {
    Ok(Ok(p)) => p,
    Ok(Err(e)) => Page {
      title: String::new(),
      blocks: vec![Block::Error(e)],
    },
    Err(_) => Page {
      title: String::new(),
      blocks: vec![Block::Error("This could not be worked out.".into())],
    },
  }
}

fn page(s: &Store, route: &Route, works: Option<Vec<i64>>) -> Result<Page, String> {
  let db = |e: rusqlite::Error| format!("The dictionary data could not be read: {e}");
  match route {
    Route::Home | Route::Works | Route::About => Ok(Page::default()),
    Route::Search { q, english } => search(s, q, *english, works).map_err(db),
    Route::Entry(id) => {
      let e = s.entry(*id).map_err(db)?.ok_or("No such entry")?;
      let d = s
        .dictionary(e.dictionary_id)
        .cloned()
        .ok_or("No such work")?;
      let title = e.headword.clone();
      let here = Route::Work {
        dict: d.id,
        seq: e.seq,
      };
      Ok(Page {
        title,
        blocks: vec![
          Block::Work {
            shown: 1,
            total: 1,
            dict: d,
          },
          entry_block(s, e, None, None, false),
          Block::Links {
            label: String::new(),
            items: vec![("In the book, among its neighbours".into(), here)],
          },
        ],
      })
    }
    Route::Work { dict, seq } => {
      let d = s.dictionary(*dict).cloned().ok_or("No such work")?;
      let item = s.browse(d.id, *seq, *seq + 1).map_err(db)?;
      let mut blocks = Vec::new();
      if let Some(i) = item.first()
        && let Some(e) = s.entry(i.id).map_err(db)?
      {
        blocks.push(entry_block(s, e, None, None, false));
      }
      Ok(Page {
        title: d.name.clone(),
        blocks,
      })
    }
    Route::Sutra(id) => {
      let d = s.sutra(id).map_err(db)?.ok_or("No such sūtra")?;
      let n = |x: &Sutra| format!("{}.{}.{}", x.adhyaya, x.pada, x.num);
      let mut items = Vec::new();
      if let Some(p) = &d.prev {
        items.push((format!("← {} {}", n(p), p.text), Route::Sutra(p.id.clone())));
      }
      if let Some(x) = &d.next {
        items.push((format!("{} {} →", n(x), x.text), Route::Sutra(x.id.clone())));
      }
      let mut blocks = vec![
        Block::Title {
          text: d.sutra.text.clone(),
          sub: format!("सूत्रम् {}", n(&d.sutra)),
          tags: vec![],
        },
        Block::Links {
          label: String::new(),
          items,
        },
      ];
      works_blocks(s, d.works, &mut blocks);
      Ok(Page {
        title: format!("{} {}", n(&d.sutra), d.sutra.text),
        blocks,
      })
    }
    Route::Dhatu {
      id,
      tab,
      prayoga,
      sanadi,
      upasargas,
    } => dhatu(s, *id, *tab, *prayoga, sanadi, upasargas),
    Route::Paradigm(id) => {
      let p = s.paradigm(*id).map_err(db)?.ok_or("No such table")?;
      Ok(Page {
        title: p.lemma.clone(),
        blocks: paradigm(s, &p).map_err(db)?,
      })
    }
    Route::Noun {
      stem,
      linga,
      taddhita,
    } => noun(s, stem, *linga, *taddhita),
    Route::Derive(spec) => derive(spec),
    Route::Split(t) => split(s, t),
    Route::Join(t) => join(t),
    Route::Cheda(t) => cheda(s, t),
    Route::Chandas(t) => verse(t),
    Route::Meters => Ok(meters()),
  }
}

// ---- entries ----

/// Fields of `data` the work's senses already print (`IN_SENSES` of the website's
/// `entry-data.tsx`: keep in step).
fn in_senses(slug: &str) -> &'static [&'static str] {
  match slug {
    "amarakosha" => &["synonyms", "refs"],
    "abhidhanachintamani" => &["synonyms", "section"],
    "abhidhanaratnamala" => &["verses"],
    "akhyatachandrika" => &["synonyms", "ref"],
    "indowordnet" => &["pos", "en", "sa", "hi", "link_type"],
    "rv-padapatha" => &["locations"],
    "sutrartha-en" => &[
      "padaccheda",
      "anuvrtti",
      "adhikara",
      "type",
      "full_sutra",
      "sk",
      "lsk",
      "artha_en",
    ],
    "dhatupatha" => &[
      "number",
      "gana",
      "pada",
      "it",
      "artha",
      "artha_en",
      "artha_hi",
      "karma",
      "sk",
      "lsk",
      "upasargas",
    ],
    _ => &[],
  }
}

fn field_label(key: &str) -> String {
  match key {
    "antarganas" => "Sub-gaṇa".into(),
    "members" => "Members".into(),
    "page" => "Printed page".into(),
    "tags" => "Root type".into(),
    _ => {
      let words = key.replace('_', " ");
      let mut c = words.chars();
      c.next()
        .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
        .unwrap_or_default()
    }
  }
}

fn value_text(v: &serde_json::Value) -> String {
  use serde_json::Value as V;
  match v {
    V::Null => String::new(),
    V::Bool(b) => if *b { "Yes" } else { "No" }.into(),
    V::Number(n) => n.to_string(),
    V::String(s) => s.trim().into(),
    V::Array(a) => {
      let nested = a.iter().any(|x| x.is_object() || x.is_array());
      let parts: Vec<String> = a.iter().map(value_text).filter(|t| !t.is_empty()).collect();
      parts.join(if nested { " · " } else { ", " })
    }
    V::Object(o) => {
      let parts = o
        .iter()
        .map(|(k, x)| (field_label(k), value_text(x)))
        .filter(|x| !x.1.is_empty());
      parts
        .map(|(k, t)| format!("{k} {t}"))
        .collect::<Vec<_>>()
        .join(", ")
    }
  }
}

fn extras(slug: &str, data: Option<&serde_json::Value>) -> Vec<(String, String)> {
  let Some(o) = data.and_then(|d| d.as_object()) else {
    return vec![];
  };
  let shown = in_senses(slug);
  o.iter()
    .filter(|(k, _)| !shown.contains(&k.as_str()))
    .map(|(k, v)| {
      // The Dhātupāṭha's tags also hold markers in Latin letters, internal to its site.
      let v = if slug == "dhatupatha" && k == "tags" {
        let deva =
          |t: &&serde_json::Value| t.as_str().is_some_and(sans_dict::translit::has_devanagari);
        v.as_array()
          .map(|a| a.iter().filter(deva).cloned().collect())
          .unwrap_or_default()
      } else {
        v.clone()
      };
      (field_label(k), value_text(&v))
    })
    .filter(|(_, t)| !t.is_empty())
    .collect()
}

fn entry_block(
  s: &Store,
  mut e: Entry,
  match_kind: Option<&'static str>,
  snippet: Option<String>,
  cut: bool,
) -> Block {
  let slug = s
    .dictionary(e.dictionary_id)
    .map(|d| d.slug.as_str())
    .unwrap_or("");
  let extra = extras(slug, e.data.as_ref());
  let mut was_cut = false;
  if cut {
    let mut n = 0;
    let keep = e
      .senses
      .iter()
      .take_while(|x| {
        let go = n < CUT;
        n += x.len();
        go
      })
      .count();
    was_cut = keep < e.senses.len();
    e.senses.truncate(keep);
  }
  Block::Entry(Box::new(EntryBlock {
    entry: e,
    match_kind,
    snippet,
    extra,
    cut: was_cut,
  }))
}

fn works_blocks(s: &Store, works: Vec<WorkEntries>, blocks: &mut Vec<Block>) {
  if works.len() > 1 {
    let at = blocks.len();
    let mut ix = at + 1;
    let mut jump = Vec::new();
    for w in &works {
      jump.push((w.dictionary.short_name.clone(), w.entries.len() as i64, ix));
      ix += 1 + w.entries.len();
    }
    blocks.push(Block::Jump(jump));
  }
  for w in works {
    let n = w.entries.len();
    blocks.push(Block::Work {
      dict: w.dictionary,
      shown: n,
      total: n as i64,
    });
    blocks.extend(
      w.entries
        .into_iter()
        .map(|e| entry_block(s, e, None, None, false)),
    );
  }
}

// ---- search ----

fn kind_of(k: PadaKind) -> Kind {
  match k {
    PadaKind::Tinanta => Kind::Verb,
    PadaKind::Subanta => Kind::Noun,
    PadaKind::Avyaya => Kind::Avyaya,
  }
}

/// The root of a kosha label to look up (`सम् + गम् + णिच्` → `गम्`).
fn bare_root(label: &str) -> String {
  label
    .split(" + ")
    .filter(|p| !matches!(*p, "णिच्" | "सन्" | "यङ्" | "यङ्लुक्"))
    .last()
    .unwrap_or(label)
    .to_string()
}

fn kosha_block(i: &PadaInfo) -> Block {
  let root = i.dhatu.as_ref().map(|d| match &i.krt {
    Some(k) => format!("{d} + {k}"),
    None => d.clone(),
  });
  Block::Analysis {
    kind: kind_of(i.kind),
    lookup: Route::search(if i.kind == PadaKind::Tinanta {
      bare_root(&i.lemma)
    } else {
      i.lemma.clone()
    }),
    lemma: i.lemma.clone(),
    root,
    detail: labels::features(i),
    source: "vidyut".into(),
    to: i.word.clone().map(Route::Derive),
  }
}

fn search(s: &Store, q: &str, english: bool, works: Option<Vec<i64>>) -> rusqlite::Result<Page> {
  let r = s.search(q, english, works, PER_WORK)?;
  let mut blocks = Vec::new();
  // What the form can be, a row per stem or root (and its gender), its readings together: vidyut's
  // likeliest, then the tables'. The rest comes after the entries.
  let mut rows: Vec<(String, Block)> = Vec::new();
  for i in &r.vidyut_forms {
    let key = format!(
      "{:?} {} {:?} {:?} {:?}",
      i.kind, i.lemma, i.dhatu, i.krt, i.linga
    );
    let gender = i
      .linga
      .map(|l| format!("{} · ", labels::linga(l)))
      .unwrap_or_default();
    match rows.iter_mut().find(|x| x.0 == key) {
      Some((_, Block::Analysis { detail, .. })) => {
        let f = labels::features(i);
        detail.push_str("; ");
        detail.push_str(f.strip_prefix(&gender).unwrap_or(&f));
      }
      _ => rows.push((key, kosha_block(i))),
    }
  }
  let mut rows: Vec<Block> = rows.into_iter().map(|x| x.1).collect();
  let tables = r.forms.iter().map(|f| Block::Analysis {
    kind: if f.source == "heritage_conj" {
      Kind::Verb
    } else {
      Kind::Noun
    },
    lemma: f.lemma.clone(),
    root: f.root.clone(),
    detail: f.analysis.clone(),
    source: labels::source(&f.source).into(),
    to: f.paradigm_ids.first().map(|id| Route::Paradigm(*id)),
    lookup: Route::search(f.lemma.clone()),
  });
  let mut more = rows.split_off(rows.len().min(2));
  rows.extend(tables);
  more.extend(rows.split_off(rows.len().min(4)));
  if !rows.is_empty() {
    let hint = match more.len() {
      0 => "what this form can be".to_string(),
      n => format!("what this form can be · {n} more at the end"),
    };
    blocks.push(heading("रूपविचारः", hint));
    blocks.extend(rows);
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
  if r.groups.is_empty() && r.did_you_mean.is_empty() {
    blocks.push(Block::Note(format!(
      "No entry for “{q}” in the chosen works."
    )));
  }
  if r.groups.len() > 1 {
    let mut ix = blocks.len() + 1;
    let mut jump = Vec::new();
    for g in &r.groups {
      jump.push((g.dictionary.short_name.clone(), g.total, ix));
      ix += 1 + g.entries.len();
    }
    blocks.push(Block::Jump(jump));
  }
  for g in r.groups {
    blocks.push(Block::Work {
      shown: g.entries.len(),
      total: g.total,
      dict: g.dictionary,
    });
    blocks.extend(
      g.entries
        .into_iter()
        .map(|h| entry_block(s, h.entry, Some(h.match_kind), h.snippet, true)),
    );
  }
  if !more.is_empty() {
    blocks.push(heading("अन्ये रूपविचाराः", "other readings of this form"));
    blocks.extend(more);
  }
  Ok(Page {
    title: q.to_string(),
    blocks,
  })
}

// ---- inflection tables ----

fn paradigm(s: &Store, p: &Paradigm) -> rusqlite::Result<Vec<Block>> {
  let t =
    |v: &serde_json::Value, k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
  let mut tags: Vec<String> = p.label.iter().cloned().collect();
  tags.extend(p.root.iter().map(|r| format!("धातुः {r}")));
  let mut blocks = vec![Block::Title {
    text: p.lemma.clone(),
    sub: labels::source(&p.source).into(),
    tags,
  }];
  let same = s.paradigms_of(p.root.as_deref().unwrap_or(&p.lemma))?;
  if same.len() > 1 {
    let name = |x: &ParadigmSummary| {
      let l = x
        .label
        .as_deref()
        .map(|l| format!(" · {l}"))
        .unwrap_or_default();
      format!("{}{l}", x.lemma)
    };
    let items = same
      .iter()
      .take(24)
      .map(|x| Choice {
        label: name(x),
        on: x.id == p.id,
        to: Route::Paradigm(x.id),
      })
      .collect();
    blocks.push(Block::Choices {
      label: "Tables".into(),
      items,
    });
  }
  let mut group = String::new();
  for tab in p.tables.as_array().into_iter().flatten() {
    let g = t(tab, "group");
    if !g.is_empty() && g != group {
      blocks.push(heading(g.clone(), ""));
      group = g;
    }
    if let Some(list) = tab.get("list").and_then(|l| l.as_array()) {
      let forms = |it: &serde_json::Value| -> Vec<String> {
        it.get("forms")
          .and_then(|f| f.as_array())
          .into_iter()
          .flatten()
          .filter_map(|x| x.as_str())
          .map(String::from)
          .collect()
      };
      let rows = list
        .iter()
        .map(|it| {
          let fs = forms(it);
          let to = fs.first().map(|f| Route::search(f.clone()));
          (t(it, "label"), vec![Cell { forms: fs, to }])
        })
        .collect();
      blocks.push(Block::Table {
        title: t(tab, "title"),
        hint: String::new(),
        cols: vec![],
        rows,
      });
      continue;
    }
    let strs = |v: Option<&serde_json::Value>| -> Vec<String> {
      v.and_then(|c| c.as_array())
        .into_iter()
        .flatten()
        .filter_map(|x| x.as_str())
        .map(String::from)
        .collect()
    };
    let rows = tab
      .get("rows")
      .and_then(|r| r.as_array())
      .into_iter()
      .flatten()
      .map(|r| {
        let cells = r
          .get("cells")
          .and_then(|c| c.as_array())
          .into_iter()
          .flatten();
        (
          t(r, "label"),
          cells
            .map(|c| Cell {
              forms: strs(Some(c)),
              to: None,
            })
            .collect(),
        )
      })
      .collect();
    blocks.push(Block::Table {
      title: t(tab, "title"),
      hint: t(tab, "label"),
      cols: strs(tab.get("cols")),
      rows,
    });
    if let Some(n) = tab.get("note") {
      let plain = crate::markup::plain(&value_text(n));
      if !plain.is_empty() {
        blocks.push(Block::Note(plain));
      }
    }
  }
  Ok(blocks)
}

// ---- roots ----

fn dhatu(
  s: &Store,
  id: i64,
  tab: DhatuTab,
  prayoga: PrayogaId,
  sanadi: &[SanadiId],
  upasargas: &[String],
) -> Result<Page, String> {
  let d = s
    .dhatu(id)
    .map_err(|e| e.to_string())?
    .ok_or("No such root")?;
  let x = &d.dhatu;
  let to = |tab, prayoga, sanadi: Vec<SanadiId>, upasargas: Vec<String>| Route::Dhatu {
    id,
    tab,
    prayoga,
    sanadi,
    upasargas,
  };
  let mut tags = vec![format!("{} {}", x.number, labels::gana(x.gana))];
  tags.extend(
    x.pada
      .as_deref()
      .map(labels::root_pada)
      .filter(|p| !p.is_empty())
      .map(String::from),
  );
  tags.extend(x.it.clone().filter(|t| !t.is_empty()));
  let mut blocks = vec![Block::Title {
    text: if x.upadesha == x.root {
      x.root.clone()
    } else {
      format!("{} ({})", x.root, x.upadesha)
    },
    sub: x.artha.clone(),
    tags,
  }];
  if let Some(e) = x
    .extra
    .as_deref()
    .map(crate::markup::plain)
    .filter(|e| !e.trim().is_empty())
  {
    blocks.push(Block::Note(e));
  }
  let info = prakriya::root(&x.number);
  let tabs = [
    (DhatuTab::Tinanta, "तिङन्तम्"),
    (DhatuTab::Krdanta, "कृदन्तम्"),
    (DhatuTab::Works, "वृत्तयः"),
  ];
  blocks.push(Block::Choices {
    label: String::new(),
    items: tabs
      .into_iter()
      .filter(|(t, _)| *t == DhatuTab::Works || info.is_some())
      .map(|(t, l)| Choice {
        label: l.into(),
        on: t == tab,
        to: to(t, prayoga, sanadi.to_vec(), upasargas.to_vec()),
      })
      .collect(),
  });
  let title = x.root.clone();
  if tab == DhatuTab::Works || info.is_none() {
    works_blocks(s, d.works, &mut blocks);
    return Ok(Page { title, blocks });
  }

  let toggled = |list: &[SanadiId], v: SanadiId| -> Vec<SanadiId> {
    if list.contains(&v) {
      list.iter().copied().filter(|x| *x != v).collect()
    } else {
      [list, &[v]].concat()
    }
  };
  if tab == DhatuTab::Tinanta {
    blocks.push(Block::Choices {
      label: "प्रयोगः".into(),
      items: PrayogaId::ALL
        .iter()
        .map(|p| Choice {
          label: labels::prayoga(*p).into(),
          on: *p == prayoga,
          to: to(tab, *p, sanadi.to_vec(), upasargas.to_vec()),
        })
        .collect(),
    });
  }
  blocks.push(Block::Choices {
    label: "सनादिः".into(),
    items: SanadiId::ALL
      .iter()
      .map(|v| Choice {
        label: labels::sanadi(*v).into(),
        on: sanadi.contains(v),
        to: to(tab, prayoga, toggled(sanadi, *v), upasargas.to_vec()),
      })
      .collect(),
  });
  blocks.push(Block::Choices {
    label: "उपसर्गः".into(),
    items: UPASARGAS
      .iter()
      .map(|u| {
        let on = upasargas.iter().any(|x| x == u);
        let next = if on {
          upasargas.iter().filter(|x| x != u).cloned().collect()
        } else {
          [upasargas, &[u.to_string()]].concat()
        };
        Choice {
          label: u.to_string(),
          on,
          to: to(tab, prayoga, sanadi.to_vec(), next),
        }
      })
      .collect(),
  });

  let args = DhatuArgs {
    code: x.number.clone(),
    sanadi: sanadi.to_vec(),
    upasargas: upasargas.to_vec(),
  };
  if tab == DhatuTab::Krdanta {
    let groups = match prakriya::krdantas(&args) {
      Ok(g) => g,
      // The choices above stay, to take one back.
      Err(e) => {
        blocks.push(Block::Note(e.to_string()));
        return Ok(Page { title, blocks });
      }
    };
    for g in groups {
      let rows = g
        .items
        .iter()
        .map(|k| {
          let stem = StemArgs::Krdanta {
            dhatu: args.clone(),
            krt: k.krt.clone(),
            lakara: k.lakara,
            prayoga: k.prayoga,
          };
          let to = if k.avyaya {
            Route::Derive(WordSpec::Stem { stem })
          } else {
            Route::Noun {
              stem,
              linga: k.lingas.first().copied().unwrap_or(LingaId::Pum),
              taddhita: false,
            }
          };
          let gloss = Cell {
            forms: k.gloss.clone().into_iter().collect(),
            to: None,
          };
          (
            k.label.clone(),
            vec![
              Cell {
                forms: k.forms.clone(),
                to: Some(to),
              },
              gloss,
            ],
          )
        })
        .collect();
      blocks.push(Block::Table {
        title: g.label,
        hint: String::new(),
        cols: vec![],
        rows,
      });
    }
    return Ok(Page { title, blocks });
  }
  let c = match prakriya::conjugate(&args, prayoga) {
    Ok(c) => c,
    Err(e) => {
      blocks.push(Block::Note(e.to_string()));
      return Ok(Page { title, blocks });
    }
  };
  for p in &c.tables {
    blocks.push(heading(labels::pada(p.pada), ""));
    for l in &p.lakaras {
      let rows = PurushaId::ALL
        .iter()
        .zip(&l.forms)
        .map(|(pu, row)| {
          let cells = VacanaId::ALL
            .iter()
            .zip(row)
            .map(|(va, forms)| Cell {
              forms: forms.clone(),
              to: (!forms.is_empty()).then(|| {
                Route::Derive(WordSpec::Tinanta {
                  dhatu: args.clone(),
                  prayoga,
                  lakara: l.lakara,
                  purusha: *pu,
                  vacana: *va,
                  pada: Some(p.pada),
                })
              }),
            })
            .collect();
          (labels::purusha(*pu).to_string(), cells)
        })
        .collect();
      blocks.push(Block::Table {
        title: labels::lakara(l.lakara).into(),
        hint: labels::lakara_hint(l.lakara).into(),
        cols: VacanaId::ALL
          .iter()
          .map(|v| labels::vacana(*v).into())
          .collect(),
        rows,
      });
    }
  }
  Ok(Page { title, blocks })
}

// ---- stems ----

fn noun(s: &Store, stem: &StemArgs, linga: LingaId, taddhita: bool) -> Result<Page, String> {
  let typed = match stem {
    StemArgs::Basic { stem } => Some(stem.trim().to_string()),
    _ => None,
  };
  if typed.as_deref() == Some("") {
    return Ok(Page::default());
  }
  let mut blocks = Vec::new();
  let choice = |label: &str, on, linga, taddhita| Choice {
    label: label.into(),
    on,
    to: Route::Noun {
      stem: stem.clone(),
      linga,
      taddhita,
    },
  };
  let mut items: Vec<Choice> = LingaId::ALL
    .iter()
    .map(|l| choice(labels::linga(*l), !taddhita && *l == linga, *l, false))
    .collect();
  if typed.is_some() {
    items.push(choice("तद्धितान्तम्", taddhita, linga, true));
  }
  if let (true, Some(t)) = (taddhita, &typed) {
    blocks.push(Block::Title {
      text: t.clone(),
      sub: "तद्धितान्तानि".into(),
      tags: vec![],
    });
    blocks.push(Block::Choices {
      label: String::new(),
      items,
    });
    let rows = prakriya::taddhitas(t)
      .map_err(|e| e.to_string())?
      .into_iter()
      .map(|f| {
        let to = Route::Noun {
          stem: StemArgs::Taddhitanta {
            stem: t.clone(),
            taddhita: f.taddhita,
          },
          linga: f.linga,
          taddhita: false,
        };
        (
          f.label,
          vec![
            Cell {
              forms: f.forms,
              to: Some(to),
            },
            Cell {
              forms: f.gloss.into_iter().collect(),
              to: None,
            },
          ],
        )
      })
      .collect();
    blocks.push(Block::Table {
      title: String::new(),
      hint: String::new(),
      cols: vec![],
      rows,
    });
    return Ok(Page {
      title: t.clone(),
      blocks,
    });
  }

  let d = match prakriya::decline(stem, linga) {
    Ok(d) => d,
    Err(e) => {
      let blocks = vec![
        Block::Choices {
          label: String::new(),
          items,
        },
        Block::Note(e.to_string()),
      ];
      return Ok(Page {
        title: typed.unwrap_or_default(),
        blocks,
      });
    }
  };
  let title = d.stems.join(" / ");
  blocks.push(Block::Title {
    text: title.clone(),
    sub: labels::linga(linga).into(),
    tags: vec![],
  });
  blocks.push(Block::Choices {
    label: String::new(),
    items,
  });
  let rows = VibhaktiId::ALL
    .iter()
    .zip(&d.forms)
    .map(|(vi, row)| {
      let cells = VacanaId::ALL
        .iter()
        .zip(row)
        .map(|(va, forms)| Cell {
          forms: forms.clone(),
          to: (!forms.is_empty()).then(|| {
            Route::Derive(WordSpec::Subanta {
              stem: stem.clone(),
              linga,
              vibhakti: *vi,
              vacana: *va,
            })
          }),
        })
        .collect();
      (labels::vibhakti(*vi).to_string(), cells)
    })
    .collect();
  blocks.push(Block::Table {
    title: "सुबन्तरूपाणि".into(),
    hint: "choose a form for its derivation".into(),
    cols: VacanaId::ALL
      .iter()
      .map(|v| labels::vacana(*v).into())
      .collect(),
    rows,
  });
  if let Ok(f) = prakriya::stryantas(stem)
    && linga != LingaId::Stri
    && !f.is_empty()
  {
    let items = f
      .iter()
      .map(|w| (w.clone(), Route::noun(w, LingaId::Stri)))
      .collect();
    blocks.push(Block::Links {
      label: "स्त्रीप्रत्ययान्तम्".into(),
      items,
    });
  }
  let look = typed.unwrap_or_else(|| d.stems.first().cloned().unwrap_or_default());
  let mut items = vec![(
    format!("{look} in the dictionaries"),
    Route::search(look.clone()),
  )];
  for p in s
    .paradigms_of(&look)
    .unwrap_or_default()
    .into_iter()
    .take(12)
  {
    let l = p.label.map(|l| format!(" · {l}")).unwrap_or_default();
    items.push((
      format!("{}{l} ({})", p.lemma, labels::source(&p.source)),
      Route::Paradigm(p.id),
    ));
  }
  blocks.push(Block::Links {
    label: "See also".into(),
    items,
  });
  Ok(Page { title, blocks })
}

fn derive(spec: &WordSpec) -> Result<Page, String> {
  let all = prakriya::derive(spec).map_err(|e| e.to_string())?;
  let mut blocks = Vec::new();
  let title = all
    .iter()
    .map(|d| d.text.as_str())
    .collect::<Vec<_>>()
    .join(" / ");
  if all.is_empty() {
    blocks.push(Block::Note("The grammar gives no such form.".into()));
  }
  for d in all {
    blocks.push(Block::Title {
      text: d.text,
      sub: "प्रक्रिया".into(),
      tags: vec![],
    });
    for (i, st) in d.steps.into_iter().enumerate() {
      blocks.push(Block::Step {
        n: i + 1,
        code: st.rule.code,
        rule: st.rule.text.unwrap_or_default(),
        terms: st.terms.into_iter().map(|t| (t.text, t.changed)).collect(),
        to: st.rule.sutra_id.map(Route::Sutra),
      });
    }
    if !d.optional_rules.is_empty() {
      let t = d.optional_rules.iter().map(|o| {
        format!(
          "{} {} ({})",
          o.rule.code,
          o.rule.text.as_deref().unwrap_or(""),
          if o.applied { "applied" } else { "not applied" }
        )
      });
      blocks.push(Block::Note(format!(
        "Optional rules: {}",
        t.collect::<Vec<_>>().join("; ")
      )));
    }
  }
  Ok(Page { title, blocks })
}

// ---- sandhi, passages ----

fn word(p: &sandhi::Part) -> Word {
  let a = p.analyses.first();
  let lemma = a.map(|a| a.lemma.clone()).unwrap_or_else(|| p.text.clone());
  let look = match a {
    Some(a) if a.kind == PadaKind::Tinanta => bare_root(&a.lemma),
    Some(a) => a.lemma.clone(),
    None => p.text.clone(),
  };
  Word {
    text: p.text.clone(),
    known: p.known,
    kind: a.map(|a| kind_of(a.kind)),
    detail: a.map(labels::features).unwrap_or_else(|| {
      if p.dictionary {
        "in the dictionaries".into()
      } else {
        String::new()
      }
    }),
    others: p.analyses.len().saturating_sub(1),
    lemma,
    to: Route::search(look),
  }
}

fn sandhi_tabs(text: &str, join: bool) -> Block {
  Block::Choices {
    label: String::new(),
    items: vec![
      Choice {
        label: "सन्धिविच्छेदः".into(),
        on: !join,
        to: Route::Split(text.into()),
      },
      Choice {
        label: "सन्धिः".into(),
        on: join,
        to: Route::Join(text.into()),
      },
    ],
  }
}

fn split(s: &Store, text: &str) -> Result<Page, String> {
  let mut blocks = vec![sandhi_tabs(text, false)];
  if text.trim().is_empty() {
    return Ok(Page {
      title: String::new(),
      blocks,
    });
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
  Ok(Page {
    title: text.to_string(),
    blocks,
  })
}

fn join(text: &str) -> Result<Page, String> {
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
    return Ok(Page {
      title: text.to_string(),
      blocks,
    });
  }
  let all = prakriya::join_words(&words).map_err(|e| e.to_string())?;
  let spec = Route::Derive(WordSpec::Vakya {
    words: words.clone(),
  });
  for j in &all {
    blocks.push(Block::Title {
      text: j.clone(),
      sub: words.join(" + "),
      tags: vec![],
    });
  }
  blocks.push(Block::Links {
    label: String::new(),
    items: vec![("प्रक्रिया: the rules, step by step".into(), spec)],
  });
  Ok(Page {
    title: text.to_string(),
    blocks,
  })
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

fn cheda(s: &Store, text: &str) -> Result<Page, String> {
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
  Ok(Page { title, blocks })
}

// ---- meter ----

fn meter_kind(k: chandas::MeterKind) -> &'static str {
  match k {
    chandas::MeterKind::Vrtta => "वृत्तम्",
    chandas::MeterKind::Jati => "जातिः",
    chandas::MeterKind::Anushtubh => "अनुष्टुप्",
  }
}

fn verse(text: &str) -> Result<Page, String> {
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
  blocks.push(Block::Links {
    label: String::new(),
    items: vec![("All meters".into(), Route::Meters)],
  });
  Ok(Page { title, blocks })
}

fn meters() -> Page {
  let rows = chandas::meters()
    .into_iter()
    .map(|m| {
      let shape = if m.padas.is_empty() {
        format!(
          "{} mātrās",
          m.matras
            .iter()
            .map(|x| x.to_string())
            .collect::<Vec<_>>()
            .join(" + ")
        )
      } else {
        m.padas
          .iter()
          .map(|p| p.ganas.join(" "))
          .collect::<Vec<_>>()
          .join(" / ")
      };
      let syl = m
        .syllables
        .iter()
        .map(|x| x.to_string())
        .collect::<Vec<_>>()
        .join(" / ");
      (
        m.name,
        vec![
          Cell {
            forms: vec![shape],
            to: None,
          },
          Cell {
            forms: vec![syl],
            to: None,
          },
        ],
      )
    })
    .collect::<Vec<_>>();
  // A table is one block: cut it, so that only what is in view is laid out.
  let mut blocks = vec![Block::Title {
    text: "छन्दांसि".into(),
    sub: format!("{} meters", rows.len()),
    tags: vec![],
  }];
  for part in rows.chunks(25) {
    blocks.push(Block::Table {
      title: String::new(),
      hint: String::new(),
      cols: vec!["गणाः".into(), "अक्षराणि".into()],
      rows: part.to_vec(),
    });
  }
  Page {
    title: "छन्दांसि".into(),
    blocks,
  }
}
