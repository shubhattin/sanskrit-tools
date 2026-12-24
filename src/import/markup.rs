//! Source text → sanitized HTML fragments (the `senses[]` stored in the DB).
//!
//! Plain-text sources are HTML-escaped first and only then decorated with the
//! small tag set documented in `docs/api.md`, so the output is safe by
//! construction. HTML sources go through `ammonia` with an allowlist.

use regex::Regex;
use std::sync::LazyLock;

pub fn escape(s: &str) -> String {
  let mut out = String::with_capacity(s.len() + 8);
  for c in s.chars() {
    match c {
      '&' => out.push_str("&amp;"),
      '<' => out.push_str("&lt;"),
      '>' => out.push_str("&gt;"),
      '"' => out.push_str("&quot;"),
      '\'' => out.push_str("&#39;"),
      c => out.push(c),
    }
  }
  out
}

/// TSV bodies encode newlines as a literal backslash-n.
pub fn unescape_tsv(s: &str) -> String {
  s.replace("\\n", "\n").replace('\t', " ")
}

static PAGE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[Page\s*([^\]]{1,24})\]").unwrap());
static BOLD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\{@(.*?)@\}").unwrap());
static ITAL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\{%(.*?)%\}").unwrap());
static HASH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\{#(.*?)#\}").unwrap());
static MDBOLD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\*\*(.+?)\*\*").unwrap());
/// Commentaries misuse the Vedic accent signs ॒ … ॑ (U+0952 / U+0951) as quotes.
static ACCENT_QUOTE: LazyLock<Regex> =
  LazyLock::new(|| Regex::new("\u{0952}([^\u{0951}\u{0952}\n]{0,400}?)\u{0951}").unwrap());

#[derive(Clone, Copy, Default)]
pub struct Opts {
  /// Cologne markup: `{@b@}`, `{%i%}`, `{#..#}`, `[Page…]`
  pub cologne: bool,
  /// MW "Anglicized Sanskrit" digit encoding in Latin tokens (Sus3r. → Suśr.)
  pub mw_as: bool,
  /// ॒…॑ used as quotation marks
  pub accent_quotes: bool,
  /// `**bold**`
  pub md_bold: bool,
}

/// Escaped plain text → HTML fragment.
pub fn text_to_html(raw: &str, o: Opts) -> String {
  let mut s = raw.trim().to_string();
  if o.accent_quotes {
    s = ACCENT_QUOTE.replace_all(&s, "‘$1’").into_owned();
    // Unpaired leftovers are quotes too, never accents, in these works.
    s = s.replace('\u{0952}', "‘").replace('\u{0951}', "’");
  }
  if o.mw_as {
    s = mw_as_to_iast(&s);
  }
  let mut h = escape(&s);
  if o.cologne {
    h = BOLD.replace_all(&h, "<b>$1</b>").into_owned();
    h = ITAL.replace_all(&h, "<i>$1</i>").into_owned();
    h = HASH.replace_all(&h, "$1").into_owned();
    h = PAGE
      .replace_all(&h, r#"<span class="page">[p. $1]</span>"#)
      .into_owned();
  }
  if o.md_bold {
    h = MDBOLD.replace_all(&h, "<b>$1</b>").into_owned();
  }
  h = h.replace(
    '\u{FFFD}',
    r#"<span class="lost" title="glyph lost in source">◌</span>"#,
  );
  let h = h.trim_matches('\n');
  collapse_breaks(&h.replace('\n', "<br>"))
}

fn collapse_breaks(h: &str) -> String {
  static MANY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:\s*<br>\s*){3,}").unwrap());
  MANY.replace_all(h, "<br><br>").into_owned()
}

static AS_TOKEN: LazyLock<Regex> =
  LazyLock::new(|| Regex::new(r"[A-Za-z]*[A-Za-z][1-9][A-Za-z1-9]*").unwrap());

/// Cologne MW "AS" encoding, verified against the mw-sa data:
/// `a1`→ā, `s3`→ś, `r2`→ṛ, `n2`→ṇ, `n3`→ṅ, `n5`→ñ, `n6`/`m2`→ṃ, `t2`→ṭ,
/// `d2`→ḍ, `h2`→ḥ; `4`/`7` mark sandhi-lengthened vowels (Siddha7nta).
/// Tokens like `Page123` and unknown pairs are left untouched.
pub fn mw_as_to_iast(s: &str) -> String {
  AS_TOKEN
    .replace_all(s, |c: &regex::Captures| {
      let tok = &c[0];
      if tok.starts_with("Page") {
        return tok.to_string();
      }
      let mut out = String::with_capacity(tok.len());
      let chars: Vec<char> = tok.chars().collect();
      let mut i = 0;
      while i < chars.len() {
        if i + 1 < chars.len() && chars[i + 1].is_ascii_digit() {
          let rep = match (chars[i], chars[i + 1]) {
            ('a', '1' | '4' | '7') => Some("ā"),
            ('A', '1' | '4' | '7') => Some("Ā"),
            ('i', '1' | '4' | '7') => Some("ī"),
            ('I', '1' | '4' | '7') => Some("Ī"),
            ('u', '1' | '4' | '7') => Some("ū"),
            ('U', '1' | '4' | '7') => Some("Ū"),
            ('e', '7') => Some("e"),
            ('o', '7') => Some("o"),
            ('r', '2') => Some("ṛ"),
            ('R', '2') => Some("Ṛ"),
            ('s', '3') => Some("ś"),
            ('S', '3') => Some("Ś"),
            ('n', '2') => Some("ṇ"),
            ('n', '3') => Some("ṅ"),
            ('n', '5') => Some("ñ"),
            ('n', '6') | ('m', '2') => Some("ṃ"),
            ('t', '2') => Some("ṭ"),
            ('T', '2') => Some("Ṭ"),
            ('d', '2') => Some("ḍ"),
            ('h', '2') => Some("ḥ"),
            _ => None,
          };
          if let Some(r) = rep {
            out.push_str(r);
            i += 2;
            continue;
          }
        }
        out.push(chars[i]);
        i += 1;
      }
      out
    })
    .into_owned()
}

/// Sanitize source HTML (BHSD, rAnADe). `bword://x` links become `a[data-q]`
/// handled by the frontend; other links must be http(s).
pub fn sanitize_html(raw: &str) -> String {
  static STYLE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?is)<style.*?</style>").unwrap());
  static BWORD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"<a\s+href="bword://([^"]*)"\s*>"#).unwrap());
  let s = STYLE.replace_all(raw, "");
  let s = BWORD.replace_all(&s, r#"<a data-q="$1">"#);
  let mut b = ammonia::Builder::default();
  b.tags(
    [
      "b", "i", "br", "small", "sup", "sub", "a", "span", "em", "strong", "p",
    ]
    .into(),
  )
  .tag_attributes([("a", ["href", "data-q"].into()), ("span", ["class"].into())].into())
  .url_schemes(["http", "https"].into())
  .link_rel(Some("noopener noreferrer nofollow"));
  let out = b.clean(&s).to_string();
  collapse_breaks(out.trim())
}

static COLOGNE_TOKEN: LazyLock<Regex> = LazyLock::new(|| {
  Regex::new(
    r#"(?s)\{#(?P<sa1>.*?)#\}|<s>(?P<sa2>.*?)</s>|\{@(?P<b>.*?)@\}|\{%(?P<i>.*?)%\}|<(?P<tag>ab|lex|ls|i)>(?P<inner>.*?)</(?:ab|lex|ls|i)>|<div n="(?P<div>[^"]*)">|\[Page(?P<page>[^\]]*)\]|(?P<brk>[ⒶⒷⒺⓃ])|(?P<sp>[ⒸⒹ¦])|<[^>]*>"#,
  )
  .unwrap()
});

/// Cologne CDSL markup (English→Sanskrit dictionaries) → (HTML, English text).
/// Sanskrit (`{#..#}` / `<s>..</s>`, SLP1) becomes Devanagari `span.sa` and is
/// excluded from the English text used for full-text search.
pub fn cologne_to_html(raw: &str) -> (String, String) {
  // Editorial corrections `{{old->new||date|by|url|note}}`: keep the corrected text.
  static CORR: LazyLock<Regex> =
    // `old` / `new` may themselves contain braces (`{?}`, `{#..#}`): match lazily
    // up to the metadata separator `||` (or the closing `}}` when absent).
    LazyLock::new(|| Regex::new(r"\{\{.*?->(.*?)(?:\|\|.*?)?\}\}").unwrap());
  let raw = CORR.replace_all(raw, "$1");
  let raw = raw.as_ref();
  let mut html = String::new();
  let mut en = String::new();
  cologne_walk(raw, &mut html, &mut en);
  let html = collapse_breaks(html.trim().trim_start_matches("<br>").trim());
  static WS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").unwrap());
  (html, WS.replace_all(en.trim(), " ").into_owned())
}

fn cologne_walk(raw: &str, html: &mut String, en: &mut String) {
  let mut last = 0;
  for c in COLOGNE_TOKEN.captures_iter(raw) {
    let m = c.get(0).unwrap();
    let text = &raw[last..m.start()];
    html.push_str(&escape(text));
    en.push_str(text);
    last = m.end();
    if let Some(sa) = c.name("sa1").or(c.name("sa2")) {
      let deva = crate::translit::slp1_to_deva(sa.as_str());
      html.push_str(&format!(r#"<span class="sa">{}</span>"#, escape(&deva)));
      en.push(' ');
    } else if let Some(b) = c.name("b") {
      html.push_str("<b>");
      cologne_walk(b.as_str(), html, en);
      html.push_str("</b>");
    } else if let Some(i) = c.name("i") {
      html.push_str("<i>");
      cologne_walk(i.as_str(), html, en);
      html.push_str("</i>");
    } else if let Some(inner) = c.name("inner") {
      html.push_str("<i>");
      cologne_walk(inner.as_str(), html, en);
      html.push_str("</i>");
    } else if let Some(d) = c.name("div") {
      let d = d.as_str();
      if d
        .chars()
        .all(|ch| ch.is_ascii_uppercase() || ch.is_ascii_digit())
      {
        html.push_str("<br>");
      } else {
        html.push(' ');
      }
      en.push(' ');
    } else if let Some(p) = c.name("page") {
      html.push_str(&format!(
        r#"<span class="page">[p. {}]</span>"#,
        escape(p.as_str().trim())
      ));
    } else if c.name("brk").is_some() {
      html.push_str("<br>");
      en.push(' ');
    } else {
      html.push(' ');
      en.push(' ');
    }
  }
  let text = &raw[last..];
  html.push_str(&escape(text));
  en.push_str(text);
}

/// Visible text of an HTML fragment.
pub fn strip_tags(h: &str) -> String {
  static TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<[^>]*>").unwrap());
  let t = TAG.replace_all(h, " ");
  t.replace("&nbsp;", " ")
    .replace("&amp;", "&")
    .replace("&lt;", "<")
    .replace("&gt;", ">")
    .replace("&quot;", "\"")
    .replace("&#39;", "'")
}

/// English-only text for full-text search: tags, Devanagari and page refs removed.
pub fn english_gloss(html_senses: &[String]) -> String {
  // Devanagari with its Vedic extensions (꣡ accents, jihvāmūlīya, …).
  static DEVA: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"[\u{0900}-\u{097F}\u{1CD0}-\u{1CFF}\u{A8E0}-\u{A8FF}]+").unwrap()
  });
  static WS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").unwrap());
  static EMPTY_BRACKETS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\(\s*[,.;:/\-]*\s*\)|\[\s*[,.;:/\-]*\s*\]").unwrap());
  static ORPHAN_PUNCT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?:^|\s)(?:[/\-–—˚°]+\s*)+(?:\s|$)").unwrap());
  static SPACE_BEFORE_PUNCT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\s+([,.;:)])").unwrap());
  let mut out = String::new();
  for s in html_senses {
    let t = strip_tags(s);
    let t = DEVA.replace_all(&t, " ");
    // Punctuation orphaned by removing Sanskrit: `/ -`, `( )`, `[ ]`, `, ,`.
    let t = EMPTY_BRACKETS.replace_all(&t, " ");
    let t = ORPHAN_PUNCT.replace_all(&t, " ");
    let t = WS.replace_all(&t, " ");
    let t = SPACE_BEFORE_PUNCT.replace_all(&t, "$1");
    out.push_str(t.trim());
    out.push('\n');
  }
  out.trim().to_string()
}

