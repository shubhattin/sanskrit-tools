//! Cologne Digital Sanskrit Dictionaries, `csl-orig` v02 text files
//! (`dict_data/v2/cologne/*.txt`, fetched by `scripts/fetch-cologne.sh`).
//!
//! A file is a series of records `<L>num<pc>page<k1>key<k2>headword…` / body /
//! `<LEND>`; everything outside them (licence headers, page and letter
//! headings) is ignored. Bodies mix XML-like tags, `{#SLP1#}`, `{@bold@}`,
//! `{%italic%}` and per-work layout marks. Each work first has its own marks
//! turned into the common markup (`prepare`), then one renderer ([`Render`])
//! writes the HTML: only the tags of `docs/api.md`, always balanced, unknown
//! markup dropped.

use super::markup::{self, collapse_breaks, escape};
use super::sources::{KeyKind, Rec};
use crate::translit::{clean_slp1, iast_key, nfc, slp1_to_deva};
use anyhow::{Context, Result};
use regex::{Captures, Regex};
use serde_json::json;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::LazyLock;

macro_rules! re {
  ($p:expr) => {{
    static RE: LazyLock<Regex> = LazyLock::new(|| Regex::new($p).unwrap());
    &*RE
  }};
}

fn read(dir: &Path, rel: &str) -> Result<String> {
  let p = dir.join(rel);
  let text = std::fs::read_to_string(&p)
    .with_context(|| format!("reading {p:?} (run scripts/fetch-cologne.sh)"))?;
  Ok(nfc(&text))
}

// ---------------------------------------------------------------- records

struct Raw<'a> {
  /// Record number: the target of `{{Lbody=…}}`.
  num: &'a str,
  page: &'a str,
  k1: &'a str,
  k2: &'a str,
  /// Verse number (`armh`)
  vn: &'a str,
  body: &'a str,
}

fn records(text: &str) -> Vec<Raw<'_>> {
  let mut out = Vec::new();
  let mut open: Option<(&str, usize)> = None;
  let mut pos = 0;
  for line in text.split_inclusive('\n') {
    let start = pos;
    pos += line.len();
    if line.starts_with("<L>") {
      open = Some((line.trim_end(), pos));
    } else if line.starts_with("<LEND>")
      && let Some((head, body)) = open.take()
    {
      let field = |tag: &str| {
        head
          .split_once(tag)
          .map(|(_, v)| v.split('<').next().unwrap_or("").trim())
          .unwrap_or("")
      };
      out.push(Raw {
        num: field("<L>"),
        page: field("<pc>"),
        k1: field("<k1>"),
        k2: field("<k2>"),
        vn: field("<vn>"),
        body: &text[body..start],
      });
    }
  }
  out
}

/// `{{Lbody=N}}` (an alternate headword) stands for the body of record N.
/// Three records of Apte name themselves: the record before is meant.
fn resolve<'a>(recs: &[Raw<'a>], by_num: &HashMap<&str, usize>, mut i: usize) -> &'a str {
  let mut body = recs[i].body;
  for _ in 0..4 {
    // Some are mistyped: `{{Lbody-N}}`, `{{Lbody=N}`, `{{N}}`.
    let Some(c) = re!(r"^\s*\{\{(?:Lbody[=-])?([0-9.]+)\}").captures(body) else {
      break;
    };
    i = match by_num.get(&c[1]) {
      Some(&j) if j == i => i.saturating_sub(1),
      Some(&j) => j,
      None => return "",
    };
    body = recs[i].body;
  }
  body
}

// ---------------------------------------------------------------- works

type StemOf = fn(&str, &str, &str) -> Option<String>;

/// How one work is marked up.
pub struct Work {
  pub file: &'static str,
  /// Work-specific marks → common markup.
  prepare: fn(&str) -> String,
  /// The body is bare SLP1 (no `{#…#}` / `<s>`).
  sa_body: bool,
  /// Wrap Sanskrit in `span.sa` (works in another language).
  sa_span: bool,
  /// Always show the printed headword (it is in IAST, or a Dhātupāṭha line).
  show_head: bool,
  /// `{@…@}` words are references to other headwords (Edgerton).
  bold_refs: bool,
  /// Meanings are in English: fill `gloss_en`.
  english: bool,
  /// Headwords are roots: link them to the Dhātupāṭha.
  roots: bool,
  /// Headwords are declined (ज्ञानम्): their stem from `k1`, the printed
  /// headword and the body, to be indexed too.
  stem: Option<StemOf>,
}

const ENGLISH: Work = Work {
  file: "",
  prepare: prepare_plain,
  sa_body: false,
  sa_span: true,
  show_head: false,
  bold_refs: false,
  english: true,
  roots: false,
  stem: None,
};
const SANSKRIT: Work = Work {
  prepare: prepare_sanskrit,
  sa_body: true,
  sa_span: false,
  english: false,
  ..ENGLISH
};

pub const MW: Work = Work {
  file: "v2/cologne/mw.txt",
  prepare: prepare_mw,
  ..ENGLISH
};
pub const APTE: Work = Work {
  file: "v2/cologne/ap.txt",
  prepare: prepare_apte,
  stem: Some(stem_apte),
  ..ENGLISH
};
pub const MACDONELL: Work = Work {
  file: "v2/cologne/md.txt",
  ..ENGLISH
};
pub const SHABDA_SAGARA: Work = Work {
  file: "v2/cologne/shs.txt",
  prepare: prepare_shs,
  ..ENGLISH
};
pub const BHSD: Work = Work {
  file: "v2/cologne/bhs.txt",
  show_head: true,
  bold_refs: true,
  ..ENGLISH
};
pub const PURANA_INDEX: Work = Work {
  file: "v2/cologne/pui.txt",
  show_head: true,
  ..ENGLISH
};
pub const VACASPATYAM: Work = Work {
  file: "v2/cologne/vcp.txt",
  ..SANSKRIT
};
pub const KALPADRUMA: Work = Work {
  file: "v2/cologne/skd.txt",
  stem: Some(stem_kalpadruma),
  ..SANSKRIT
};
pub const KRDANTA: Work = Work {
  file: "v2/cologne/krm.txt",
  prepare: prepare_krdanta,
  sa_body: false,
  show_head: true,
  roots: true,
  ..SANSKRIT
};

/// A dictionary: contiguous records of one headword (`k1`) → one entry.
pub fn parse(dir: &Path, w: &Work) -> Result<Vec<Rec>> {
  Ok(parse_text(&read(dir, w.file)?, w))
}

fn parse_text(text: &str, w: &Work) -> Vec<Rec> {
  let recs = records(text);
  let by_num: HashMap<&str, usize> = recs.iter().enumerate().map(|(i, r)| (r.num, i)).collect();
  let words: HashSet<&str> = recs.iter().map(|r| r.k1).collect();
  let mut out: Vec<Rec> = Vec::new();
  let mut last_key = "";
  let mut last_head = String::new();
  for (i, r) in recs.iter().enumerate() {
    if out.is_empty() || r.k1 != last_key {
      out.push(Rec {
        headword: slp1_to_deva(r.k1),
        dhatu_root_key: w.roots.then(|| clean_slp1(r.k1)),
        ..Default::default()
      });
      last_key = r.k1;
      last_head.clear();
    }
    let rec = out.last_mut().unwrap();
    let body = (w.prepare)(&corrected(resolve(&recs, &by_num, i)));
    let (head, text) = body.split_once('¦').unwrap_or(("", &body));

    // The printed headword is shown where it says more than the entry's title
    // (homonym number, accents, division, variants), once per run of records.
    let mut sense = String::new();
    if w.show_head || !same_word(head, r.k1) {
      let html = Render::new(w, &words, false).run(head);
      if html != last_head {
        sense.push_str(&html);
        last_head = html;
      }
    }
    let text = if w.show_head {
      text
    } else {
      text.trim_start_matches([',', '.', ';', ' ', '\n'])
    };
    let html = Render::new(w, &words, true).run(text);
    if !sense.is_empty() && !html.is_empty() && !html.starts_with([',', '.', ';', ')', ']']) {
      sense.push(' ');
    }
    sense.push_str(&html);
    if !sense.is_empty() && !rec.senses.contains(&sense) {
      rec.senses.push(sense);
    }

    if let Some(stem) = w.stem.and_then(|stem| stem(r.k1, head, text)) {
      push_key(&mut rec.keys, stem, KeyKind::Pratipadika);
    }
    for v in variants(r.k1, r.k2) {
      push_key(&mut rec.keys, v, KeyKind::Variant);
    }
  }
  if w.english {
    for rec in &mut out {
      rec.gloss_en = Some(markup::english_gloss(&rec.senses));
    }
  }
  out
}

