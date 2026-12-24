//! `dict_data/v2/ashtadhyayi/` (github.com/ashtadhyayi-com/data, fetched by
//! `scripts/fetch-ashtadhyayi.sh`): sūtras, their commentaries, the
//! Dhātupāṭha and the declensions. Sūtra and root numbers are the ones vidyut uses.

use super::markup::{self, AshtaOpts, ashtadhyayi_to_html, escape, link, short_sutra_id};
use super::paradigms::{self, Paradigm};
use super::sources::{KeyKind, Rec};
use crate::translit::{deva_key, nfc};
use anyhow::{Context, Result, bail};
use regex::Regex;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::LazyLock;

pub const SUTRAS: &str = "v2/ashtadhyayi/sutraani/data.txt";
pub const DHATUS: &str = "v2/ashtadhyayi/dhatu/data.txt";
pub const SHABDAS: &str = "v2/ashtadhyayi/shabda/data2.txt";

#[derive(Deserialize)]
struct DataFile<T> {
  data: Vec<T>,
}

fn read_json<T: DeserializeOwned>(dir: &Path, rel: &str) -> Result<T> {
  let p = dir.join(rel);
  let text = std::fs::read_to_string(&p)
    .with_context(|| format!("reading {p:?} (run scripts/fetch-ashtadhyayi.sh)"))?;
  serde_json::from_str(text.trim_start_matches('\u{feff}')).with_context(|| format!("{p:?}"))
}

// ---------------------------------------------------------------- sūtras

/// One sūtra of `sutraani/data.txt`. Lists are `##`-separated records with
/// `$`-separated fields.
#[derive(Deserialize)]
struct RawSutra {
  /// Key of the commentary files: `61077`
  i: String,
  a: NumStr,
  p: NumStr,
  n: NumStr,
  /// Sūtra text
  s: String,
  /// Siddhāntakaumudī / Laghukaumudī number (`0`: not there)
  skn: String,
  lskn: String,
  /// Padaccheda: `word$S|T$vibhakti$vacana$elided vibhakti`
  pc: String,
  /// `S|V|AT|AD|P$name$end of an adhikāra`
  #[serde(rename = "type")]
  kind: String,
  /// Anuvṛtti: `word$11001`
  an: String,
  /// Adhikāras in force: `sūtra$a$p$n`
  ad: String,
  /// The sūtra completed with its anuvṛtti
  ss: String,
}

/// Numbers are JSON strings in the source.
#[derive(Clone, Copy)]
struct NumStr(u16);

impl<'de> Deserialize<'de> for NumStr {
  fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
    let s = String::deserialize(d)?;
    s.trim()
      .parse()
      .map(NumStr)
      .map_err(|_| serde::de::Error::custom(format!("not a number: {s:?}")))
  }
}

impl RawSutra {
  fn id(&self) -> String {
    format!("{}.{}.{:03}", self.a.0, self.p.0, self.n.0)
  }
}

fn read_sutras(dir: &Path) -> Result<Vec<RawSutra>> {
  let mut v = read_json::<DataFile<RawSutra>>(dir, SUTRAS)?.data;
  v.sort_by_key(RawSutra::id);
  Ok(v)
}

/// Sūtra list (id `a.p.nnn`, text) in order.
pub fn parse_sutras(dir: &Path) -> Result<Vec<(String, String)>> {
  Ok(
    read_sutras(dir)?
      .iter()
      .map(|s| (s.id(), nfc(s.s.trim())))
      .collect(),
  )
}

/// `61077` → `6.1.077`.
fn compact_id(i: &str) -> Option<String> {
  (i.len() == 5 && i.bytes().all(|b| b.is_ascii_digit()))
    .then(|| format!("{}.{}.{}", &i[..1], &i[1..2], &i[2..]))
}

/// A commentary file (`{"11001": "text", …}`) → one record per sūtra it
/// comments on. Laghukaumudī's `p1`… keys (prose between sūtras) are not
/// tied to any sūtra and are left out.
pub fn commentary(dir: &Path, rel: &str, o: AshtaOpts) -> Result<Vec<Rec>> {
  let mut texts: HashMap<String, String> = read_json(dir, rel)?;
  let sutras = read_sutras(dir)?;
  let by_id: HashMap<String, String> = sutras.iter().map(|s| (s.id(), nfc(s.s.trim()))).collect();
  let mut out = Vec::new();
  for s in &sutras {
    let Some(raw) = texts.remove(&s.i).filter(|t| !t.trim().is_empty()) else {
      continue;
    };
    let id = s.id();
    let html = commentary_html(&raw, &by_id[&id], &by_id, o);
    if html.is_empty() {
      continue;
    }
    let senses = vec![html];
    out.push(Rec {
      headword: by_id[&id].clone(),
      gloss_en: o.english.then(|| markup::english_gloss(&senses)),
      senses,
      sutra_id: Some(id),
      ..Default::default()
    });
  }
  Ok(out)
}

/// Kaumudī commentaries open with `<<sūtra>> - `. It repeats the entry's
/// headword, so it is dropped, unless it names another sūtra or reading (the
/// source files some comments under a neighbouring number): then it is kept
/// in bold. Vasu opens with the sūtra's meaning on its own line: also bold.
fn commentary_html(
  raw: &str,
  sutra: &str,
  sutras: &HashMap<String, String>,
  o: AshtaOpts,
) -> String {
  let raw = raw.trim();
  let f = |t: &str| ashtadhyayi_to_html(t, sutras, o);
  let (lead, body) = if o.english {
    match raw.split_once('\n') {
      Some((l, b)) => (Some(l), b),
      None => (None, raw),
    }
  } else {
    match raw
      .strip_prefix("<<")
      .and_then(|r| r.split_once(">>"))
      .and_then(|(l, b)| Some((l, b.trim_start().strip_prefix('-')?)))
    {
      Some((l, b)) if deva_key(l) == deva_key(sutra) => (None, b),
      Some((l, b)) => (Some(l), b),
      None => (None, raw),
    }
  };
  match (lead.map(f).filter(|l| !l.is_empty()), f(body)) {
    // Two Bālamanoramā comments are only a heading.
    (Some(l), b) if !b.is_empty() => format!("<b>{l}</b><br>{b}"),
    (_, b) => b,
  }
}