/// `<a data-q="देवनागरी">label</a>` cross reference. The query is the
/// Devanagari label itself: unambiguous for the search endpoint and readable
/// when it lands in the search box.
pub fn xref(label_deva: &str, _slp1: &str) -> String {
  format!(r#"<a data-q="{0}">{0}</a>"#, escape(label_deva))
}

/// `<a data-q="query">label</a>` with a label that differs from the query.
pub fn link(label_deva: &str, query_deva: &str) -> String {
  format!(
    r#"<a data-q="{}">{}</a>"#,
    escape(query_deva),
    escape(label_deva)
  )
}

// ---------------------------------------------------------------- ashtadhyayi.com

/// Per-file conventions of the ashtadhyayi.com commentaries.
#[derive(Clone, Copy, Default)]
pub struct AshtaOpts {
  /// English prose (Vasu): `<i>`, footnotes and `- ` lists instead of the
  /// Sanskrit digitization's backticks and `#`.
  pub english: bool,
  /// ॒…॑ used as quotation marks (Bālamanoramā, Tattvabodhinī). Never set for
  /// Kāśikā or Vasu, which print real Vedic accents.
  pub accent_quotes: bool,
  /// `(1838 समाधानवार्तिकम् ॥ 9 ॥)` section labels (Mahābhāṣya).
  pub section_labels: bool,
}

/// `7.2.1` / `७.२.१` → sūtra id `7.2.001`.
pub fn sutra_id(num: &str) -> Option<String> {
  let num: String = num
    .chars()
    .map(|c| match c {
      '०'..='९' => char::from(b'0' + (c as u32 - '०' as u32) as u8),
      c => c,
    })
    .collect();
  let mut it = num.split('.').map(|p| p.trim().parse::<u32>().ok());
  match (it.next()??, it.next()??, it.next()??, it.next()) {
    (a, p, n, None) => Some(format!("{a}.{p}.{n:03}")),
    _ => None,
  }
}

/// `7.2.001` → `7.2.1`, the way citations print it.
pub fn short_sutra_id(id: &str) -> String {
  id.split('.')
    .map(|p| p.trim_start_matches('0'))
    .collect::<Vec<_>>()
    .join(".")
}

/// A digitization artifact: `#` between a consonant and the vowel that should
/// have been its sign (`मित#इ` = मिति); any other `#` is noise (`त #एव`).
fn fix_hashes(s: &str) -> String {
  static SPLIT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"([\u{0915}-\u{0939}\u{0958}-\u{095F}]़?)#([आ-ऋएऐओऔ])").unwrap());
  SPLIT
    .replace_all(s, |c: &regex::Captures| {
      let sign = match &c[2] {
        "आ" => "ा",
        "इ" => "ि",
        "ई" => "ी",
        "उ" => "ु",
        "ऊ" => "ू",
        "ऋ" => "ृ",
        "ए" => "े",
        "ऐ" => "ै",
        "ओ" => "ो",
        "औ" => "ौ",
        other => other,
      };
      format!("{}{sign}", &c[1])
    })
    .replace('#', "")
}