fn push_key(keys: &mut Vec<(String, KeyKind)>, key: String, kind: KeyKind) {
  if !key.is_empty() && !keys.iter().any(|(k, _)| *k == key) {
    keys.push((key, kind));
  }
}

/// Is the printed headword just `k1` again?
fn same_word(head: &str, k1: &str) -> bool {
  let plain = head.replace("{#", "").replace("#}", "");
  let plain = re!(r"</?s>").replace_all(&plain, "");
  let plain = plain.trim_matches(|c: char| c.is_whitespace() || ",.;".contains(c));
  plain.is_empty() || plain == k1
}

/// Stem of a nominative headword of Apte: `jYAnam` → `jYAna`, `agniH` →
/// `agni`. Verb roots in `-am` (`anugam`, `Bram`) and adverbs in `-am` are
/// left alone unless the headword is printed as derived from that stem
/// (`{#ajasra#} + .{@{#-sram#}@}`).
fn stem_apte(k1: &str, head: &str, text: &str) -> Option<String> {
  let strip = |k: &str| -> Option<String> {
    let s = match k.strip_suffix('H') {
      Some(s) => s,
      None if k.ends_with("am") && k.len() > 3 => &k[..k.len() - 1],
      None => return None,
    };
    (!s.is_empty()).then(|| s.to_string())
  };
  let s = strip(k1)?;
  let start: String = text.chars().take(60).collect();
  if re!(r"^\s*\d+(?:\.?\s*,?\s*\d+)*\.?\s*<ab>[PUĀA]\.</ab>").is_match(&start) {
    return None;
  }
  if re!(r"<lex>\s*(?:ind|pron|adv)\.").is_match(&start) {
    let base = re!(r"\{#([A-Za-z]+)[#,]").captures(head)?;
    let base = &base[1];
    if base == k1 || strip(base).as_deref().unwrap_or(base) != s {
      return None;
    }
  }
  Some(s)
}

/// Stem of a nominative headword of the Śabdakalpadruma, which gives the final
/// that the nominative hides: `aMSaBAk¦, [j]` → `aMSaBAj`, `akarttA¦, [f]` →
/// `akarttf`.
fn stem_kalpadruma(k1: &str, _: &str, text: &str) -> Option<String> {
  let end = re!(r"[aAiIuUfFxXeEoO][^aAiIuUfFxXeEoO]*$").find(k1)?;
  let (base, end) = k1.split_at(end.start());
  let (vowel, tail) = end.split_at(1);
  let Some(c) = re!(r"^(?:[A-Za-z]+, *)?\[ *([a-zA-Z]+)[ ,]*\]").captures(text) else {
    let word = re!(r"^vya\b").is_match(text);
    return match end {
      "aH" | "iH" | "uH" | "IH" | "UH" | "aM" if !word => Some(format!("{base}{vowel}")),
      _ => None,
    };
  };
  let end = match (&c[1], vowel, tail) {
    ("n", "A" | "a", _) => "an".to_string(),
    ("n", "I" | "i", _) => "in".to_string(),
    ("f" | "tf", "A", "") => "f".to_string(),
    ("s", "A" | "a", _) => "as".to_string(),
    ("t", "A" | "a", "n") => "at".to_string(),
    ("s", "i" | "u", "H") => format!("{vowel}s"),
    (x, _, t) if x.len() == 1 && x != "s" && !t.is_empty() => format!("{vowel}{x}"),
    _ => return None,
  };
  Some(format!("{base}{end}"))
}

/// Split on commas outside parentheses so parenthesized lists like
/// `klama (u, Ba, Ya, ira) klamu` aren't cut into bogus standalone words.
fn split_top_commas(s: &str) -> Vec<&str> {
  let mut out = Vec::new();
  let mut depth = 0usize;
  let mut start = 0usize;
  for (i, ch) in s.char_indices() {
    match ch {
      '(' => depth += 1,
      ')' => depth = depth.saturating_sub(1),
      ',' if depth == 0 => {
        out.push(s[start..i].trim());
        start = i + 1;
      }
      _ => {}
    }
  }
  out.push(s[start..].trim());
  out
}

/// Other headwords in `k2`: whole words of a list (`tAtaka, tAtuka`) and the
/// reading in brackets, which replaces as many syllables before it
/// (`kuve(be)ra` = kuvera / kubera).
fn variants(k1: &str, k2: &str) -> Vec<String> {
  if !k2.contains([',', '(']) {
    return Vec::new();
  }
  let mut out: Vec<String> = Vec::new();
  let mut push = |s: String| {
    if s.len() > 1 && s != k1 && !out.contains(&s) {
      out.push(s);
    }
  };
  for word in split_top_commas(k2)
    .into_iter()
    .map(|w| w.trim_end_matches(','))
  {
    if re!(r"^[A-Za-z][A-Za-z-]*[A-Za-z]$").is_match(word) {
      push(clean_slp1(word));
    } else if let Some(c) = re!(r"^([A-Za-z-]+)\(([A-Za-z]+)\)([A-Za-z-]*)$").captures(word) {
      if c[1].ends_with('-') {
        continue;
      }
      let (mut pre, alt) = (clean_slp1(&c[1]), &c[2]);
      let tail = clean_slp1(&c[3]);
      let vowel = |c: char| "aAiIuUfFxXeEoO".contains(c);
      let syllables = alt.chars().filter(|c| vowel(*c)).count();
      if syllables == 0 || alt.starts_with(vowel) {
        continue;
      }
      let mut ok = true;
      for step in 0..syllables {
        let pat = if step == 0 && !alt.ends_with(vowel) {
          re!(r"[^aAiIuUfFxXeEoO]*[aAiIuUfFxXeEoO][^aAiIuUfFxXeEoO]*$")
        } else {
          re!(r"[^aAiIuUfFxXeEoOMH]*[aAiIuUfFxXeEoO][MH]?$")
        };
        let Some(m) = pat.find(&pre) else {
          ok = false;
          break;
        };
        pre.truncate(m.start());
      }
      if !ok || (pre.is_empty() && tail.is_empty()) {
        continue;
      }
      // `gaqqu(qU)kaH`: only the second of a double consonant is replaced.
      let onset = |s: &str| s.find(vowel).unwrap_or(s.len());
      let word = clean_slp1(&c[1]);
      let (old, new) = (&word[pre.len()..], &alt[..onset(alt)]);
      if let Some(kept) = old[..onset(old)].strip_suffix(new) {
        pre.push_str(kept);
      }
      push(format!("{pre}{alt}{tail}"));
    }
  }
  out
}

