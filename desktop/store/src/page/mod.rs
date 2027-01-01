//! The app's screens without the UI: a [`Route`] says what is shown, [`load`] makes its [`Page`], a
//! list of [`Block`]s. Pure functions of the data, run off the UI thread and tested without a
//! window. Controls (tabs, gender, voice …) are links to other routes, and so are words, forms,
//! rules: the app decides whether one opens in place (a panel, a dialog) or as the page.

mod entry;
mod forms;
mod search;
mod tools;
mod word;

use crate::cards::Card;
use crate::labels::Feature;
use crate::markup::Rich;
use crate::store::Store;
use crate::types::*;
use sans_dict::vidyut::kosha::PadaKind;
use sans_dict::vidyut::prakriya::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DhatuTab {
  Tinanta,
  Krdanta,
  /// The stored tables (Heritage)
  Tables,
  Works,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NounTab {
  Forms,
  Feminine,
  Taddhita,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Route {
  Home,
  Search {
    q: String,
    english: bool,
  },
  /// What one word is, in short: its grammar, and the dictionaries on it
  Word(WordView),
  Entry(i64),
  /// The list of works
  Works,
  /// A work, at the entry with this seq
  Work {
    dict: i64,
    seq: i64,
  },
  Sutra {
    id: String,
    /// The work on it being read
    work: Option<i64>,
  },
  Shivasutras,
  Pratyaharas,
  Dhatu {
    id: i64,
    tab: DhatuTab,
    prayoga: PrayogaId,
    sanadi: Vec<SanadiId>,
    upasargas: Vec<String>,
    work: Option<i64>,
    /// The form to point out in the tables
    mark: Option<String>,
  },
  Paradigm {
    id: i64,
    mark: Option<String>,
  },
  /// Declension of a stem
  Noun {
    stem: StemArgs,
    linga: LingaId,
    tab: NounTab,
    mark: Option<String>,
  },
  /// Step-by-step derivation; of several results, the one spelled `form`
  Derive {
    spec: WordSpec,
    form: Option<String>,
  },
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

#[derive(Clone, Debug, PartialEq)]
pub struct WordView {
  pub text: String,
  /// Of its analyses, the one shown, by its key; the likeliest when none
  pub pick: Option<String>,
  /// A word of a passage, read by the grammar: its stem is looked up before the word itself
  pub read: bool,
  /// The headword and the work chosen
  pub head: Option<String>,
  pub work: Option<i64>,
}

/// The parts of the app (its rail).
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
  pub fn sutra(id: impl Into<String>) -> Route {
    Route::Sutra {
      id: id.into(),
      work: None,
    }
  }
  pub fn dhatu(id: i64) -> Route {
    Route::Dhatu {
      id,
      tab: DhatuTab::Tinanta,
      prayoga: PrayogaId::Kartari,
      sanadi: vec![],
      upasargas: vec![],
      work: None,
      mark: None,
    }
  }
  pub fn noun(stem: &str, linga: LingaId) -> Route {
    Route::stem(stem_of(stem), linga)
  }
  pub fn stem(stem: StemArgs, linga: LingaId) -> Route {
    Route::Noun {
      stem,
      linga,
      tab: NounTab::Forms,
      mark: None,
    }
  }
  pub fn derive(spec: WordSpec, form: Option<&str>) -> Route {
    Route::Derive {
      spec,
      form: form.map(String::from),
    }
  }
  pub fn word(text: impl Into<String>) -> Route {
    Route::Word(WordView {
      text: text.into(),
      pick: None,
      read: false,
      head: None,
      work: None,
    })
  }
  /// A word as the grammar read it in a passage.
  pub(crate) fn read(text: impl Into<String>, pick: Option<String>) -> Route {
    Route::Word(WordView {
      text: text.into(),
      pick,
      read: true,
      head: None,
      work: None,
    })
  }
  pub fn search(q: impl Into<String>) -> Route {
    Route::Search {
      q: q.into(),
      english: false,
    }
  }
  pub fn section(&self) -> Section {
    match self {
      Route::Home
      | Route::Search { .. }
      | Route::Word(_)
      | Route::Entry(_)
      | Route::Paradigm { .. } => Section::Search,
      Route::Works | Route::Work { .. } => Section::Works,
      Route::Sutra { .. } | Route::Shivasutras | Route::Pratyaharas => Section::Sutras,
      Route::Dhatu { .. } => Section::Dhatus,
      Route::Noun { .. } => Section::Nouns,
      Route::Derive { spec, .. } => match spec {
        WordSpec::Tinanta { .. } | WordSpec::Dhatu { .. } => Section::Dhatus,
        WordSpec::Vakya { .. } => Section::Sandhi,
        _ => Section::Nouns,
      },
      Route::Split(_) | Route::Join(_) => Section::Sandhi,
      Route::Cheda(_) => Section::Cheda,
      Route::Chandas(_) | Route::Meters => Section::Chandas,
      Route::About => Section::About,
    }
  }
}

/// A stem as typed: `राम`, or the members of a compound, `राजन् + पुरुष`.
pub fn stem_of(text: &str) -> StemArgs {
  let parts: Vec<&str> = text
    .split(|c: char| c == '+' || c.is_whitespace())
    .filter(|p| !p.is_empty())
    .collect();
  if parts.len() < 2 {
    return StemArgs::Basic {
      stem: text.trim().into(),
    };
  }
  let last = parts.len() - 1;
  StemArgs::Samasa {
    samasa_type: SamasaKind::Tatpurusha,
    padas: parts
      .iter()
      .enumerate()
      .map(|(i, p)| SamasaPada {
        stem: p.to_string(),
        vibhakti: if i < last {
          VibhaktiId::Sasthi
        } else {
          VibhaktiId::Prathama
        },
        linga: LingaId::Pum,
      })
      .collect(),
  }
}

/// The stem as the box takes it.
pub fn stem_text(s: &StemArgs) -> Option<String> {
  match s {
    StemArgs::Basic { stem } => Some(stem.clone()),
    StemArgs::Samasa { padas, .. } => Some(
      padas
        .iter()
        .map(|p| p.stem.as_str())
        .collect::<Vec<_>>()
        .join(" + "),
    ),
    _ => None,
  }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
  Verb,
  Noun,
  Avyaya,
}

pub(crate) fn kind_of(k: PadaKind) -> Kind {
  match k {
    PadaKind::Tinanta => Kind::Verb,
    PadaKind::Subanta => Kind::Noun,
    PadaKind::Avyaya => Kind::Avyaya,
  }
}
/// The root of a kosha label to look up (`सम् + गम् + णिच्` → `गम्`).
pub fn bare_root(label: &str) -> String {
  label
    .split(" + ")
    .filter(|p| !matches!(*p, "णिच्" | "सन्" | "यङ्" | "यङ्लुक्"))
    .last()
    .unwrap_or(label)
    .to_string()
}

/// How a row of choices looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
  /// Parts of the page
  Tabs,
  /// One of a few
  Segment,
  /// Any number, or many
  Chips,
}

#[derive(Clone, Debug)]
pub struct Choice {
  pub label: String,
  /// What it is, in English
  pub hint: String,
  pub on: bool,
  pub to: Route,
}

impl Choice {
  fn new(label: impl Into<String>, on: bool, to: Route) -> Choice {
    Choice {
      label: label.into(),
      hint: String::new(),
      on,
      to,
    }
  }
  fn hint(mut self, hint: impl Into<String>) -> Choice {
    self.hint = hint.into();
    self
  }
}

/// One form of a word, leading to its derivation.
#[derive(Clone, Debug)]
pub struct Form {
  pub text: String,
  pub to: Option<Route>,
}

#[derive(Clone, Debug, Default)]
pub struct Cell {
  pub forms: Vec<Form>,
  /// The form the reader came from
  pub marked: bool,
}

/// Forms by case or person and by number. The names of its rows and columns are glossary terms.
#[derive(Clone, Debug, Default)]
pub struct Table {
  pub title: String,
  pub hint: String,
  pub cols: Vec<String>,
  pub rows: Vec<(String, Vec<Cell>)>,
}

impl Table {
  fn is_marked(&self) -> bool {
    self.rows.iter().any(|r| r.1.iter().any(|c| c.marked))
  }
}

/// A suffix with what it makes: a kṛdanta, a taddhitānta, a feminine.
#[derive(Clone, Debug)]
pub struct Derived {
  pub label: String,
  pub gloss: String,
  pub forms: Vec<Form>,
  pub decline: Option<Route>,
}

#[derive(Clone, Debug)]
pub struct Word {
  pub text: String,
  pub known: bool,
  pub kind: Option<Kind>,
  /// The stem or root, and its features
  pub lemma: String,
  pub detail: String,
  pub to: Route,
}

#[derive(Clone, Debug)]
pub struct EntryBlock {
  pub id: i64,
  pub headword: String,
  pub senses: Vec<Rich>,
  /// `exact` | `form` | `fuzzy` | `prefix` | `fulltext`
  pub match_kind: Option<&'static str>,
  pub snippet: Option<Rich>,
  /// Structured extras its senses do not show: (label, text)
  pub extra: Vec<(String, Rich)>,
  /// The sūtra and the root it is on
  pub sutra: Option<String>,
  pub dhatu: Option<i64>,
  /// Folded while it is long and others follow
  pub fold: bool,
  /// The last of its work's card
  pub last: bool,
}

/// The head of a sūtra's or root's page.
#[derive(Clone, Debug, Default)]
pub struct Hero {
  pub number: String,
  pub title: String,
  pub sub: String,
  /// (what, value): the value is a glossary term
  pub facts: Vec<(String, String)>,
  pub notes: Vec<String>,
  pub prev: Option<(String, Route)>,
  pub next: Option<(String, Route)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
  Forms,
  Derive,
  Search,
  Book,
  Open,
}

#[derive(Clone, Debug)]
pub enum Block {
  Hero(Box<Hero>),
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
  Text {
    label: String,
    text: Rich,
  },
  Choices {
    label: String,
    style: Style,
    items: Vec<Choice>,
  },
  /// Choices folded behind what is chosen
  Fold {
    label: String,
    chosen: String,
    groups: Vec<(String, Vec<Choice>)>,
  },
  Links {
    label: String,
    items: Vec<(String, Route)>,
  },
  Actions(Vec<(Act, String, Route)>),
  /// The head of a work's card; its entries follow
  Work {
    dict: Dictionary,
    shown: usize,
    total: i64,
  },
  Entry(Box<EntryBlock>),
  /// What a searched form can be
  Grammar(Box<Card>),
  /// A searched word that is several joined: its parts
  Parts {
    word: String,
    parts: Vec<String>,
  },
  Features(Vec<Feature>),
  Table(Table),
  /// Tables side by side, as many as fit
  Grid(Vec<Table>),
  List {
    title: String,
    items: Vec<Derived>,
  },
  /// A line of verse: (syllable, guru)
  Scan {
    syllables: Vec<(String, bool)>,
    ganas: String,
    matras: i32,
  },
  /// The optional rules behind a form: (number, its sūtra, whether it applied)
  Optional(Vec<(String, Option<Route>, bool)>),
  Step {
    code: String,
    rule: String,
    terms: Vec<(String, bool)>,
    to: Option<Route>,
    last: bool,
  },
  Reading {
    words: Vec<Word>,
    share: Option<f32>,
  },
  /// A Śivasūtra, its marker apart; what it is explained with is folded
  Shiva {
    n: usize,
    sutra: String,
    marker: String,
    texts: Vec<(String, Rich)>,
  },
  Pratyaharas(Vec<Pratyahara>),
}

#[derive(Clone, Debug)]
pub struct Pratyahara {
  pub name: String,
  pub sounds: String,
  pub sutra: String,
  pub number: String,
  pub to: Option<Route>,
}

/// A part of a page to jump to.
#[derive(Clone, Debug)]
pub struct Place {
  pub name: String,
  /// The kind of the work
  pub kind: String,
  pub count: i64,
  /// Its block
  pub at: usize,
}

#[derive(Clone, Debug, Default)]
pub struct Page {
  pub title: String,
  pub blocks: Vec<Block>,
  pub places: Vec<Place>,
  /// The block to show first: the table with the marked form
  pub focus: Option<usize>,
}

impl Page {
  fn new(title: impl Into<String>, blocks: Vec<Block>) -> Page {
    Page {
      title: title.into(),
      blocks,
      ..Default::default()
    }
  }
}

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
  "आङ्",
  "नि",
  "अधि",
  "अपि",
  "अति",
  "सु",
  "उद्",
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
  let error = match made {
    Ok(Ok(p)) => return p,
    Ok(Err(e)) => e,
    Err(_) => "This could not be worked out.".into(),
  };
  Page::new("", vec![Block::Error(error)])
}