/// `` `X` `` → ‘X’. The side a backtick opens to is read from its neighbours
/// (they are not always paired); alternation decides only when that is unclear.
fn backtick_quotes(s: &str) -> String {
  let outside =
    |c: Option<char>| c.is_none_or(|c| c.is_whitespace() || "()[]{}।॥,;?!.-—–‘’`<>".contains(c));
  let mut out = String::with_capacity(s.len());
  let mut open = false;
  let mut prev = None;
  let mut it = s.chars().peekable();
  while let Some(c) = it.next() {
    if c == '`' {
      open = match (outside(prev), outside(it.peek().copied())) {
        (true, false) => true,
        (false, true) => false,
        _ => !open,
      };
      out.push(if open { '‘' } else { '’' });
    } else {
      out.push(c);
    }
    prev = Some(c);
  }
  out
}

/// Keep `<i>` / `</i>` (escaped as `&lt;i&gt;`) balanced within a fragment.
fn balanced_italics(h: &str) -> String {
  static TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"&lt;(/?)i&gt;").unwrap());
  let mut open = false;
  let mut out = TAG
    .replace_all(h, |c: &regex::Captures| {
      let opening = c[1].is_empty();
      if opening == open {
        return "";
      }
      open = opening;
      if opening { "<i>" } else { "</i>" }
    })
    .into_owned();
  if open {
    out.push_str("</i>");
  }
  out
}