// ------------------------------------------------------- per-work preparation

/// Editorial corrections `{{old->new||date|by|url|note}}` and
/// `<chg><old>…</old><new>…</new></chg>`: keep the corrected text.
fn corrected(s: &str) -> String {
  // `old` / `new` may themselves contain braces (`{?}`, `{#…#}`): match lazily
  // up to the metadata separator `||` (or the closing `}}` when absent).
  let s = re!(r"(?s)\{\{.*?->(.*?)(?:\|\|.*?)?\}\}").replace_all(s, "$1");
  if !s.contains("<old>") {
    return s.into_owned();
  }
  // One headword's correction lost its Sanskrit tag.
  let s =
    re!(r"<old><s>[^<]*(?:<srs/>[^<]*)*</s></old><new>([^<]+)</new>").replace_all(&s, "<s>$1</s>");
  re!(r"(?s)<old>.*?</old>").replace_all(&s, "").into_owned()
}

/// A page break inside a hyphenated word goes after the word; the hyphen of a
/// line break is dropped, except before a capital (`Jamison-⏎Brereton`; case
/// means nothing in SLP1).
fn join_hyphens(s: &str, slp1: bool) -> String {
  let s = re!(r"-\n(\[Page[^\]]*\])\n[ \t]*(\S+)").replace_all(s, "-\n$2 $1");
  // Borooah and MW (E-S) repeat the hyphen on the next line.
  let s = re!(r"(?i)\b(well|self|non|half|ill)-\n-").replace_all(&s, "$1-");
  re!(r"(\p{L})-\n[ \t]*-?(\p{L})")
    .replace_all(&s, |c: &Captures| {
      let (a, b) = (&c[1], &c[2]);
      let upper = |s: &str| s.chars().all(char::is_uppercase);
      match !slp1 && upper(b) && !upper(a) {
        true => format!("{a}-{b}"),
        false => format!("{a}{b}"),
      }
    })
    .into_owned()
}

fn prepare_plain(s: &str) -> String {
  // 🞄 marks the line ends of the print (Macdonell).
  // A word hyphenated between two marked runs: `{%Bhādra-%}⏎{%pada%}`.
  let s = re!(r"-(?:%\}\n\{%|@\}\n\{@|#\}\n\{#)").replace_all(s, "");
  join_hyphens(&s.replace('🞄', ""), false).replace('\n', " ")
}

fn prepare_shs(s: &str) -> String {
  let s = prepare_plain(&s.replace("<Poem>", "<br/>"));
  let s = re!(r"\s(\d{1,2}\. ?[A-Z(])").replace_all(&s, "<br/>$1");
  re!(r"\sE\. ").replace_all(&s, "<br/>E. ").into_owned()
}

fn prepare_mw(s: &str) -> String {
  s.replace("<srs/>", "").replace('\n', " ")
}

fn prepare_apte(s: &str) -> String {
  let s = s.replace(['▪', '€'], "").replace('−', "—");
  // `{#divya#} + .{@{#-vyam#}@}`, `… + .({@{#-gniH#}@})`: a derived headword.
  let s = re!(r"\s\+\s\.?\(?\{@(\{#[^#]*#\})@\}\)?").replace_all(&s, " ($1)");
  let s = re!(r"#\}-\n(\[Page[^\]]*\])\n\s*\{#([^#]*)#\}").replace_all(&s, "$2#} $1");
  let s = join_hyphens(&s, false);
  let s = re!(r"\s*∙²(\d+)\s*").replace_all(&s, "<br/>{@$1@} ");
  let s = re!(r"\s*∙³").replace_all(&s, "<br/>");
  let s = re!(r"\s*\.━").replace_all(&s, "<br/>");
  let s = s.replace('∙', "").replace('━', "—");
  // A Sanskrit run wrapped over lines is one run.
  let s = re!(r"#\}[ \t]*\n[ \t]*\{#").replace_all(&s, " ");
  s.replace('\n', " ")
}

/// Vācaspatyam and Śabdakalpadruma: prose is run together, verses keep the
/// lines of the print (they end in a daṇḍa).
fn prepare_sanskrit(s: &str) -> String {
  let s = s.replace("{?", "(").replace("?}", "?)");
  let s = re!(r"<pic [^>]*>").replace_all(&s, "<br/>{%citram%}");
  let s = re!(r"(?m)^<H>(.*)$").replace_all(&s, "<br/>{@$1@}<br/>");
  let s = join_hyphens(&s, true);
  let s = re!(r"((?:\.|--)[”’)]*)[ \t]*\n").replace_all(&s, "$1<br/>");
  let s = re!(r"<br/>\s*(<(?:HI|P|C1|br/)>)").replace_all(&s, "$1");
  s.replace('\n', " ")
}

fn prepare_krdanta(s: &str) -> String {
  let s = s.replace("(<s>I-", "(I<s>-");
  // Words hyphenated over lines are split between two `<s>`.
  let s = re!(r"([A-Za-z])</s>-\n(?:(\[Page[^\]]*\])\n)?<s>([A-Za-z]+)")
    .replace_all(&s, "$1$3$2")
    .into_owned();
  let s = re!(r"<div [^>]*>").replace_all(&s, "<br/>");
  // One line per affix: `tfc … ;`.
  let s = re!(r";(</s>)?[ \t]*\n").replace_all(&s, ";$1<br/>");
  s.replace("<Poem>", "<br/>").replace('\n', " ")
}

// ---------------------------------------------------------------- rendering

/// SLP1 as Cologne writes it → Devanagari. `0` after a letter is the
/// abbreviation sign (`pu0`), `/` the udātta (MW), `—` a compound joint.
fn deva(slp1: &str) -> String {
  let s = slp1.replace('_', "").replace('—', "-");
  let s = re!(r"([A-Za-z])0").replace_all(&s, "$1॰");
  // `ni-˚darSana`: the ring marks where the print abbreviates a repeated
  // headword; at the start of a word it stands for the omitted part.
  let s = re!(r"([A-Za-z/^-])˚([A-Za-z])").replace_all(&s, "$1$2");
  let s = s.replace(['˚', '°'], "॰");
  // Accents are written after the vowel, before anusvāra / visarga.
  let s = re!(r"([aAiIuUfFxXeEoO~])([/^])([MH~])").replace_all(&s, "$1$3$2");
  let s = re!(r"([aAiIuUfFxXeEoOMH~])/").replace_all(&s, "$1᳓");
  if s
    .chars()
    .any(|c| matches!(c, '\u{00C0}'..='\u{024F}' | '\u{1E00}'..='\u{1EFF}'))
  {
    // Stray IAST words are left alone.
    return s
      .split(' ')
      .map(|w| match w.is_ascii() {
        true => slp1_to_deva(w),
        false => w.to_string(),
      })
      .collect::<Vec<_>>()
      .join(" ");
  }
  slp1_to_deva(&s)
}

#[derive(Clone, Copy, PartialEq)]
enum Mark {
  Bold,
  Italic,
  Small,
  Sup,
  Ref,
  /// Markup without an HTML counterpart (also a tag nested in itself).
  None,
}

impl Mark {
  fn open(self) -> &'static str {
    match self {
      Mark::Bold => "<b>",
      Mark::Italic => "<i>",
      Mark::Small => "<small>",
      Mark::Sup => "<sup>",
      Mark::Ref => r#"<span class="ref">"#,
      Mark::None => "",
    }
  }
  fn close(self) -> &'static str {
    match self {
      Mark::Bold => "</b>",
      Mark::Italic => "</i>",
      Mark::Small => "</small>",
      Mark::Sup => "</sup>",
      Mark::Ref => "</span>",
      Mark::None => "",
    }
  }
}

