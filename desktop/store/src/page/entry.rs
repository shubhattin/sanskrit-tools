//! Entries, and the pages of a work and a sūtra.

use super::*;
use crate::labels;
use serde::Deserialize;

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

pub(super) fn value_text(v: &serde_json::Value) -> String {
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

fn extras(slug: &str, data: Option<&serde_json::Value>, panini: bool) -> Vec<(String, Rich)> {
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
    .map(|(k, t)| {
      (
        k,
        Rich::of(
          &[crate::markup::Run {
            text: t,
            style: Default::default(),
          }],
          panini,
        ),
      )
    })
    .collect()
}

pub(super) fn block(s: &Store, e: Entry) -> EntryBlock {
  let d = s.dictionary(e.dictionary_id);
  let panini = d.is_some_and(|d| d.kind == "sutra_commentary" || d.slug == "dhatupatha");
  let slug = d.map_or("", |d| d.slug.as_str());
  EntryBlock {
    extra: extras(slug, e.data.as_ref(), panini),
    senses: e.senses.iter().map(|x| Rich::new(x, panini)).collect(),
    id: e.id,
    headword: e.headword,
    match_kind: None,
    snippet: None,
    sutra: e.sutra_id,
    dhatu: e.dhatu_id,
    fold: false,
    last: false,
  }
}

/// A work's card: its head, then its entries.
pub(super) fn card(
  blocks: &mut Vec<Block>,
  dict: Dictionary,
  entries: Vec<EntryBlock>,
  total: i64,
) {
  let n = entries.len();
  blocks.push(Block::Work {
    dict,
    shown: n,
    total,
  });
  blocks.extend(entries.into_iter().enumerate().map(|(i, mut e)| {
    e.last = i + 1 == n;
    Block::Entry(Box::new(e))
  }));
}

/// The works on a sūtra or a root, one at a time: a tab each, then the chosen one's entries.
pub(super) fn works(
  s: &Store,
  works: Vec<WorkEntries>,
  open: Option<i64>,
  title: &str,
  to: impl Fn(i64) -> Route,
  blocks: &mut Vec<Block>,
) {
  let at = works
    .iter()
    .position(|w| Some(w.dictionary.id) == open)
    .unwrap_or(0);
  if works.len() > 1 {
    blocks.push(Block::Choices {
      label: String::new(),
      style: Style::Chips,
      items: works
        .iter()
        .enumerate()
        .map(|(i, w)| {
          let d = &w.dictionary;
          Choice::new(d.short_name.clone(), i == at, to(d.id)).hint(if w.entries.len() > 1 {
            w.entries.len().to_string()
          } else {
            String::new()
          })
        })
        .collect(),
    });
  }
  let Some(w) = works.into_iter().nth(at) else {
    return;
  };
  let many = w.entries.len() > 1;
  let n = w.entries.len() as i64;
  let entries = w
    .entries
    .into_iter()
    .map(|e| {
      let mut b = block(s, e);
      // (already at the head of the page)
      if !many && b.headword == title {
        b.headword.clear();
      }
      (b.sutra, b.dhatu) = (None, None);
      b.fold = many;
      b
    })
    .collect();
  card(blocks, w.dictionary, entries, n);
}

pub(super) fn page(s: &Store, id: i64) -> Result<Page, String> {
  let e = s.entry(id).map_err(db)?.ok_or("No such entry")?;
  let d = s
    .dictionary(e.dictionary_id)
    .cloned()
    .ok_or("No such work")?;
  let here = Route::Work {
    dict: d.id,
    seq: e.seq,
  };
  let title = e.headword.clone();
  let mut blocks = vec![];
  let look = (d.src_lang == "sa").then(|| {
    (
      Act::Search,
      "All dictionaries".into(),
      Route::search(title.clone()),
    )
  });
  card(&mut blocks, d, vec![block(s, e)], 1);
  let mut acts = vec![(Act::Book, "In the book, among its neighbours".into(), here)];
  acts.extend(look);
  blocks.push(Block::Actions(acts));
  Ok(Page::new(title, blocks))
}

pub(super) fn in_work(s: &Store, dict: i64, seq: i64) -> Result<Page, String> {
  let d = s.dictionary(dict).cloned().ok_or("No such work")?;
  let item = s.browse(d.id, seq, seq + 1).map_err(db)?;
  let mut blocks = Vec::new();
  let name = d.name.clone();
  if let Some(i) = item.first()
    && let Some(e) = s.entry(i.id).map_err(db)?
  {
    card(&mut blocks, d, vec![block(s, e)], 1);
  }
  Ok(Page::new(name, blocks))
}

fn short(x: &Sutra) -> String {
  format!("{}.{}.{}", x.adhyaya, x.pada, x.num)
}

pub(super) fn sutra(s: &Store, id: &str, work: Option<i64>) -> Result<Page, String> {
  let d = s.sutra(id).map_err(db)?.ok_or("No such sūtra")?;
  let x = &d.sutra;
  let step = |y: &Sutra| {
    let to = Route::Sutra {
      id: y.id.clone(),
      // the commentary being read stays open from one sūtra to the next
      work,
    };
    (short(y), to)
  };
  let mut blocks = vec![Block::Hero(Box::new(Hero {
    number: short(x),
    title: x.text.clone(),
    sub: String::new(),
    facts: vec![
      ("अध्यायः".into(), labels::deva_num(x.adhyaya)),
      ("पादः".into(), labels::deva_num(x.pada)),
      ("सूत्रम्".into(), labels::deva_num(x.num)),
    ],
    notes: vec![],
    prev: d.prev.as_ref().map(step),
    next: d.next.as_ref().map(step),
  }))];
  let title = format!("{} {}", short(x), x.text);
  let to = |w| Route::Sutra {
    id: id.to_string(),
    work: Some(w),
  };
  works(s, d.works, work, &x.text, to, &mut blocks);
  Ok(Page::new(title, blocks))
}

// ---- the Śivasūtras and the pratyāhāras (ashtadhyayi.com) ----

/// ashtadhyayi.com's own markup: `<<a sūtra>>`, `[[6.1.77]]`.
fn plain_ashta(t: &str) -> String {
  t.replace("<<", "“")
    .replace(">>", "”")
    .replace("[[", "")
    .replace("]]", "")
}

pub(super) fn shivasutras() -> Page {
  #[derive(Deserialize)]
  struct Raw {
    sutra: String,
    kashika: String,
    vyakhya: String,
  }
  let all: Vec<Raw> = serde_json::from_str(include_str!("../shivasutra.json")).unwrap_or_default();
  let mut blocks = vec![
    Block::Title {
      text: "शिवसूत्राणि".into(),
      sub: "The sounds of Sanskrit in the order Pāṇini’s grammar uses. The last consonant of each is only a marker: a sound with a later marker names all the sounds between them.".into(),
      tags: vec![],
    },
    sutra_tabs(0),
  ];
  blocks.extend(all.into_iter().enumerate().map(|(i, r)| {
    let cut = r.sutra.char_indices().rev().nth(1).map_or(0, |x| x.0);
    let rich = |t: &str| {
      let run = crate::markup::Run {
        text: plain_ashta(t),
        style: Default::default(),
      };
      Rich::of(&[run], true)
    };
    Block::Shiva {
      n: i + 1,
      sutra: r.sutra[..cut].into(),
      marker: r.sutra[cut..].into(),
      texts: [("काशिका", &r.kashika), ("व्याख्या", &r.vyakhya)]
        .into_iter()
        .filter(|x| !x.1.trim().is_empty())
        .map(|(l, t)| (l.to_string(), rich(t)))
        .collect(),
    }
  }));
  blocks.push(Block::Note("The text is ashtadhyayi.com’s.".into()));
  Page::new("शिवसूत्राणि", blocks)
}

fn sutra_tabs(on: usize) -> Block {
  Block::Choices {
    label: String::new(),
    style: Style::Tabs,
    items: vec![
      Choice::new("शिवसूत्राणि", on == 0, Route::Shivasutras),
      Choice::new("प्रत्याहाराः", on == 1, Route::Pratyaharas),
    ],
  }
}

pub(super) fn pratyaharas() -> Page {
  #[derive(Deserialize)]
  struct Raw {
    name: String,
    list: String,
    sutra: String,
    sutranum: String,
  }
  let all: Vec<Raw> = serde_json::from_str(include_str!("../pratyahara.json")).unwrap_or_default();
  let n = all.len();
  let items = all
    .into_iter()
    .map(|r| {
      let number = plain_ashta(&r.sutranum);
      let run = crate::markup::Run {
        text: number.clone(),
        style: Default::default(),
      };
      let to = Rich::of(&[run], true)
        .spots
        .into_iter()
        .find_map(|s| match s.go {
          crate::markup::Go::Sutra(id) => Some(Route::sutra(id)),
          _ => None,
        });
      Pratyahara {
        name: r.name,
        sounds: r.list,
        sutra: r.sutra.replace("<<", "").replace(">>", "").trim().into(),
        number: number.trim_matches(['(', ')']).into(),
        // (a uṇādi rule's number is none of the Aṣṭādhyāyī's)
        to: to.filter(|_| r.sutranum.contains("[[")),
      }
    })
    .collect::<Vec<_>>();
  let mut blocks = vec![
    Block::Title {
      text: "प्रत्याहाराः".into(),
      sub: format!("{n} names of groups of sounds (and affixes), each with a sūtra that uses it."),
      tags: vec![],
    },
    sutra_tabs(1),
  ];
  // in parts, so that only what is in view is laid out
  blocks.extend(items.chunks(6).map(|c| Block::Pratyaharas(c.to_vec())));
  Page::new("प्रत्याहाराः", blocks)
}