/// ashtadhyayi.com commentary text → HTML fragment. `sutras` maps sūtra ids
/// to their text: citations become cross references to the cited sūtra.
///
/// Source markup: `<<sūtra>> [[7.2.1]]` citations, `<!vārttika!>`,
/// `<=gaṇasūtra=>`, `<{LSK570}>` / `<{02.0027}>` references and
/// `{$ {! 3 यु !} मिश्रणे $}` Dhātupāṭha quotations.
pub fn ashtadhyayi_to_html(
  raw: &str,
  sutras: &std::collections::HashMap<String, String>,
  o: AshtaOpts,
) -> String {
  macro_rules! re {
    ($p:expr) => {{
      static RE: LazyLock<Regex> = LazyLock::new(|| Regex::new($p).unwrap());
      &*RE
    }};
  }
  let mut s = crate::translit::nfc(raw.trim())
    .replace('\r', "")
    .replace("&##160;", " ");
  if o.english {
    // `</i>gati_` is a broken `<i>gati</i>`.
    s = re!(r"</i>([A-Za-z]+)_")
      .replace_all(&s, "</i><i>$1</i>")
      .replace('_', "");
  } else {
    // Private-use characters are glyphs of an unknown font: show them as lost.
    s = re!(r"[\u{E000}-\u{F8FF}]")
      .replace_all(&s, "\u{FFFD}")
      .into_owned();
    s = fix_hashes(&s);
    s = backtick_quotes(&s);
    // `***** इति … *****` section breaks.
    s = re!(r"\*(?:\s*\*)+").replace_all(&s, "\n").into_owned();
  }
  if o.accent_quotes {
    s = ACCENT_QUOTE.replace_all(&s, "‘$1’").into_owned();
    s = s.replace('\u{0952}', "‘").replace('\u{0951}', "’");
  }

  let mut h = escape(&s);
  h = re!(r"(?:&lt;&lt;((?:[^\[\]\n&]|&#39;|&quot;)+)(?:&gt;&gt;)?)?\s*\[\[([^\]]*)\]\]")
    .replace_all(&h, |c: &regex::Captures| {
      let id = sutra_id(&c[2]);
      let text = id.as_ref().and_then(|id| sutras.get(id));
      let num = id
        .as_deref()
        .map(short_sutra_id)
        .unwrap_or_else(|| c[2].trim().to_string());
      match (c.get(1), text) {
        // The label is escaped already.
        (Some(label), Some(t)) => format!(
          r#"<a data-q="{}">{}</a> <span class="ref">{num}</span>"#,
          escape(t),
          label.as_str().trim()
        ),
        (Some(label), None) => {
          format!(
            r#"‘{}’ <span class="ref">{num}</span>"#,
            label.as_str().trim()
          )
        }
        (None, Some(t)) => format!(r#" <span class="ref">{}</span>"#, link(&num, t)),
        (None, None) => format!(r#" <span class="ref">{num}</span>"#),
      }
    })
    .into_owned();
  // Without a number: a sūtra quoted in full is still a cross reference.
  h = re!(r"&lt;&lt;([^&\n]+)&gt;&gt;")
    .replace_all(&h, |c: &regex::Captures| {
      let label = c[1].trim();
      match sutras.values().any(|t| t == label) {
        true => link(label, label),
        false => format!("‘{label}’"),
      }
    })
    .into_owned();
  h = h.replace("&lt;&lt;", "‘").replace("&gt;&gt;", "’");
  h = re!(r"&lt;\{\s*(LSK|SK)?\s*(.*?)\s*\}&gt;")
    .replace_all(&h, |c: &regex::Captures| {
      let work = c
        .get(1)
        .map(|w| format!("{} ", w.as_str()))
        .unwrap_or_default();
      format!(r#"<span class="ref">{work}{}</span>"#, &c[2])
    })
    .into_owned();
  h = re!(r"\{!\s*([०-९]+)\s*!\}")
    .replace_all(&h, r#"<span class="ref">$1</span>"#)
    .into_owned();
  h = re!(r"\{!\s*(.*?)\s*!\}")
    .replace_all(&h, "<b>$1</b>")
    .into_owned();
  h = re!(r"\{\$\s*|\s*\$\}").replace_all(&h, "").into_owned();
  h = re!(r"&lt;([!=ऽ])\s*(.*?)\s*([!=ऽ])&gt;")
    .replace_all(&h, "<b>$2</b>")
    .into_owned();
  if o.section_labels {
    h = re!(r"\s*((?:\([^()<>\n]*(?:वार्तिक|वार्त्तिक|भाष्य|धिकरण|सूत्र)[^()<>\n]*\)\s*)+)(?:-\s)?")
      .replace_all(&h, |c: &regex::Captures| {
        format!("\n<small>{}</small> ", c[1].trim())
      })
      .into_owned();
  }
  if o.english {
    h = balanced_italics(&h);
    h = re!(r"(?m)^##\s*(.+?)\s*$")
      .replace_all(&h, "<b>$1</b>")
      .into_owned();
    h = re!(r"(?m)^-\s*\[(\d+)\]\s*[-—]?\s*")
      .replace_all(&h, "<sup>$1</sup> ")
      .into_owned();
    h = re!(r"\\\[(\d+)\\\]")
      .replace_all(&h, "<sup>$1</sup>")
      .into_owned();
    h = re!(r"(?m)^-\s+").replace_all(&h, "• ").into_owned();
  }
  h = h.replace(
    '\u{FFFD}',
    r#"<span class="lost" title="glyph lost in source">◌</span>"#,
  );
  h = re!(r"[ \t\u{00A0}]+").replace_all(&h, " ").into_owned();
  h = re!(r" ?\n ?").replace_all(h.trim(), "<br>").into_owned();
  collapse_breaks(&h)
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn mw_as() {
    assert_eq!(
      mw_as_to_iast("Sus3r. Su1ryas. Pa1n2. Page123"),
      "Suśr. Sūryas. Pāṇ. Page123"
    );
    assert_eq!(mw_as_to_iast("S3a1n3khGr2."), "ŚāṅkhGṛ.");
    assert_eq!(mw_as_to_iast("( अग्Un2. )"), "( अग्Uṇ. )");
  }

  #[test]
  fn escapes_then_marks() {
    let h = text_to_html(
      "{@अ@}¦ <x> [Page1-001-b+ 41]\nline2",
      Opts {
        cologne: true,
        ..Default::default()
      },
    );
    assert_eq!(
      h,
      r#"<b>अ</b>¦ &lt;x&gt; <span class="page">[p. 1-001-b+ 41]</span><br>line2"#
    );
  }

  #[test]
  fn quotes() {
    let h = text_to_html(
      "इति ॒सुपां सुलु॑ गिति",
      Opts {
        accent_quotes: true,
        ..Default::default()
      },
    );
    assert_eq!(h, "इति ‘सुपां सुलु’ गिति");
  }

  #[test]
  fn gloss() {
    let g = english_gloss(&[
      "अनग्नि/ अन्-अग्नि m. ( अन्-अग्निNir. )non-fire".into(),
      "अग्नि m. fire , sacrificial (गार्हपत्य, आहवनीय)".into(),
    ]);
    assert_eq!(g, "m. ( Nir.)non-fire\nm. fire, sacrificial");
  }

  #[test]
  fn cologne() {
    let (h, en) =
      cologne_to_html("{@Abandon@}¦,Ⓒ<lex>v. t.</lex>Ⓓ<s>tyaj</s> 1 <ab>P</ab>.Ⓝ{@[Abandon]ed@}");
    assert_eq!(
      h,
      r#"<b>Abandon</b> , <i>v. t.</i> <span class="sa">त्यज्</span> 1 <i>P</i>.<br><b>[Abandon]ed</b>"#
    );
    assert_eq!(en, "Abandon , v. t. 1 P. [Abandon]ed");
    let (h, _) = cologne_to_html(r#"BECOMINGNESS¦, {%s.%} {#yuktatA, OcityaM#}"#);
    assert_eq!(
      h,
      r#"BECOMINGNESS , <i>s.</i> <span class="sa">युक्तता, औचित्यं</span>"#
    );
  }

  #[test]
  fn ashtadhyayi_citations() {
    let sutras = [
      ("7.2.001", "सिचि वृद्धिः परस्मैपदेषु"),
      ("5.4.106", "द्वन्द्वाच्चुदषहान्तात् समाहारे"),
    ]
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .into();
    let f = |s: &str| ashtadhyayi_to_html(s, &sutras, AshtaOpts::default());
    assert_eq!(
      f("वृद्धिप्रदेशाः — <<सिचि वृद्धिः०>> [[७.२.१]] इत्येवमादयः॥"),
      r#"वृद्धिप्रदेशाः — <a data-q="सिचि वृद्धिः परस्मैपदेषु">सिचि वृद्धिः०</a> <span class="ref">7.2.1</span> इत्येवमादयः॥"#
    );
    assert_eq!(
      f("`द्वन्द्वात्` [[5.4.106]]  इति। <<भुज पालने>> [[9.9.9]]"),
      r#"‘द्वन्द्वात्’ <span class="ref"><a data-q="द्वन्द्वाच्चुदषहान्तात् समाहारे">5.4.106</a></span> इति। ‘भुज पालने’ <span class="ref">9.9.9</span>"#
    );
    assert_eq!(
      f("{$ {! 3 यु !} मिश्रणे $} (धातुपाठे <{02.0027}>) <{LSK570}> <!यणः वाच्यः!>"),
      r#"<b>3 यु</b> मिश्रणे (धातुपाठे <span class="ref">02.0027</span>) <span class="ref">LSK 570</span> <b>यणः वाच्यः</b>"#
    );
    assert_eq!(
      f("<<अ इति <<आ>> इति <<सिचि वृद्धिः [[7.2.1]]"),
      r#"‘अ इति ‘आ’ इति <a data-q="सिचि वृद्धिः परस्मैपदेषु">सिचि वृद्धिः</a> <span class="ref">7.2.1</span>"#
    );
    // Real accents stay; unknown glyphs and markup-like text are never dropped.
    assert_eq!(f("माध॑वश्च॒ <x>"), "माध॑वश्च॒ &lt;x&gt;");
    assert!(f("वृद्धि\u{f176}रिति").contains("◌"));
  }

  #[test]
  fn ashtadhyayi_digitization_noise() {
    assert_eq!(
      fix_hashes("अनित्यमित#इ त #एव अचष्ठ#आ#ः"),
      "अनित्यमिति त एव अचष्ठाः"
    );
    assert_eq!(
      backtick_quotes("`पठति`इति `\tदाक्षायणः` इति"),
      "‘पठति’इति ‘\tदाक्षायणः’ इति"
    );
    let h = ashtadhyayi_to_html(
      "इति ।*****इति सन्धिः*****अथ",
      &Default::default(),
      AshtaOpts::default(),
    );
    assert_eq!(h, "इति ।<br>इति सन्धिः<br>अथ");
  }

  #[test]
  fn ashtadhyayi_english() {
    let o = AshtaOpts {
      english: true,
      ..Default::default()
    };
    let h = ashtadhyayi_to_html(
      "The <i>sutra</i> \\[1\\] of </i>Kuvera_ &c.\n\n## Footnotes\n- [1] - कृदतिङ् ॥\n- x",
      &Default::default(),
      o,
    );
    assert_eq!(
      h,
      "The <i>sutra</i> <sup>1</sup> of <i>Kuvera</i> &amp;c.<br><br><b>Footnotes</b><br><sup>1</sup> कृदतिङ् ॥<br>• x"
    );
  }

  #[test]
  fn sutra_ids() {
    assert_eq!(sutra_id("७.२.१").as_deref(), Some("7.2.001"));
    assert_eq!(sutra_id(" 6.1.77").as_deref(), Some("6.1.077"));
    assert_eq!(sutra_id("6.1"), None);
    assert_eq!(short_sutra_id("6.1.077"), "6.1.77");
  }

  #[test]
  fn sanitize() {
    let h = sanitize_html(
      r#"<style>x</style><b>a</b><script>bad()</script><a href="bword://agni">x</a><font color="red">r</font>"#,
    );
    assert_eq!(
      h,
      r#"<b>a</b><a data-q="agni" rel="noopener noreferrer nofollow">x</a>r"#
    );
  }
}