struct Render<'a> {
  w: &'a Work,
  /// `k1` of every record: the possible targets of cross references.
  words: &'a HashSet<&'a str>,
  html: String,
  /// Open marks with the source name that closes them.
  stack: Vec<(&'a str, Mark)>,
  sa: bool,
  /// Pending Sanskrit text: converted in one piece.
  buf: String,
  /// Plain text so far (`\u{1}` for a cross reference): decides whether the
  /// next Sanskrit word is one.
  ctx: String,
  body: bool,
}

impl<'a> Render<'a> {
  fn new(w: &'a Work, words: &'a HashSet<&'a str>, body: bool) -> Self {
    Render {
      w,
      words,
      html: String::new(),
      stack: Vec::new(),
      sa: w.sa_body,
      buf: String::new(),
      ctx: String::new(),
      body,
    }
  }

  fn run(mut self, src: &'a str) -> String {
    let token = re!(
      r#"\{[#@%]|[#@%]\}|\[Page(?P<page>[^\]]*)\]|<(?P<end>/?)(?P<tag>[A-Za-z][A-Za-z0-9]*)(?P<attr>(?:\s+[A-Za-z]+\s*=\s*(?:"[^"]*"|'[^']*'))*)\s*/?>|[ⒶⒷⒸⒹⒺⓃ〔〕¦]"#
    );
    let mut last = 0;
    for c in token.captures_iter(src) {
      let m = c.get(0).unwrap();
      if m.start() < last {
        continue; // inside a reference already written
      }
      self.text(&src[last..m.start()]);
      last = m.end();
      let rest = &src[last..];
      if let Some(p) = c.name("page") {
        self.flush(rest);
        self.page(p.as_str());
      } else if let Some(tag) = c.name("tag") {
        let attr = c.name("attr").map_or("", |a| a.as_str());
        last += self.tag(tag.as_str(), !c["end"].is_empty(), attr, rest);
      } else {
        match m.as_str() {
          "{#" => {
            self.flush(rest);
            self.sa = true;
          }
          "#}" => {
            self.flush(rest);
            self.sa = self.w.sa_body;
          }
          "{@" => {
            self.flush(rest);
            last += self.bold(rest);
          }
          "@}" => self.close("{@", rest),
          "{%" => self.open("{%", Mark::Italic, rest),
          "%}" => self.close("{%", rest),
          "〔" => self.open("〔", Mark::Ref, rest),
          "〕" => self.close("〔", rest),
          "Ⓐ" | "Ⓑ" | "Ⓔ" | "Ⓝ" => self.br(rest),
          "Ⓒ" | "Ⓓ" => self.text(" "),
          _ => {}
        }
      }
    }
    self.text(&src[last..]);
    self.flush("");
    while let Some((_, m)) = self.stack.pop() {
      self.html.push_str(m.close());
    }
    tidy(&self.html)
  }

  fn text(&mut self, t: &str) {
    if self.sa {
      self.buf.push_str(t);
    } else {
      self.html.push_str(&escape(t).replace("&#39;", "'"));
      self.ctx.push_str(t);
    }
  }

  fn br(&mut self, rest: &str) {
    self.flush(rest);
    self.html.push_str("<br>");
    self.ctx.push('\n');
  }

  /// `[Page0035-b+ 30]` → `[p. 0035-b]` (the count of lines is dropped).
  fn page(&mut self, p: &str) {
    let p = p.split('+').next().unwrap_or("").trim();
    if !p.is_empty() {
      self.html.push_str(&format!(
        r#" <span class="page">[p. {}]</span> "#,
        escape(p)
      ));
    }
  }

  fn open(&mut self, name: &'a str, mark: Mark, rest: &str) {
    self.flush(rest);
    let mark = match self.stack.iter().any(|(_, m)| *m == mark) {
      true => Mark::None,
      false => mark,
    };
    self.html.push_str(mark.open());
    self.stack.push((name, mark));
  }

  /// Close the innermost mark called `name`; marks opened inside it are closed
  /// first and reopened, so overlapping markup stays well-formed.
  fn close(&mut self, name: &str, rest: &str) {
    self.flush(rest);
    let Some(i) = self.stack.iter().rposition(|(n, _)| *n == name) else {
      return;
    };
    for (_, m) in self.stack[i..].iter().rev() {
      self.html.push_str(m.close());
    }
    self.stack.remove(i);
    for (_, m) in &self.stack[i..] {
      self.html.push_str(m.open());
    }
  }

  /// `{@…`: bold; in Edgerton a word he has an article on. Returns how much of
  /// `rest` was used.
  fn bold(&mut self, rest: &'a str) -> usize {
    if self.w.bold_refs
      && self.body
      && let Some((word, _)) = rest.split_once("@}")
      && !word.contains(['<', '{', ' '])
      && word.chars().any(char::is_alphabetic)
    {
      let key = iast_key(word);
      if self.words.contains(key.as_str()) {
        self.html.push_str("<b>");
        self.link(&slp1_to_deva(&key), word);
        self.html.push_str("</b>");
        return word.len() + 2;
      }
    }
    self.open("{@", Mark::Bold, rest);
    0
  }

  /// Returns how much of `rest` was used.
  fn tag(&mut self, tag: &'a str, end: bool, attr: &str, rest: &'a str) -> usize {
    match tag {
      "s" => {
        self.flush(if end { rest } else { "" });
        self.sa = !end || self.w.sa_body;
      }
      "br" | "P" | "HI" | "Poem" if !end => self.br(rest),
      // English → Sanskrit (Borooah): `xe` / `xs` pairs run on, others break.
      "div" if !end => match attr.contains("\"x") {
        true => self.text(" "),
        false => self.br(rest),
      },
      // Table cells: a row starts at the first.
      _ if re!(r"^C\d+$").is_match(tag) => match tag {
        "C1" => self.br(rest),
        _ => {
          self.flush(rest);
          self.html.push_str(" · ");
        }
      },
      "pb" => {
        self.flush(rest);
        self.page(attr.split('"').nth(1).unwrap_or(""));
      }
      "F" if !end => {
        self.br(rest);
        self.open("F", Mark::Small, rest);
      }
      // Abbreviated for want of space: `<ab n="house">h˚</ab>`.
      "ab" | "lang" | "is" if !end && !attr.is_empty() => {
        self.flush(rest);
        let close = format!("</{tag}>");
        if let (Some(full), Some((short, _))) = (attr.split('"').nth(1), rest.split_once(&close))
          && (short.contains('˚') || tag == "is")
          && !short.contains('<')
        {
          self.text(full);
          return short.len() + close.len();
        }
      }
      "lex" | "i" | "bot" | "bio" | "zoo" | "etym" | "tib" | "toch" | "fr" | "ger" | "lat" => {
        self.toggle(tag, Mark::Italic, end, rest)
      }
      "ls" => self.toggle(tag, Mark::Ref, end, rest),
      "sup" => self.toggle(tag, Mark::Sup, end, rest),
      "F" => self.toggle(tag, Mark::Small, end, rest),
      // A homonym number is bold only before its own headword.
      "hom" if !self.body => self.toggle(tag, Mark::Bold, end, rest),
      // Proper names in IAST: `See <s1>Agastya</s1>`.
      "s1" if !end => {
        self.flush(rest);
        if let Some((name, _)) = rest.split_once("</s1>")
          && !name.contains(['<', ' '])
          && self.is_ref("")
        {
          let key = iast_key(name);
          if self.words.contains(key.as_str()) {
            self.link(&slp1_to_deva(&key), name);
            return name.len() + 5;
          }
        }
      }
      // Everything else has no counterpart: its text stays, the tag goes.
      _ => self.flush(rest),
    }
    0
  }