fn db(e: rusqlite::Error) -> String {
  format!("The dictionary data could not be read: {e}")
}

fn page(s: &Store, route: &Route, works: Option<Vec<i64>>) -> Result<Page, String> {
  match route {
    Route::Home | Route::Works | Route::About => Ok(Page::default()),
    Route::Search { q, english } => search::page(s, q, *english, works).map_err(db),
    Route::Word(w) => word::page(s, w, works),
    Route::Entry(id) => entry::page(s, *id),
    Route::Work { dict, seq } => entry::in_work(s, *dict, *seq),
    Route::Sutra { id, work } => entry::sutra(s, id, *work),
    Route::Shivasutras => Ok(entry::shivasutras()),
    Route::Pratyaharas => Ok(entry::pratyaharas()),
    Route::Dhatu { .. } => forms::dhatu(s, route),
    Route::Paradigm { id, mark } => forms::paradigm(s, *id, mark.as_deref()),
    Route::Noun {
      stem,
      linga,
      tab,
      mark,
    } => forms::noun(s, stem, *linga, *tab, mark.as_deref()),
    Route::Derive { spec, form } => forms::derive(spec, form.as_deref()),
    Route::Split(t) => tools::split(s, t),
    Route::Join(t) => tools::join(t),
    Route::Cheda(t) => tools::cheda(s, t),
    Route::Chandas(t) => tools::verse(t),
    Route::Meters => Ok(tools::meters()),
  }
}