const VIBHAKTI: [&str; 9] = [
  "",
  "प्रथमा",
  "द्वितीया",
  "तृतीया",
  "चतुर्थी",
  "पञ्चमी",
  "षष्ठी",
  "सप्तमी",
  "सम्बोधनम्",
];

fn records(list: &str) -> impl Iterator<Item = Vec<&str>> {
  list
    .split("##")
    .filter(|r| !r.trim_matches('$').trim().is_empty())
    .map(|r| r.split('$').map(str::trim).collect())
}

fn field<'a>(r: &[&'a str], i: usize) -> &'a str {
  r.get(i).copied().unwrap_or("")
}

/// `वृद्धिः$S$1$1$` → (HTML with `1/1`, JSON).
fn padaccheda(r: &[&str]) -> (String, Value) {
  let word = nfc(field(r, 0));
  let num = |i| field(r, i).parse::<usize>().ok();
  let mut o = Map::new();
  o.insert("pada".into(), json!(word));
  let mut tag = Vec::new();
  if field(r, 1) == "T" {
    o.insert("tinanta".into(), json!(true));
    tag.push("क्रियापदम्".to_string());
  }
  match (num(2), num(3)) {
    (Some(0), _) => {
      o.insert("avyaya".into(), json!(true));
      tag.push("अव्ययम्".to_string());
    }
    (Some(v), Some(n)) => {
      o.insert("vibhakti".into(), json!(v));
      o.insert("vacana".into(), json!(n));
      tag.push(format!("{v}/{n}"));
    }
    _ => {}
  }
  // Case ending elided in the sūtra (लुप्तविभक्तिकनिर्देशः).
  if let Some(name) = num(4).and_then(|v| VIBHAKTI.get(v)) {
    o.insert("lupta_vibhakti".into(), json!(num(4)));
    tag.push(format!("लुप्त{name}"));
  }
  let html = match tag.is_empty() {
    true => escape(&word),
    false => format!("{} <small>{}</small>", escape(&word), tag.join(", ")),
  };
  (html, Value::Object(o))
}

/// Type code → (JSON name, Sanskrit).
fn sutra_kind(code: &str) -> Option<(&'static str, &'static str)> {
  Some(match code {
    "S" => ("samjna", "संज्ञा"),
    "V" => ("vidhi", "विधिः"),
    "AT" => ("atidesha", "अतिदेशः"),
    "AD" => ("adhikara", "अधिकारः"),
    "P" => ("paribhasha", "परिभाषा"),
    _ => return None,
  })
}

/// `sutrartha-en`: English meaning (given for some sūtras only) + the word
/// analysis of every sūtra.
pub fn parse_sutrartha(dir: &Path) -> Result<Vec<Rec>> {
  let mut english: HashMap<String, String> =
    read_json(dir, "v2/ashtadhyayi/sutraani/sutrartha_english.txt")?;
  let sutras = read_sutras(dir)?;
  let by_id: HashMap<String, String> = sutras.iter().map(|s| (s.id(), nfc(s.s.trim()))).collect();
  Ok(
    sutras
      .iter()
      .map(|s| {
        let en = english
          .remove(&s.i)
          .map(|t| {
            let o = AshtaOpts {
              english: true,
              ..Default::default()
            };
            ashtadhyayi_to_html(&t, &by_id, o)
          })
          .unwrap_or_default();
        sutrartha_rec(s, en, &by_id)
      })
      .collect(),
  )
}