  fn toggle(&mut self, tag: &'a str, mark: Mark, end: bool, rest: &str) {
    match end {
      true => self.close(tag, rest),
      false => self.open(tag, mark, rest),
    }
  }

  fn link(&mut self, query: &str, label: &str) {
    self.html.push_str(&markup::link(label, query));
    self.ctx.push('\u{1}');
  }

  /// Is the next word a cross reference (`See x`, `cf. x`, `= x`, `√ x`,
  /// `Comp.: x`, `x, q.v.`, or the next of a list of them)?
  fn is_ref(&self, rest: &str) -> bool {
    let tail = self.ctx.char_indices().rev().nth(40).map_or(0, |(i, _)| i);
    re!(
      r"(?:\b(?i:see|cf\.?|compare|s\. ?v\.|comp\.:)|=|√|\x01\s*(?:[,;&]|,?\s*and|,?\s*or))(?:\s|also|under|√|\d\.)*$"
    )
    .is_match(&self.ctx[tail..])
      || re!(r"^[ ,(]*<ab>q\. ?v\.").is_match(rest)
  }

  /// Write the pending Sanskrit. `rest` is the source after it.
  fn flush(&mut self, rest: &str) {
    if self.buf.is_empty() {
      return;
    }
    let buf = std::mem::take(&mut self.buf);
    if buf.trim().is_empty() {
      self.html.push(' ');
      return;
    }
    if !self.w.sa_span {
      self
        .html
        .push_str(&escape(&deva(&buf)).replace("&#39;", "'"));
      return;
    }
    // One word, or a list of words, that has its own entry.
    let targets: Vec<Option<String>> = buf
      .split(',')
      .map(|w| {
        let key: String = w
          .trim()
          .chars()
          .filter(|c| !matches!(c, '/' | '^' | '\\' | '-' | '—'))
          .collect();
        let whole = !w.trim().starts_with('-') && !w.trim().ends_with('-');
        (whole && key.len() > 1 && self.words.contains(key.as_str())).then_some(key)
      })
      .collect();
    self.html.push_str(r#"<span class="sa">"#);
    if self.body && targets.iter().any(Option::is_some) && self.is_ref(rest) {
      for (i, (word, key)) in buf.split(',').zip(targets).enumerate() {
        if i > 0 {
          self.html.push_str(", ");
        }
        match key {
          Some(k) => self.link(&slp1_to_deva(&k), &deva(word.trim())),
          None => self.html.push_str(&escape(&deva(word.trim()))),
        }
      }
    } else {
      self.html.push_str(&escape(&deva(&buf)));
      self.ctx.push('\u{2}');
    }
    self.html.push_str("</span>");
  }
}

/// Whitespace, spaces before commas, empty marks, breaks at the ends.
fn tidy(html: &str) -> String {
  let h = re!(r"\s+").replace_all(html, " ");
  let h =
    re!(r"<(?:b|i|small|sup)> ?</(?:b|i|small|sup)>|<span[^>]*> ?</span>").replace_all(&h, "");
  let h = re!(r" +([,;])").replace_all(&h, "$1");
  let h = re!(r" ?<br> ?").replace_all(&h, "<br>");
  let mut h = h.trim();
  while let Some(t) = h.strip_prefix("<br>") {
    h = t.trim_start();
  }
  while let Some(t) = h.strip_suffix("<br>") {
    h = t.trim_end();
  }
  collapse_breaks(h)
}

// ---------------------------------------------------------------- English → Sanskrit

/// English→Sanskrit works (`ae`, `mwe`, `bor`): one entry per record, English
/// headword (`k2`), found through `gloss_en`.
pub fn parse_english(dir: &Path, rel: &str) -> Result<Vec<Rec>> {
  Ok(english_recs(&read(dir, rel)?))
}

fn english_recs(text: &str) -> Vec<Rec> {
  let words = HashSet::new();
  records(text)
    .iter()
    .filter_map(|r| {
      let body = prepare_plain(&corrected(r.body));
      let html = Render::new(&ENGLISH, &words, true).run(&body);
      if r.k2.is_empty() || html.is_empty() {
        return None;
      }
      let senses = vec![html];
      Some(Rec {
        headword: r.k2.to_string(),
        gloss_en: Some(format!("{}\n{}", r.k2, markup::english_gloss(&senses))),
        senses,
        no_headword_key: true,
        ..Default::default()
      })
    })
    .collect()
}

// ---------------------------------------------------------------- kośas

/// Verse lines (SLP1) → Devanagari lines.
fn verse<'a>(lines: impl Iterator<Item = &'a str>) -> String {
  lines
    .map(|l| escape(&deva(l.trim())).replace("&#39;", "'"))
    .collect::<Vec<_>>()
    .join("<br>")
}

/// `puM`, `strIklI`, `puMdvi` → पुं॰, स्त्री॰ क्ली॰, पुं॰ द्वि॰.
fn gender(code: &str) -> Option<String> {
  let mut rest = code;
  let mut out = Vec::new();
  while !rest.is_empty() {
    let (len, label) = [
      ("puM", "पुं॰"),
      ("strI", "स्त्री॰"),
      ("klI", "क्ली॰"),
      ("tri", "त्रि॰"),
      ("dvi", "द्वि॰"),
      ("ba", "बहु॰"),
      ("vA", "वाच्य॰"),
      ("sa", "सर्व॰"),
      ("a", "अव्य॰"),
    ]
    .iter()
    .find(|(c, _)| rest.starts_with(c))
    .map(|(c, l)| (c.len(), *l))?;
    out.push(label);
    rest = &rest[len..];
  }
  (!out.is_empty()).then(|| out.join(" "))
}

/// Hemacandra's Abhidhānacintāmaṇi: a record is a verse passage with the
/// synonym sets (`<eid>n<syns><s>word-gender,…`) it lists → one entry per set.
pub fn parse_abhidhanachintamani(dir: &Path) -> Result<Vec<Rec>> {
  Ok(abch_recs(&read(dir, "v2/cologne/abch.txt")?))
}

fn abch_recs(text: &str) -> Vec<Rec> {
  let sanskrit = |s: &str| -> Vec<String> {
    re!(r"<s>(.*?)</s>")
      .captures_iter(s)
      .map(|c| c[1].to_string())
      .collect()
  };
  let mut out = Vec::new();
  for r in records(text) {
    let section = r
      .body
      .lines()
      .find(|l| l.starts_with("<info"))
      .map(|l| sanskrit(l).iter().map(|s| deva(s)).collect::<Vec<_>>())
      .unwrap_or_default();
    let lines: Vec<String> = r
      .body
      .lines()
      .filter(|l| l.trim_start().starts_with("<s>"))
      .flat_map(sanskrit)
      .collect();
    let verse = verse(lines.iter().map(String::as_str));
    for line in r.body.lines().filter(|l| l.starts_with("<eid>")) {
      let Some(list) = sanskrit(line).into_iter().next() else {
        continue;
      };
      let words: Vec<(String, Option<String>)> = list
        .split(',')
        .filter_map(|w| {
          let w = w.trim();
          let (word, g) = match w.rsplit_once('-') {
            Some((word, code)) => (word, gender(code)),
            None => (w, None),
          };
          let word = deva(word);
          (!word.is_empty()).then_some((word, g))
        })
        .collect();
      let Some((first, _)) = words.first() else {
        continue;
      };
      let list = words
        .iter()
        .map(|(w, g)| {
          let g = g.as_ref().map(|g| format!(" <i>{g}</i>"));
          format!("{}{}", markup::xref(w, ""), g.unwrap_or_default())
        })
        .collect::<Vec<_>>()
        .join(", ");
      let label = match words.len() {
        1 => "",
        _ => "<b>समानार्थकाः</b> ",
      };
      out.push(Rec {
        headword: first.clone(),
        senses: vec![format!(
          r#"{label}{list}<br>{verse}<br><span class="ref">{}</span>"#,
          escape(&section.join(" · "))
        )],
        data: Some(json!({
          "synonyms": [words.iter().map(|(w, _)| w).collect::<Vec<_>>()],
          "section": section,
          "page": r.page,
        })),
        keys: words
          .iter()
          .skip(1)
          .map(|(w, _)| (crate::translit::deva_key(w), KeyKind::Syn))
          .collect(),
        ..Default::default()
      });
    }
  }
  out
}