fn sutrartha_rec(s: &RawSutra, en: String, sutras: &HashMap<String, String>) -> Rec {
  let mut lines = Vec::new();
  let mut data = Map::new();
  let mut put = |label: &str, key: &str, items: Vec<(String, Value)>| {
    if !items.is_empty() {
      let (html, json): (Vec<_>, Vec<_>) = items.into_iter().unzip();
      lines.push(format!("<b>{label}</b> {}", html.join(" · ")));
      data.insert(key.into(), Value::Array(json));
    }
  };
  // A word taken from another sūtra, linked to that sūtra.
  let cited = |word: &str, id: Option<String>| {
    let word = nfc(word);
    let label = match id.as_ref().and_then(|id| sutras.get(id)) {
      Some(t) => link(&word, t),
      None => escape(&word),
    };
    let html = match &id {
      Some(id) => format!(r#"{label} <span class="ref">{}</span>"#, short_sutra_id(id)),
      None => label,
    };
    (html, json!({ "pada": word, "sutra_id": id }))
  };

  put(
    "पदच्छेदः",
    "padaccheda",
    records(&s.pc).map(|r| padaccheda(&r)).collect(),
  );
  put(
    "अनुवृत्तिः",
    "anuvrtti",
    records(&s.an)
      .map(|r| cited(field(&r, 0), compact_id(field(&r, 1))))
      .collect(),
  );
  put(
    "अधिकारः",
    "adhikara",
    records(&s.ad)
      .map(|r| {
        let num = [field(&r, 1), field(&r, 2), field(&r, 3)].join(".");
        cited(field(&r, 0), markup::sutra_id(&num))
      })
      .collect(),
  );
  put(
    "सूत्रप्रकारः",
    "type",
    records(&s.kind)
      .filter_map(|r| {
        let (kind, sa) = sutra_kind(field(&r, 0))?;
        let name = nfc(field(&r, 1));
        let until = compact_id(field(&r, 2));
        let mut html = if name.is_empty() {
          sa.to_string()
        } else {
          format!("{sa} ({})", escape(&name))
        };
        if let Some(u) = &until {
          html.push_str(&format!(
            r#", <span class="ref">{}</span> यावत्"#,
            short_sutra_id(u)
          ));
        }
        let mut o = Map::new();
        o.insert("kind".into(), json!(kind));
        if !name.is_empty() {
          o.insert("name".into(), json!(name));
        }
        if let Some(u) = until {
          o.insert("until".into(), json!(u));
        }
        Some((html, Value::Object(o)))
      })
      .collect(),
  );

  let full = nfc(&s.ss.split_whitespace().collect::<Vec<_>>().join(" "));
  if !full.is_empty() {
    lines.insert(0, format!("<b>सम्पूर्णसूत्रम्</b> {}", escape(&full)));
    data.insert("full_sutra".into(), json!(full));
  }
  let mut refs = Vec::new();
  for (label, key, num) in [("SK", "sk", &s.skn), ("LSK", "lsk", &s.lskn)] {
    if let Ok(n @ 1..) = num.trim().parse::<u32>() {
      refs.push(format!("{label} {n}"));
      data.insert(key.into(), json!(n));
    }
  }
  if !refs.is_empty() {
    lines.push(format!(r#"<span class="ref">{}</span>"#, refs.join(" · ")));
  }

  let gloss_en = (!en.is_empty()).then(|| markup::english_gloss(std::slice::from_ref(&en)));
  let mut html = lines.join("<br>");
  if !en.is_empty() {
    let plain = markup::strip_tags(&en);
    let plain = plain.split_whitespace().collect::<Vec<_>>().join(" ");
    data.insert("artha_en".into(), json!(plain));
    html = format!("{en}<br><br>{html}");
  }
  Rec {
    headword: nfc(s.s.trim()),
    senses: vec![html],
    data: Some(Value::Object(data)),
    sutra_id: Some(s.id()),
    gloss_en,
    ..Default::default()
  }
}

#[derive(Deserialize)]
struct RawVartika {
  sutra: String,
  vartika: String,
}

/// `varttika`: Kātyāyana's vārttikas grouped by sūtra (one sense per vārttika).
pub fn parse_vartikas(dir: &Path) -> Result<Vec<Rec>> {
  let rows = read_json::<DataFile<RawVartika>>(dir, "v2/ashtadhyayi/sutraani/vartika.txt")?.data;
  let sutras = read_sutras(dir)?;
  let by_id: HashMap<String, String> = sutras.iter().map(|s| (s.id(), nfc(s.s.trim()))).collect();
  let mut by_sutra: HashMap<String, Vec<String>> = HashMap::new();
  for r in rows {
    let Some(id) = markup::sutra_id(&r.sutra) else {
      continue;
    };
    let html = ashtadhyayi_to_html(&r.vartika, &by_id, AshtaOpts::default());
    if !html.is_empty() {
      by_sutra.entry(id).or_default().push(html);
    }
  }
  let mut out = Vec::new();
  for s in &sutras {
    let id = s.id();
    let Some(senses) = by_sutra.remove(&id) else {
      continue;
    };
    out.push(Rec {
      headword: by_id[&id].clone(),
      senses,
      sutra_id: Some(id),
      ..Default::default()
    });
  }
  Ok(out)
}

#[derive(Deserialize)]
struct PrayogaFile {
  data: HashMap<String, Vec<RawPrayoga>>,
}

#[derive(Deserialize)]
struct RawPrayoga {
  #[serde(default)]
  word: String,
  #[serde(default)]
  text: String,
  #[serde(default)]
  loc: String,
  #[serde(default)]
  url: String,
  #[serde(default)]
  pada: String,
  #[serde(rename = "ref", default)]
  commentary: String,
}

/// `sutra-prayogas`: Kāvya literary examples illustrating each sūtra, with
/// source citations and commentary notes.
pub fn parse_prayogas(dir: &Path) -> Result<Vec<Rec>> {
  let file: PrayogaFile = read_json(dir, "v2/ashtadhyayi/sutraani/sutra_prayogas.txt")?;
  let sutras = read_sutras(dir)?;
  let by_id: HashMap<String, String> = sutras.iter().map(|s| (s.id(), nfc(s.s.trim()))).collect();
  let mut by_sutra: HashMap<String, Vec<RawPrayoga>> = HashMap::new();
  for (raw_id, items) in file.data {
    if let Some(id) = markup::sutra_id(&raw_id) {
      by_sutra.entry(id).or_default().extend(items);
    }
  }
  let mut out = Vec::new();
  for s in &sutras {
    let id = s.id();
    let Some(items) = by_sutra.remove(&id) else {
      continue;
    };
    let mut senses = Vec::with_capacity(items.len());
    for item in items {
      let word = nfc(item.word.trim());
      let pada = nfc(item.pada.trim());
      let text = nfc(item.text.trim());
      let loc = item.loc.trim();
      let url = item.url.trim();
      let mut line = String::new();
      if !word.is_empty() {
        line.push_str(&format!("<b>{}</b>", link(&word, &word)));
      }
      if !pada.is_empty() {
        if !line.is_empty() {
          line.push_str(" — ");
        }
        line.push_str(&format!("<i>{}</i>", escape(&pada)));
      }
      let cite = match (text.is_empty(), loc.is_empty()) {
        (false, false) => format!("{text} {loc}"),
        (false, true) => text,
        (true, false) => loc.to_string(),
        (true, true) => String::new(),
      };
      if !cite.is_empty() {
        let cite_html = if url.starts_with("https://") || url.starts_with("http://") {
          format!(
            r#"<a href="{}" target="_blank" rel="noopener noreferrer">{}</a>"#,
            escape(url),
            escape(&cite)
          )
        } else {
          escape(&cite)
        };
        if !line.is_empty() {
          line.push(' ');
        }
        line.push_str(&format!(r#"<span class="ref">({cite_html})</span>"#));
      }
      let note = ashtadhyayi_to_html(&item.commentary, &by_id, AshtaOpts::default());
      if !note.is_empty() {
        if !line.is_empty() {
          line.push_str("<br>");
        }
        line.push_str(&note);
      }
      if !line.is_empty() {
        senses.push(line);
      }
    }
    if senses.is_empty() {
      continue;
    }
    out.push(Rec {
      headword: by_id[&id].clone(),
      senses,
      sutra_id: Some(id),
      ..Default::default()
    });
  }
  Ok(out)
}

// ---------------------------------------------------------------- Dhātupāṭha

#[derive(Deserialize)]
struct RawDhatu {
  baseindex: String,
  dhatu: String,
  aupadeshik: String,
  gana: NumStr,
  pada: String,
  settva: String,
  karma: String,
  artha: String,
  #[serde(default)]
  artha_english: String,
  #[serde(default)]
  artha_hindi: String,
  #[serde(default)]
  sk_sutra: String,
  #[serde(default)]
  lsk_sutra: String,
  #[serde(default)]
  tags: String,
  #[serde(default)]
  antarganas: String,
  #[serde(default)]
  upasargas: Vec<RawUpasarga>,
  /// Other spellings, comma-separated (म्लेछ् for म्लेच्छ्)
  #[serde(default)]
  searchterms: String,
}

#[derive(Deserialize)]
struct RawUpasarga {
  name: String,
  artha_hindi: String,
}

#[derive(Debug, Clone)]
pub struct Dhatu {
  /// `01.0001`: vidyut's Dhātupāṭha code
  pub number: String,
  /// Root as taught (एधँ)
  pub upadesha: String,
  /// Clean root (एध्)
  pub root: String,
  pub root_slp1: String,
  /// Empty for gaṇasūtras
  pub artha: String,
  pub gana: i16,
  /// `P` | `A` | `U`
  pub pada: Option<String>,
  pub it: Option<String>,
  pub extra: Option<String>,
  /// One of the 30 rules listed among the roots (घटादयो मितः), not a root
  pub ganasutra: bool,
  pub artha_en: String,
  pub artha_hi: String,
  pub karma: Option<&'static str>,
  pub sk: Option<u32>,
  pub lsk: Option<u32>,
  pub tags: Vec<String>,
  pub antarganas: Vec<String>,
  /// (upasarga, Hindi meaning of the root with it)
  pub upasargas: Vec<(String, String)>,
  pub spellings: Vec<String>,
}

fn words(s: &str) -> Vec<String> {
  s.split(',')
    .map(|w| nfc(w.trim()))
    .filter(|w| !w.is_empty())
    .collect()
}

impl From<RawDhatu> for Dhatu {
  fn from(r: RawDhatu) -> Self {
    let root = nfc(r.dhatu.trim());
    let tags = words(&r.tags);
    let ganasutra = tags.iter().any(|t| t == "ganasutra");
    let karma = match r.karma.as_str() {
      "S" => Some("सकर्मकः"),
      "A" => Some("अकर्मकः"),
      "D" => Some("द्विकर्मकः"),
      _ => None,
    };
    let artha_en = r.artha_english.trim().to_string();
    let artha_hi = nfc(r.artha_hindi.trim());
    let (sk, lsk) = (r.sk_sutra.parse().ok(), r.lsk_sutra.parse().ok());
    let extra: Vec<String> = [
      ganasutra.then(|| "गणसूत्रम्".to_string()),
      Some(artha_en.clone()),
      Some(artha_hi.clone()),
      karma.map(str::to_string),
      sk.map(|n: u32| format!("SK {n}")),
      lsk.map(|n: u32| format!("LSK {n}")),
    ]
    .into_iter()
    .flatten()
    .filter(|s| !s.is_empty())
    .collect();
    Dhatu {
      number: r.baseindex,
      // Gaṇasūtras have `-` here.
      upadesha: if ganasutra {
        root.clone()
      } else {
        nfc(r.aupadeshik.trim())
      },
      root_slp1: deva_key(&root),
      root,
      artha: nfc(r.artha.trim()),
      gana: r.gana.0 as i16,
      pada: matches!(r.pada.as_str(), "P" | "A" | "U").then_some(r.pada),
      it: match r.settva.as_str() {
        "S" => Some("सेट्"),
        "A" => Some("अनिट्"),
        "V" => Some("वेट्"),
        _ => None,
      }
      .map(str::to_string),
      extra: (!extra.is_empty()).then(|| extra.join(" · ")),
      ganasutra,
      artha_en,
      artha_hi,
      karma,
      sk,
      lsk,
      tags,
      antarganas: words(&r.antarganas),
      upasargas: r
        .upasargas
        .iter()
        .map(|u| (nfc(u.name.trim()), nfc(u.artha_hindi.trim())))
        .collect(),
      spellings: words(&r.searchterms),
    }
  }
}

/// All roots (and the gaṇasūtras between them) in Dhātupāṭha order.
pub fn parse_dhatus(dir: &Path) -> Result<Vec<Dhatu>> {
  Ok(
    read_json::<DataFile<RawDhatu>>(dir, DHATUS)?
      .data
      .into_iter()
      .map(Dhatu::from)
      .collect(),
  )
}

pub fn parse_dhatupatha_entries(dir: &Path) -> Result<Vec<Rec>> {
  Ok(parse_dhatus(dir)?.iter().map(dhatu_rec).collect())
}

fn dhatu_rec(d: &Dhatu) -> Rec {
  let mut lines = vec![
    format!("<b>{}</b> {}", escape(&d.upadesha), escape(&d.artha))
      .trim_end()
      .to_string(),
  ];
  let pada = d.pada.as_deref().map(|p| match p {
    "P" => "परस्मैपदी",
    "A" => "आत्मनेपदी",
    _ => "उभयपदी",
  });
  let facts: Vec<String> = [
    d.ganasutra.then(|| "गणसूत्रम्".to_string()),
    Some(format!("गणः {}", d.gana)),
    d.it.clone(),
    pada.map(str::to_string),
    d.karma.map(str::to_string),
    Some(format!(r#"<span class="ref">{}</span>"#, d.number)),
  ]
  .into_iter()
  .flatten()
  .collect();
  lines.push(facts.join(" · "));
  for artha in [&d.artha_en, &d.artha_hi] {
    if !artha.is_empty() {
      lines.push(escape(artha));
    }
  }
  if !d.upasargas.is_empty() {
    let list: Vec<String> = d
      .upasargas
      .iter()
      .map(|(u, a)| format!("<b>{}</b> {}", escape(u), escape(a)))
      .collect();
    lines.push(format!("<i>उपसर्गयोगे</i> {}", list.join(" · ")));
  }
  let refs: Vec<String> = [("SK", d.sk), ("LSK", d.lsk)]
    .iter()
    .filter_map(|(k, n)| n.map(|n| format!("{k} {n}")))
    .collect();
  if !refs.is_empty() {
    lines.push(format!("<small>{}</small>", refs.join(" · ")));
  }

  let mut data = json!({
    "number": d.number,
    "gana": d.gana,
    "pada": d.pada,
    "it": d.it,
    "artha": d.artha,
    "artha_en": d.artha_en,
    "artha_hi": d.artha_hi,
    "karma": d.karma,
    "sk": d.sk,
    "lsk": d.lsk,
    "tags": d.tags,
    "antarganas": d.antarganas,
    "upasargas": d.upasargas.iter()
      .map(|(u, a)| json!({ "upasarga": u, "artha_hi": a }))
      .collect::<Vec<_>>(),
  });
  if let Some(o) = data.as_object_mut() {
    o.retain(|_, v| {
      !v.is_null() && v.as_str() != Some("") && v.as_array().is_none_or(|a| !a.is_empty())
    });
  }
  Rec {
    headword: d.root.clone(),
    senses: vec![lines.join("<br>")],
    dhatu_number: Some(d.number.clone()),
    data: Some(data),
    gloss_en: (!d.artha_en.is_empty()).then(|| d.artha_en.clone()),
    keys: std::iter::once(&d.upadesha)
      .chain(&d.spellings)
      .map(|k| (deva_key(k), KeyKind::Variant))
      .collect(),
    ..Default::default()
  }
}

// ---------------------------------------------------------------- declensions

/// One declined word of `shabda/data2.txt`. Page numbers, given for seven
/// words, are left out.
#[derive(Deserialize)]
struct RawShabda {
  word: String,
  /// `P` | `S` | `N`, `A` for अस्मद् and युष्मद्
  linga: String,
  artha: String,
  artha_hin: String,
  artha_eng: String,
  /// Siddhāntakaumudī / Laghukaumudī numbers: `187, 188`
  sk: String,
  lsk: String,
  vyutpatti: String,
  shabda_notes: String,
  info: String,
  /// Rules and saṃjñās the declension depends on: `{"न_भूसुधियोः": true}`
  prakriya_options: Map<String, Value>,
  /// 24 cells joined by `;`, प्रथमा … सप्तमी, सम्बोधनम् (each form after `हे `);
  /// alternatives within a cell are joined by `-`
  forms: String,
}

impl RawShabda {
  /// Gender, named as in the Heritage tables.
  fn gender(&self) -> Result<&'static str> {
    Ok(match self.linga.as_str() {
      "P" => "पुमान्",
      "S" => "स्त्रीः",
      "N" => "नपुंसकम्",
      "A" => "त्रिषु", // the same in all three
      l => bail!("{}: unknown gender {l:?}", self.word),
    })
  }

  fn cells(&self) -> Result<Vec<Vec<String>>> {
    let cells: Vec<Vec<String>> = self
      .forms
      .split(';')
      .map(|c| {
        c.split('-')
          .map(|f| f.trim().trim_start_matches("हे ").trim())
          .filter(|f| !f.is_empty())
          .map(spaced)
          .collect()
      })
      .collect();
    if cells.len() != paradigms::DECLENSION_CELLS {
      bail!("{}: {} cells", self.word, cells.len());
    }
    Ok(cells)
  }

  /// `ParadigmNote` of `docs/api.md`; what the source leaves empty is absent.
  fn note(&self, sutras: &HashMap<String, String>) -> Result<Value> {
    let mut m = Map::new();
    for (k, v) in [
      ("artha", &self.artha),
      ("artha_hi", &self.artha_hin),
      ("artha_en", &self.artha_eng),
    ] {
      if !v.trim().is_empty() {
        m.insert(k.into(), nfc(v.trim()).into());
      }
    }
    for (k, v) in [
      ("vyutpatti", &self.vyutpatti),
      ("notes", &self.shabda_notes),
      ("info", &self.info),
    ] {
      if !v.trim().is_empty() {
        m.insert(k.into(), shabda_note_html(v, sutras).into());
      }
    }
    for (k, v) in [("sk", &self.sk), ("lsk", &self.lsk)] {
      let nums = v
        .split(',')
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .map(|n| n.parse::<u16>())
        .collect::<Result<Vec<_>, _>>()
        .with_context(|| format!("{}: {k} {v:?}", self.word))?;
      if !nums.is_empty() {
        m.insert(k.into(), json!(nums));
      }
    }
    let rules: Vec<String> = self
      .prakriya_options
      .iter()
      .filter(|(_, v)| **v == Value::Bool(true))
      .map(|(k, _)| spaced(k))
      .collect();
    if !rules.is_empty() {
      m.insert("rules".into(), json!(rules));
    }
    Ok(Value::Object(m))
  }
}

/// The notes add to the markup of the commentaries: `<qt>word</qt>`, `<b>`,
/// `<br>`, Uṇādi numbers (`<{UN4.223}>`) and links to declensions by their
/// number on the site (`<<पपी>> <{SH4.1}>`), which says nothing here.
fn shabda_note_html(raw: &str, sutras: &HashMap<String, String>) -> String {
  static SHABDA_REF: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\s*(?:\(<\{SH[\d.]+\}>\)|<\{SH[\d.]+\}>)").unwrap());
  // `<वार्त्तिकम्>>` and `<<सूत्रम्>`: a bracket is missing in ten notes.
  static HALF_OPEN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(^|[^<])<([\u{0900}-\u{097F}])").unwrap());
  static HALF_CLOSED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"([\u{0900}-\u{097F}])>([^>]|$)").unwrap());
  static CITATION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"<<([^<>\[\]\n]+)>>\s*\[\[([\d.]+)\]\]").unwrap());
  let raw = HALF_OPEN.replace_all(raw, "$1<<$2");
  let raw = HALF_CLOSED.replace_all(&raw, "$1>>$2");
  // Five sūtras are cited under wrong numbers (नेयङुवङ्… 1.4.4 as 1.3.4):
  // the text decides, when it is that of one other sūtra.
  let raw = CITATION.replace_all(&raw, |c: &regex::Captures| {
    let ids: Vec<&str> = sutras
      .iter()
      .filter(|(_, text)| *text == c[1].trim())
      .map(|(id, _)| id.as_str())
      .collect();
    match ids[..] {
      [id] => format!("<<{}>> [[{}]]", &c[1], short_sutra_id(id)),
      _ => c[0].to_string(),
    }
  });
  let s = SHABDA_REF
    .replace_all(&raw, "")
    .replace("<qt>", "‘")
    .replace("</qt>", "’")
    .replace("<b>", "<!")
    .replace("</b>", "!>")
    .replace("<br>", "\n")
    .replace("<{UN", " <{उणादिः ");
  // One vārttika is closed but not opened.
  ashtadhyayi_to_html(&s, sutras, AshtaOpts::default()).replace("!&gt;", "")
}

/// `न_भूसुधियोः` → `न भूसुधियोः`
fn spaced(s: &str) -> String {
  nfc(&s.replace('_', " "))
}

/// What tells words of one stem and gender apart: the first meaning of each,
/// else all its meanings, else these numbered.
fn distinct_meanings(arthas: &[&str]) -> Vec<String> {
  let unique = |v: &[String]| v.iter().collect::<HashSet<_>>().len() == v.len();
  let first: Vec<String> = arthas
    .iter()
    .map(|a| nfc(a.split(',').next().unwrap_or(a).trim()))
    .collect();
  if unique(&first) {
    return first;
  }
  let full: Vec<String> = arthas.iter().map(|a| nfc(a.trim())).collect();
  if unique(&full) {
    return full;
  }
  full
    .iter()
    .enumerate()
    .map(|(i, a)| format!("{a} ({})", i + 1))
    .collect()
}

/// The curated declensions, in the order of the file.
pub fn parse_shabdas(dir: &Path) -> Result<Vec<Paradigm>> {
  let sutras: HashMap<String, String> = parse_sutras(dir)?.into_iter().collect();
  let raw = read_json::<DataFile<RawShabda>>(dir, SHABDAS)?.data;
  let mut homonyms: HashMap<(&str, &str), Vec<usize>> = HashMap::new();
  for (i, s) in raw.iter().enumerate() {
    homonyms.entry((&s.word, &s.linga)).or_default().push(i);
  }
  let mut meaning: HashMap<usize, String> = HashMap::new();
  for ids in homonyms.values().filter(|ids| ids.len() > 1) {
    let arthas: Vec<&str> = ids.iter().map(|&i| raw[i].artha.as_str()).collect();
    meaning.extend(ids.iter().copied().zip(distinct_meanings(&arthas)));
  }
  raw
    .iter()
    .enumerate()
    .map(|(i, s)| {
      let gender = s.gender()?;
      let label = match meaning.get(&i) {
        Some(m) => format!("{gender} · {m}"),
        None => gender.to_string(),
      };
      Ok(paradigms::declension(
        spaced(s.word.trim()),
        label,
        gender,
        &s.cells()?,
        s.note(&sutras)?,
      ))
    })
    .collect()
}

#[cfg(test)]
mod tests {
  use super::*;

  fn sutra(json: &str) -> RawSutra {
    serde_json::from_str(json).unwrap()
  }

  #[test]
  fn sutrartha() {
    let s = sutra(
      r#"{"i":"14003","a":"1","p":"4","n":"3","s":"यू स्त्र्याख्यौ नदी","skn":"266","lskn":"0",
      "pc":"यू$S$$$1##नदी$S$1$1$##च$S$0$0$##स्यात्$T$$$","type":"AD$नद्यधिकारः$14006",
      "an":"वृद्धिः$11001","ad":"कारके$1$4$23","ss":"यू  नदी "}"#,
    );
    assert_eq!(s.id(), "1.4.003");
    let sutras = [("1.1.001", "वृद्धिरादैच्"), ("1.4.023", "कारके")]
      .map(|(k, v)| (k.to_string(), v.to_string()))
      .into();
    let r = sutrartha_rec(&s, "Called 'नदी'.".into(), &sutras);
    assert_eq!(
      r.senses[0],
      "Called 'नदी'.<br><br><b>सम्पूर्णसूत्रम्</b> यू नदी\
       <br><b>पदच्छेदः</b> यू <small>लुप्तप्रथमा</small> · नदी <small>1/1</small> · च <small>अव्ययम्</small> · स्यात् <small>क्रियापदम्</small>\
       <br><b>अनुवृत्तिः</b> <a data-q=\"वृद्धिरादैच्\">वृद्धिः</a> <span class=\"ref\">1.1.1</span>\
       <br><b>अधिकारः</b> <a data-q=\"कारके\">कारके</a> <span class=\"ref\">1.4.23</span>\
       <br><b>सूत्रप्रकारः</b> अधिकारः (नद्यधिकारः), <span class=\"ref\">1.4.6</span> यावत्\
       <br><span class=\"ref\">SK 266</span>"
    );
    assert_eq!(r.gloss_en.as_deref(), Some("Called ' '."));
    let d = r.data.unwrap();
    assert_eq!(d["anuvrtti"][0]["sutra_id"], "1.1.001");
    assert_eq!(d["type"][0]["until"], "1.4.006");
    assert_eq!(d["sk"], 266);
    assert!(d.get("lsk").is_none());
  }

  #[test]
  fn commentary_leads() {
    let none = HashMap::new();
    let f = |t, o| commentary_html(t, "अदेङ् गुणः", &none, o);
    let sa = AshtaOpts::default();
    assert_eq!(f("<<अदेङ् गुणः>> - अदेङ्गुणः ।", sa), "अदेङ्गुणः ।");
    assert_eq!(f("<<वृद्धिरादैच्>> - आच्च ।", sa), "<b>वृद्धिरादैच्</b><br>आच्च ।");
    assert_eq!(f("<<गुण आमन्त्रणे>> अस्मात्", sa), "‘गुण आमन्त्रणे’ अस्मात्");
    let en = AshtaOpts {
      english: true,
      ..sa
    };
    assert_eq!(f("Meaning.\nMore.", en), "<b>Meaning.</b><br>More.");
  }

  #[test]
  fn dhatu() {
    let r: RawDhatu = serde_json::from_str(
      r#"{"baseindex":"01.0002","dhatu":"एध्","aupadeshik":"एधँ","gana":"1","pada":"A","settva":"S",
      "karma":"A","artha":"वृद्धौ","artha_english":"to grow","artha_hindi":"बढना","sk_sutra":"2232",
      "lsk_sutra":"506","upasargas":[{"name":"सम्","artha_hindi":"समृद्ध होना"}]}"#,
    )
    .unwrap();
    let d = Dhatu::from(r);
    assert_eq!(d.root_slp1, "eD");
    assert_eq!(
      (d.pada.as_deref(), d.it.as_deref()),
      (Some("A"), Some("सेट्"))
    );
    assert_eq!(
      d.extra.as_deref(),
      Some("to grow · बढना · अकर्मकः · SK 2232 · LSK 506")
    );
    let rec = dhatu_rec(&d);
    assert_eq!(
      rec.senses[0],
      "<b>एधँ</b> वृद्धौ<br>गणः 1 · सेट् · आत्मनेपदी · अकर्मकः · <span class=\"ref\">01.0002</span>\
       <br>to grow<br>बढना<br><i>उपसर्गयोगे</i> <b>सम्</b> समृद्ध होना<br><small>SK 2232 · LSK 506</small>"
    );
    assert_eq!(rec.gloss_en.as_deref(), Some("to grow"));
    assert_eq!(rec.data.unwrap()["upasargas"][0]["upasarga"], "सम्");
  }

  /// Checks against the real files; skipped where they were not downloaded.
  fn data_dir() -> Option<std::path::PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("dict_data");
    dir.join(SUTRAS).exists().then_some(dir)
  }

  #[test]
  fn all_sutras_and_commentaries() {
    let Some(dir) = data_dir() else { return };
    let sutras = parse_sutras(&dir).unwrap();
    assert_eq!(sutras.len(), 3983);
    assert_eq!(sutras[0], ("1.1.001".into(), "वृद्धिरादैच्".into()));
    let text = |id: &str| &sutras.iter().find(|s| s.0 == id).unwrap().1;
    assert_eq!(text("6.1.077"), "इको यणचि");
    for (slug, n) in [
      ("sutrartha-en", 3983),
      ("vasu-en", 3983),
      ("sutra-prayogas", 1710),
      ("kashika", 3983),
      ("varttika", 516),
      ("mahabhashya", 1702),
      ("nyasa", 3432),
      ("laghu-kaumudi", 1254),
      ("balamanorama", 2914),
      ("tattvabodhini", 2477),
    ] {
      let all = super::super::sources::all();
      let recs = (all.iter().find(|s| s.slug == slug).unwrap().parse)(&dir).unwrap();
      assert_eq!(recs.len(), n, "{slug}");
      for r in &recs {
        for html in &r.senses {
          // Every bit of source markup was understood.
          for left in [
            "&lt;&lt;",
            "[[",
            "`",
            "{$",
            "&lt;{",
            "&lt;!",
            "&lt;i&gt;",
            "#1",
          ] {
            assert!(!html.contains(left), "{slug} {:?}: {left}", r.sutra_id);
          }
          assert_eq!(html.matches("<i>").count(), html.matches("</i>").count());
          assert_eq!(html.matches("<b>").count(), html.matches("</b>").count());
        }
      }
    }
    let en = parse_sutrartha(&dir).unwrap();
    assert_eq!(en.iter().filter(|r| r.gloss_en.is_some()).count(), 837);
  }

  #[test]
  fn all_dhatus() {
    let Some(dir) = data_dir() else { return };
    let dhatus = parse_dhatus(&dir).unwrap();
    assert_eq!(dhatus.len(), 2259);
    assert_eq!(dhatus.iter().filter(|d| d.ganasutra).count(), 30);
    assert_eq!(dhatus[0].number, "01.0001");
    let known = |d: &&Dhatu| crate::vidyut::prakriya::root(&d.number).is_some();
    assert_eq!(dhatus.iter().filter(known).count(), 2229);
    for d in dhatus.iter().filter(|d| !d.ganasutra) {
      assert!(d.pada.is_some() && d.it.is_some() && !d.artha.is_empty());
      assert!(d.number.starts_with(&format!("{:02}.", d.gana)));
    }
  }

  #[test]
  fn homonym_labels() {
    assert_eq!(distinct_meanings(&["क, ख", "ग"]), ["क", "ग"]);
    assert_eq!(distinct_meanings(&["क, ख", "क"]), ["क, ख", "क"]);
    assert_eq!(distinct_meanings(&["क", "क"]), ["क (1)", "क (2)"]);
  }

  #[test]
  fn shabda_notes() {
    let f = |s: &str| shabda_note_html(s, &HashMap::new());
    assert_eq!(
      f("<b>प्रथमा</b> <qt>एह</qt>-आदेशः\n--> [<<नञि>> <{UN4.223}>इति]"),
      "<b>प्रथमा</b> ‘एह’-आदेशः<br>--&gt; [‘नञि’ <span class=\"ref\">उणादिः 4.223</span>इति]"
    );
    let sutras = [
      ("1.3.004", "न विभक्तौ तुस्माः"),
      ("1.4.004", "नेयङुवङ्स्थानावस्त्री"),
    ]
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .into();
    assert_eq!(
      shabda_note_html("<<नेयङुवङ्स्थानावस्त्री>> [[1.3.4]]", &sutras),
      "<a data-q=\"नेयङुवङ्स्थानावस्त्री\">नेयङुवङ्स्थानावस्त्री</a> <span class=\"ref\">1.4.4</span>"
    );
    assert_eq!(f("<अ इ>> <<उ> ए"), "‘अ इ’ ‘उ’ ए");
    assert_eq!(
      f("क (<{SH4.4}>)-सदृशानि, <<पपी>> <{SH4.1}> -सदृशानि"),
      "क-सदृशानि, ‘पपी’ -सदृशानि"
    );
  }

  /// The real file (skipped where it is absent).
  #[test]
  fn shabdas_file() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("dict_data");
    if !dir.join(SHABDAS).exists() {
      return;
    }
    let all = parse_shabdas(&dir).unwrap();
    assert_eq!(all.len(), 9007);
    let by_label = |l: &str| all.iter().filter(|p| p.tables[0]["label"] == l).count();
    assert_eq!(
      ["पुमान्", "स्त्रीः", "नपुंसकम्", "त्रिषु"].map(by_label),
      [4791, 2108, 2106, 2]
    );

    let mut layouts = HashSet::new();
    let mut seen = HashSet::new();
    let mut nforms = 0;
    for p in &all {
      let (word, table) = (&p.lemma, &p.tables[0]);
      let label = p.label.as_deref().unwrap();
      assert!(!deva_key(word).is_empty(), "{word}");
      assert!(seen.insert((word, label)), "{word} {label}: ambiguous");
      let (layout, forms) = paradigms::split_layout(&p.tables).unwrap();
      assert_eq!(
        paradigms::expand_layout(&layout, &forms),
        p.tables,
        "{word}"
      );
      layouts.insert(layout.to_string());

      // Every form shown is indexed under its cell, without the हे.
      let index: HashMap<&str, &Vec<i16>> = p.forms.iter().map(|(k, c)| (k.as_str(), c)).collect();
      assert!(!index.is_empty(), "{word}");
      nforms += index.len();
      let rows = table["rows"].as_array().unwrap();
      let cells = rows.iter().flat_map(|r| r["cells"].as_array().unwrap());
      for (n, cell) in cells.enumerate() {
        for f in cell.as_array().unwrap().iter().map(|f| f.as_str().unwrap()) {
          assert!(!f.contains(['-', '_', ';']) && !f.starts_with("हे "), "{f}");
          assert!(index[deva_key(f).as_str()].contains(&(n as i16)), "{f}");
        }
      }
      for k in ["vyutpatti", "notes", "info"] {
        let html = table["note"][k].as_str().unwrap_or("");
        // Arrows (`-->`) are the only escaped `<` / `>` left.
        let text = html.replace("--&gt;", "");
        for left in ["[[", "]]", "&lt;", "&gt;", "‘‘", "SH4", "UN"] {
          assert!(!text.contains(left), "{word} {k}: {left} in {html}");
        }
      }
    }
    assert_eq!(layouts.len(), 4); // one per gender label
    println!("ashtadhyayi_shabda: {} tables, {nforms} forms", all.len());

    let get = |word: &str| all.iter().filter(|p| p.lemma == word).collect::<Vec<_>>();
    let analyses = |p: &Paradigm, form: &str| {
      let (_, cells) = p.forms.iter().find(|(k, _)| *k == deva_key(form)).unwrap();
      paradigms::describe_cells(&p.tables, cells)
    };

    let rama = get("राम")[0];
    assert_eq!(rama.label.as_deref(), Some("पुमान्"));
    assert_eq!(analyses(rama, "रामेण"), "पुमान् · तृतीया · एकवचनम्");
    assert_eq!(analyses(rama, "राम"), "पुमान् · सम्बोधनम् · एकवचनम्");
    assert_eq!(analyses(rama, "रामात्"), "पुमान् · पञ्चमी · एकवचनम्");
    let note = &rama.tables[0]["note"];
    assert_eq!(note["artha_en"], "Lord Ram");
    assert_eq!(note["sk"][0], 187);
    assert!(note.get("vyutpatti").is_none());

    let sudhi = get("सुधी");
    let labels: Vec<_> = sudhi.iter().filter_map(|p| p.label.as_deref()).collect();
    assert_eq!(
      labels,
      [
        "पुमान्",
        "स्त्रीः · उत्तमा ध्यायिका",
        "स्त्रीः · शोभना बुद्धिः",
        "नपुंसकम्"
      ]
    );
    assert_eq!(
      analyses(sudhi[0], "सुधियौ"),
      "पुमान् · प्रथमा · द्विवचनम्; पुमान् · द्वितीया · द्विवचनम्; पुमान् · सम्बोधनम् · द्विवचनम्"
    );
    let note = &sudhi[0].tables[0]["note"];
    assert!(note["vyutpatti"].as_str().unwrap().contains("3.2.178"));
    assert!(
      note["rules"]
        .as_array()
        .unwrap()
        .contains(&json!("न भूसुधियोः"))
    );

    let dadhi = get("दधि")[0];
    assert_eq!(
      dadhi.tables[0]["rows"][6]["cells"][0],
      json!(["दध्नि", "दधनि"])
    );
    assert_eq!(dadhi.tables[0]["rows"][7]["cells"][0], json!(["दधि", "दधे"]));
    assert_eq!(
      analyses(dadhi, "दधिभ्याम्"),
      ["तृतीया", "चतुर्थी", "पञ्चमी"]
        .map(|v| format!("नपुंसकम् · {v} · द्विवचनम्"))
        .join("; ")
    );
    assert_eq!(
      analyses(get("पथिन्")[0], "पन्थाः"),
      "पुमान् · प्रथमा · एकवचनम्; पुमान् · सम्बोधनम् · एकवचनम्"
    );
    assert!(analyses(get("द्यो")[0], "द्यौः").starts_with("स्त्रीः · प्रथमा · एकवचनम्"));
    assert_eq!(get("द्वि").len(), 3);
    assert_eq!(
      analyses(get("द्वि")[0], "द्वौ"),
      "पुमान् · प्रथमा · द्विवचनम्; पुमान् · द्वितीया · द्विवचनम्"
    );
    assert_eq!(
      get("द्वि")[0].tables[0]["rows"][0]["cells"],
      json!([[], ["द्वौ"], []])
    );
    assert_eq!(get("अस्मद्")[0].label.as_deref(), Some("त्रिषु"));
    assert_eq!(get("अतिथीनां सपर्या").len(), 1);
  }
}