/// Halāyudha's Abhidhānaratnamālā: `word;` + the verse lines that list it +
/// verse number. The other words of the same lines are linked.
pub fn parse_abhidhanaratnamala(dir: &Path) -> Result<Vec<Rec>> {
  Ok(armh_recs(&read(dir, "v2/cologne/armh.txt")?))
}

fn armh_recs(text: &str) -> Vec<Rec> {
  let recs = records(text);
  let passage = |r: &Raw| -> String {
    let body = r.body.split_once(";\n").map_or(r.body, |(_, b)| b);
    body.trim().trim_end_matches(r.vn).trim().to_string()
  };
  let passages: Vec<(String, String)> = recs
    .iter()
    .map(|r| (r.vn.to_string(), passage(r)))
    .collect();
  let mut words: HashMap<&(String, String), Vec<&str>> = HashMap::new();
  for (r, p) in recs.iter().zip(&passages) {
    let v = words.entry(p).or_default();
    if !v.contains(&r.k1) {
      v.push(r.k1);
    }
  }
  let mut out: Vec<Rec> = Vec::new();
  let mut last_key = "";
  for (r, p) in recs.iter().zip(&passages) {
    let mut sense = verse(p.1.lines());
    let others: Vec<String> = words[p]
      .iter()
      .filter(|w| **w != r.k1)
      .map(|w| markup::xref(&deva(w), ""))
      .collect();
    // The meanings of a homonym (`५.` anekārtha) are listed the same way.
    if !others.is_empty() {
      sense.push_str(&format!("<br><b>सहपठिताः</b> {}", others.join(", ")));
    }
    // `2.1.1.303`: kāṇḍa, two constant levels, running verse number.
    let (kanda, shloka) = match (r.vn.split_once('.'), r.vn.rsplit_once('.')) {
      (Some((k, _)), Some((_, s))) => (k, s),
      _ => ("", r.vn),
    };
    sense.push_str(&format!(
      r#"<br><span class="ref">काण्डम् {kanda} · श्लोकः {shloka}</span>"#
    ));
    if r.k1 != last_key || out.is_empty() {
      out.push(Rec {
        headword: deva(r.k1),
        data: Some(json!({ "verses": [] })),
        ..Default::default()
      });
      last_key = r.k1;
    }
    let rec = out.last_mut().unwrap();
    if !rec.senses.contains(&sense) {
      rec.senses.push(sense);
      if let Some(v) = rec.data.as_mut().and_then(|d| d["verses"].as_array_mut()) {
        v.push(json!(format!("{kanda}.{shloka}")));
      }
    }
  }
  out
}

#[cfg(test)]
mod tests {
  use super::*;

  fn parse(w: &Work, text: &str) -> Vec<Rec> {
    parse_text(text, w)
  }

  #[test]
  fn monier_williams() {
    let r = parse(
      &MW,
      "[Page5,1]\n\
       <L>54<pc>5,1<k1>ag<k2>ag<e>1\n<s>ag</s> ¦ to move\n<LEND>\n\
       <L>890<pc>5,1<k1>agni<k2>agni/<h>1<e>1\n\
       <hom>1.</hom> <s>agni/</s> ¦ <lex>m.</lex> (√ <s>ag</s>, <ls>Uṇ.</ls>) fire, <s1>Gārhapatya</s1><info lex=\"m\"/>\n<LEND>\n\
       <L>891<pc>5,1<k1>agni<k2>agni/<e>1A\n¦ the number three, <ls n=\"RV.\">3</ls> &c. a <ab n=\"house\">h˚</ab><pb n=\"6,1\"/><info lex=\"inh\"/>\n<LEND>\n\
       <L>27.1<pc>1308,1<k1>aMSarUpiRI<k2>aMSa-rUpiRI<e>3\n\
       <s>aMSa-rUpi<srs/>RI</s> ¦ <lex>f.</lex> (with <s>Sakti</s>) <chg type=\"chg\" n=\"1\" src=\"mw\"><old>a male</old><new>a female</new></chg> {{divin->divine||2026|X|https://x|note}} energy, <ls>RTL. 187</ls>.<info n=\"sup\"/>\n<LEND>\n\
       <L>28<pc>1,1<k1>anala<k2>a—nala<e>3\n{{Lbody=27.1}}\n<LEND>\n",
    );
    assert_eq!(r.len(), 4);
    assert_eq!(r[1].headword, "अग्नि");
    assert_eq!(
      r[1].senses,
      [
        r#"<b>1.</b> <span class="sa">अग्नि᳓</span> <i>m.</i> (√ <span class="sa"><a data-q="अग्">अग्</a></span>, <span class="ref">Uṇ.</span>) fire, Gārhapatya"#,
        r#"the number three, <span class="ref">3</span> &amp;c. a house <span class="page">[p. 6,1]</span>"#,
      ]
    );
    let supplement = r#"<span class="sa">अंश-रूपिणी</span> <i>f.</i> (with <span class="sa">शक्ति</span>) a female divine energy, <span class="ref">RTL. 187</span>."#;
    assert_eq!(r[2].headword, "अंशरूपिणी");
    assert_eq!(r[2].senses, [supplement]);
    assert_eq!(
      r[2].gloss_en.as_deref(),
      Some("f. (with) a female divine energy, RTL. 187.")
    );
    // An alternate headword has the body of the record it points to.
    assert_eq!(r[3].headword, "अनल");
    assert_eq!(r[3].senses, [supplement]);
  }

  #[test]
  fn accents() {
    assert_eq!(deva("a/MSa"), "अं᳓श");
    assert_eq!(deva("prozya^"), "प्रोष्य॑");
    assert_eq!(deva("vi-˚va/rtana ˚reRa"), "वि-व᳓र्तन ॰रेण");
    assert_eq!(deva("ada0 cu0 .. 10 ."), "अद॰ चु॰ ॥ १० ।");
    assert_eq!(deva("iti saṃntuH"), "इति saṃntuH");
  }

  #[test]
  fn apte() {
    let r = parse(
      &APTE,
      "<L>1<pc>0744-1<k1>jYAnam<k2>jYAnam<e>1\n\
       {#jYAnam#}¦ [{#jYA-BAve lyuw#}]\n∙²1 Knowing; {#sAMKyasya#}\n {#yogasya#} <ls>Māl. 1. 7</ls>.\n\
       ∙²2 €10 <ab>U.</ab>\n∙³({%a%}) hand-\n[Page0745-1]\n some; <ab>cf.</ab> {#jYAnAgniH, x#}.\n\
       .━{@<ab>Comp.</ab>@}: {#jYAnAgniH#}\n<LEND>\n\
       <L>2<pc>0744-1<k1>jYAnAgniH<k2>jYAnA(nA)gniH<e>2\n{#jYAnam#} + {#-agni#} + .({@{#-gniH#}@})¦ fire\n<LEND>\n\
       <L>3<pc>0744-1<k1>ajasram<k2>ajasram<e>1\n{#ajasra#} + .{@{#-sram#}@}¦ {%<lex>ind.</lex>%} Ever.\n<LEND>\n\
       <L>4<pc>0744-1<k1>alam<k2>alam, alaM<e>1\n{#alam#}¦ {%<lex>ind.</lex>%} Enough.\n<LEND>\n",
    );
    assert_eq!(r[0].headword, "ज्ञानम्");
    assert_eq!(r[0].keys, [("jYAna".into(), KeyKind::Pratipadika)]);
    assert_eq!(
      r[0].senses,
      [
        r#"[<span class="sa">ज्ञा-भावे ल्युट्</span>]<br><b>1</b> Knowing; <span class="sa">सांख्यस्य योगस्य</span> <span class="ref">Māl. 1. 7</span>.<br><b>2</b> 10 U.<br>(<i>a</i>) handsome; <span class="page">[p. 0745-1]</span> cf. <span class="sa"><a data-q="ज्ञानाग्निः">ज्ञानाग्निः</a>, ऌ</span>.<br><b>Comp.</b>: <span class="sa"><a data-q="ज्ञानाग्निः">ज्ञानाग्निः</a></span>"#
      ]
    );
    assert_eq!(
      r[1].senses,
      [
        r#"<span class="sa">ज्ञानम्</span> + <span class="sa">-अग्नि</span> (<span class="sa">-ग्निः</span>) fire"#
      ]
    );
    assert_eq!(r[1].keys[0], ("jYAnAgni".into(), KeyKind::Pratipadika));
    // An adverb has a stem only when it is printed as derived from one.
    assert_eq!(r[2].keys, [("ajasra".into(), KeyKind::Pratipadika)]);
    assert!(!r[3].keys.iter().any(|k| k.0 == "ala"));
  }

  #[test]
  fn variant_readings() {
    assert_eq!(variants("kuvera", "kuve(be)ra"), ["kubera"]);
    assert_eq!(variants("gaqqukaH", "gaqqu(qU)kaH"), ["gaqqUkaH"]);
    assert_eq!(variants("AsaH", "AsaH(SaH)"), ["ASaH"]);
    assert_eq!(variants("tAtaka", "tAtaka, tAtuka, -ka"), ["tAtuka"]);
    assert!(variants("traKa", "traKa (i) traKi").is_empty());
    assert!(variants("akava", "akava, -vA").is_empty());
  }

  #[test]
  fn overlapping_and_unknown_markup() {
    let words = HashSet::new();
    let f = |s: &str| Render::new(&ENGLISH, &words, true).run(s);
    assert_eq!(
      f("{%a {@b%} c@} <x>d</y> 2 < 3"),
      "<i>a <b>b</b></i><b> c</b> d 2 &lt; 3"
    );
    assert_eq!(f("{%<lex>m.</lex>%} {@open"), "<i>m.</i> <b>open</b>");
    assert_eq!(
      f(r#"<ls n=">Dhātup. iii,">4</ls>"#),
      r#"<span class="ref">4</span>"#
    );
  }

  #[test]
  fn macdonell() {
    let r = parse(
      &MACDONELL,
      "Arthur Anthony\n[Page1-1]\n<L>1<pc>001-1<k1>a<k2>a˚<h>2\n\
       {#a˚#}¦ <hom>2.</hom> a-, {#an˚#} an- {%before 🞄vowels%}, <cl>Ⅰ.</cl> 🞄[Page2-2] 🞄un-.\n<LEND>\n",
    );
    assert_eq!(r[0].headword, "अ");
    assert_eq!(
      r[0].senses,
      [
        r#"<span class="sa">अ॰</span> 2. a-, <span class="sa">अन्॰</span> an- <i>before vowels</i>, Ⅰ. <span class="page">[p. 2-2]</span> un-."#
      ]
    );
  }

  #[test]
  fn shabda_sagara() {
    let r = parse(
      &SHABDA_SAGARA,
      "<L>5<pc>001-a<k1>aMSa<k2>aMSa\n{#aMSa#}¦ m. ({#-SaH#}) 1. A share. 2. The nume-\nrator, &c. E. {#aMSa#} to divide.\n<LEND>\n",
    );
    assert_eq!(
      r[0].senses,
      [
        r#"m. (<span class="sa">-शः</span>)<br>1. A share.<br>2. The numerator, &amp;c.<br>E. <span class="sa">अंश</span> to divide."#
      ]
    );
  }

  #[test]
  fn edgerton() {
    let r = parse(
      &BHSD,
      "<L>1<pc>001,1<k1>aMSa<k2>aMSa<h>1\n<hom>1</hom> {@aṃśa@}¦, <lex>m.</lex>, ({@1@}) <ls>Mv</ls> 〔i.160.8〕; see {@āveṇika@}, {@x-y@}\n<LEND>\n\
       <L>2<pc>001,1<k1>AveRika<k2>-AveRika\n{@-āveṇika@}¦ {%special%}\n<LEND>\n",
    );
    assert_eq!(r[0].headword, "अंश");
    assert_eq!(
      r[0].senses,
      [
        r#"<b>1</b> <b>aṃśa</b>, <i>m.</i>, (<b>1</b>) <span class="ref">Mv</span> <span class="ref">i.160.8</span>; see <b><a data-q="आवेणिक">āveṇika</a></b>, <b>x-y</b>"#
      ]
    );
    assert_eq!(r[1].headword, "आवेणिक");
    assert_eq!(r[1].gloss_en.as_deref(), Some("-āveṇika special"));
  }

  #[test]
  fn purana_index() {
    let r = parse(
      &PURANA_INDEX,
      "<L>5<pc>1-001<k1>akapi<k2>akapi<h>I\n{%Akapi%} (I)¦ — a sage;<sup>1</sup> per-\n[Page1-002+ 31]\nformed.\n<div n=\"P\"/>M. 9.\n<F>1) Br. III.</F>\n<LEND>\n",
    );
    assert_eq!(
      r[0].senses,
      [
        r#"<i>Akapi</i> (I) — a sage;<sup>1</sup> performed. <span class="page">[p. 1-002]</span><br>M. 9.<br><small>1) Br. III.</small>"#
      ]
    );
  }

  #[test]
  fn sanskrit_works() {
    let r = parse(
      &VACASPATYAM,
      "<L>4<pc>0035,b<k1>aMSa<k2>aMSa\naMSa¦ pu0 vAyurvAyo-\n[Page0035-b+ 30]\nragniH “iti” ta .\n<HI>aNka <C1>a <C2>i\n<LEND>\n",
    );
    assert_eq!(
      r[0].senses,
      [r#"पु॰ वायुर्वायोरग्निः <span class="page">[p. 0035-b]</span> “इति” त ।<br>अङ्क<br>अ · इ"#]
    );
    let r = parse(
      &KALPADRUMA,
      "<L>6<pc>1<k1>aMSaBAk<k2>aMSaBAk\naMSaBAk¦, [j], tri, yaTA, --\n“a ka .\nga ..”\n<LEND>\n\
       <L>7<pc>1<k1>akarttA<k2>akarttA\nakarttA¦, [f] tri, na karttA .\n<LEND>\n\
       <L>8<pc>1<k1>aMSaH<k2>aMSaH\naMSaH¦, puM, BAgaH .\n<LEND>\n",
    );
    assert_eq!(r[0].senses, ["[ज्], त्रि, यथा, --<br>“अ क ।<br>ग ॥”"]);
    let stems: Vec<&str> = r.iter().map(|r| r.keys[0].0.as_str()).collect();
    assert_eq!(stems, ["aMSaBAj", "akarttf", "aMSa"]);
  }

  #[test]
  fn krdanta() {
    let r = parse(
      &KRDANTA,
      "<s>madrapurI</s>\n<L>1<pc>0003<k1>aka<k2>aka\n(1) {@<s>“aka gatO”</s>@}¦ (<s>I-BvAdiH</s>-792 <s>sew .</s>)\n\
       <div n=\"NI\"><s>Rvul AkakaH—kikA</s>,<sup>1</sup> <s>nADita</s>-\n<s>krOrya</s>;\n<s>SatA</s>\n<F>1. <s>‘mitAM\nhrasvaH’</s> (6-4-92)</F>\n<LEND>\n",
    );
    assert_eq!(r[0].dhatu_root_key.as_deref(), Some("aka"));
    assert_eq!(
      r[0].senses,
      [
        "(1) <b>“अक गतौ”</b> (I-भ्वादिः-792 सेट् ।)<br>ण्वुल् आककः-किका,<sup>1</sup> नाधितक्रौर्य;<br>शता<br><small>1. ‘मितां ह्रस्वः’ (6-4-92)</small>"
      ]
    );
  }

  #[test]
  fn abhidhanachintamani() {
    // The licence header names its contributors: nothing of it may get in.
    let r = abch_recs(
      ";contributor{X, x@example.com}\n<s>prastAvanA .</s>\n<L>1<pc>5\n<info kvvv=\"<s>tiryakkARqaH</s>, <s>vAyukAyaH</s>\"/>\n\
       <eid>1<syns><s>arhan-puM,jina-puMklI,savitf_pArSva-vA</s>\n<eid>2<syns><s>vIra-puM</s>\n;p{0006}\n\
       <s>arhaYjinaH .</s>\n<s>vIraH .. 24 ..</s>\n<LEND>\n;c{<s>iti</s>}\n",
    );
    assert_eq!(r.len(), 2);
    assert_eq!(
      r[0].senses,
      [
        r#"<b>समानार्थकाः</b> <a data-q="अर्हन्">अर्हन्</a> <i>पुं॰</i>, <a data-q="जिन">जिन</a> <i>पुं॰ क्ली॰</i>, <a data-q="सवितृपार्श्व">सवितृपार्श्व</a> <i>वाच्य॰</i><br>अर्हञ्जिनः ।<br>वीरः ॥ २४ ॥<br><span class="ref">तिर्यक्काण्डः · वायुकायः</span>"#
      ]
    );
    assert_eq!(
      r[0].keys,
      [
        ("jina".into(), KeyKind::Syn),
        ("savitfpArSva".into(), KeyKind::Syn)
      ]
    );
    assert_eq!(r[1].headword, "वीर");
    assert!(!r.iter().any(|r| r.senses[0].contains('@')));
  }

  #[test]
  fn abhidhanaratnamala() {
    let rec = |n: u8, w: &str| {
      format!(
        "<L>{n}<pc>0001<k1>{w}<k2>{w}<vn>2.1.1.303\n{w};\nsvaH svargaH .\nnAkaH .. 303 ..\n2.1.1.303\n<LEND>\n"
      )
    };
    let r = armh_recs(&(rec(1, "svar") + &rec(2, "nAka")));
    assert_eq!(
      r[0].senses,
      [
        r#"स्वः स्वर्गः ।<br>नाकः ॥ ३०३ ॥<br><b>सहपठिताः</b> <a data-q="नाक">नाक</a><br><span class="ref">काण्डम् 2 · श्लोकः 303</span>"#
      ]
    );
    assert_eq!(r[1].headword, "नाक");
    assert_eq!(r[1].data.as_ref().unwrap()["verses"][0], "2.303");
  }

  #[test]
  fn english_sanskrit() {
    let r = english_recs(
      "<L>1<pc>001<k1>abandon<k2>Abandon\n{@Abandon@}¦,Ⓒ<lex>v. t.</lex>Ⓓ<s>tyaj</s> 1 <ab>P</ab>.Ⓝ{@[Abandon]ed@}\n<LEND>\n\
       <L>2<pc>001<k1>dim<k2>dimness\nDIM-\n-NESS¦, {%s.%} {#yuktatA, OcityaM#} <div n=\"xe\">x</div><div n=\"1\">(1) y</div>\n<LEND>\n",
    );
    assert_eq!(
      r[0].senses,
      [r#"<b>Abandon</b>, <i>v. t.</i> <span class="sa">त्यज्</span> 1 P.<br><b>[Abandon]ed</b>"#]
    );
    assert_eq!(
      r[0].gloss_en.as_deref(),
      Some("Abandon\nAbandon, v. t. 1 P. [Abandon]ed")
    );
    assert_eq!(
      r[1].senses,
      [r#"DIMNESS, <i>s.</i> <span class="sa">युक्तता, औचित्यं</span> x<br>(1) y"#]
    );
    assert!(r[0].no_headword_key);
  }

  /// Entries of the real files the site is asked for most.
  #[test]
  fn real_entries() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("dict_data");
    if !dir.join(MW.file).exists() {
      return;
    }
    let get = |w: &Work, h: &str| -> Rec {
      super::parse(&dir, w)
        .unwrap()
        .into_iter()
        .find(|r| r.headword == h)
        .unwrap_or_else(|| panic!("{h} not in {}", w.file))
    };
    let agni = get(&MW, "अग्नि");
    assert!(agni.senses[0].contains("sacrificial fire") && agni.senses.len() >= 5);
    assert!(get(&MW, "अंशरूपिणी").senses[0].contains("divine energy"));
    let jnana = get(&APTE, "ज्ञानम्");
    assert!(jnana.keys.contains(&("jYAna".into(), KeyKind::Pratipadika)));
    let anugam = get(&APTE, "अनुगम्");
    assert!(!anugam.keys.iter().any(|(k, _)| k == "anuga"));
    let bhram = get(&APTE, "भ्रम्");
    assert!(!bhram.keys.iter().any(|(k, _)| k == "Bra"));
  }

  #[test]
  fn apte_verbs_and_variants() {
    let r = parse(
      &APTE,
      "<L>1<pc>1<k1>anugam<k2>anugam\n{#anugam#}¦ €1 <ab>P.</ab> To follow.\n<LEND>\n\
       <L>2<pc>1<k1>Bram<k2>Bram\n{#Bram#}¦ €1. 4 <ab>P.</ab> To roam.\n<LEND>\n\
       <L>3<pc>1<k1>kuravam<k2>kuravam(bam), kurava(ba)kam\n{#kuravam#}¦ <lex>n.</lex> A flower.\n<LEND>\n",
    );
    assert!(r[0].keys.is_empty());
    assert!(r[1].keys.is_empty());
    assert!(r[2].keys.contains(&("kurabam".into(), KeyKind::Variant)));
    assert!(r[2].keys.contains(&("kurabakam".into(), KeyKind::Variant)));
    assert!(!r[2].keys.iter().any(|(k, _)| k == "bam"));
    assert!(variants("klama", "klama (u, Ba, Ya, ira) klamu").is_empty());
    assert!(variants("kzama", "kzama (u, za, Yi) Yikzamuza").is_empty());
    assert!(variants("DarmA", "DarmA-(kaTA)").is_empty());
    assert_eq!(variants("kurparaH", "ku(kU)rparaH"), ["kUrparaH"]);
  }
}
