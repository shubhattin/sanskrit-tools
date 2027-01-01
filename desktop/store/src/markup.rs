//! Entry HTML → styled runs. Entries hold sanitized fragments with only the tags of `docs/api.md`:
//! `b`, `i`, `br`, `small`, `sup`, `sub`, `span.page`, `span.ref`, `span.sa`, `span.lost[title]`,
//! `a[data-q]` (cross reference: search for the Devanagari value) and `a[href]` (external link).
//! Anything else is read as text.

use std::ops::Range;

/// One run of text with one style.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Run {
  pub text: String,
  pub style: Style,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Style {
  pub bold: bool,
  pub italic: bool,
  pub small: bool,
  pub sup: bool,
  pub sub: bool,
  /// `span.page`: a page reference of the print edition
  pub page: bool,
  /// `span.ref`: a citation
  pub cite: bool,
  /// `span.lost`: a glyph lost in the source
  pub lost: bool,
  pub link: Option<Link>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Link {
  /// Search the dictionary for this (Devanagari)
  Search(String),
  /// Open this http(s) URL
  Url(String),
}

/// Where a piece of text leads.
#[derive(Clone, Debug, PartialEq)]
pub enum Go {
  /// A word of the text, or a cross reference to one: looked up where it stands
  Word(String),
  /// A cited sūtra, by its id (`6.1.077`)
  Sutra(String),
  Url(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Spot {
  pub range: Range<usize>,
  pub go: Go,
  /// The source (or a citation) marks it: shown as a link. The other words only answer a click.
  pub marked: bool,
}

/// A fragment ready to be drawn: its text, the styles of its parts, and where its words lead.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rich {
  pub text: String,
  pub spans: Vec<(Range<usize>, Style)>,
  pub spots: Vec<Spot>,
}

impl Rich {
  /// `panini`: a bare `6.1.101` cites a sūtra (the works on the Aṣṭādhyāyī; elsewhere it may be
  /// any book's).
  pub fn new(html: &str, panini: bool) -> Rich {
    Rich::of(&parse(html), panini)
  }

  pub fn of(runs: &[Run], panini: bool) -> Rich {
    let mut r = Rich::default();
    let mut spots = Vec::new();
    for (i, run) in runs.iter().enumerate() {
      let at = r.text.len();
      r.text.push_str(&shifted(run));
      let range = at..r.text.len();
      if let Some(l) = &run.style.link {
        let go = match l {
          Link::Url(u) => Go::Url(u.clone()),
          Link::Search(q) => {
            // `6.1.101` itself, or a word with the number after it: संहितायाम् 6.1.72
            let after = runs[i + 1..]
              .iter()
              .find(|x| !x.text.trim().is_empty())
              .filter(|x| x.style.cite)
              .map(|x| x.text.as_str());
            [Some(run.text.as_str()), after]
              .into_iter()
              .flatten()
              .find_map(whole_sutra)
              .map_or_else(|| Go::Word(q.clone()), Go::Sutra)
          }
        };
        spots.push(Spot {
          range: range.clone(),
          go,
          marked: true,
        });
      }
      r.spans.push((range, run.style.clone()));
    }
    let free = |spots: &[Spot], x: &Range<usize>| {
      !spots
        .iter()
        .any(|s| s.range.start < x.end && x.start < s.range.end)
    };
    for (range, id) in citations(&r.text, panini) {
      if free(&spots, &range) {
        spots.push(Spot {
          range,
          go: Go::Sutra(id),
          marked: true,
        });
      }
    }
    for range in words(&r.text) {
      if free(&spots, &range) {
        let w: String = r.text[range.clone()]
          .chars()
          // the Vedic accents
          .filter(|c| !matches!(c, '\u{951}'..='\u{954}' | '\u{1cd0}'..='\u{1cff}'))
          .collect();
        spots.push(Spot {
          range,
          go: Go::Word(w),
          marked: false,
        });
      }
    }
    spots.sort_by_key(|s| s.range.start);
    r.spots = spots;
    r
  }

  /// A snippet with `\u{1}`…`\u{2}` around the words searched for.
  pub fn snippet(s: &str) -> Rich {
    let mut runs = Vec::new();
    for (i, part) in s.split('\u{1}').enumerate() {
      let (hit, rest) = if i == 0 {
        ("", part)
      } else {
        part.split_once('\u{2}').unwrap_or((part, ""))
      };
      for (t, bold) in [(hit, true), (rest, false)] {
        if !t.is_empty() {
          runs.push(Run {
            text: t.into(),
            style: Style {
              bold,
              ..Default::default()
            },
          });
        }
      }
    }
    Rich::of(&runs, false)
  }

  /// The start of it, at most about `bytes` long, cut between words.
  pub fn start(&self, bytes: usize) -> Rich {
    let Some((end, _)) = self
      .text
      .char_indices()
      .find(|(i, c)| *i >= bytes && c.is_whitespace())
    else {
      return self.clone();
    };
    let cut = |r: &Range<usize>| r.start..r.end.min(end);
    Rich {
      text: self.text[..end].into(),
      spans: self
        .spans
        .iter()
        .filter(|s| s.0.start < end)
        .map(|s| (cut(&s.0), s.1.clone()))
        .collect(),
      spots: self
        .spots
        .iter()
        .filter(|s| s.range.end <= end)
        .cloned()
        .collect(),
    }
  }
}

const SUP: [char; 10] = ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'];
const SUB: [char; 10] = ['₀', '₁', '₂', '₃', '₄', '₅', '₆', '₇', '₈', '₉'];

/// One text cannot have two sizes: raised and lowered digits are written with their own letters.
fn shifted(run: &Run) -> String {
  let digits = if run.style.sup {
    SUP
  } else if run.style.sub {
    SUB
  } else {
    return run.text.clone();
  };
  run
    .text
    .chars()
    .map(|c| c.to_digit(10).map_or(c, |d| digits[d as usize]))
    .collect()
}

/// The Sanskrit words of a text. Parts of one (`°धर्म`, `-धर्म`) and single letters are left out.
fn words(t: &str) -> Vec<Range<usize>> {
  let letter = |c: char| matches!(c, '\u{900}'..='\u{963}' | '\u{971}'..='\u{97f}' | '\u{1cd0}'..='\u{1cff}' | '\u{200c}' | '\u{200d}');
  let mut out = Vec::new();
  let mut start: Option<usize> = None;
  for (i, c) in t.char_indices().chain([(t.len(), ' ')]) {
    match (letter(c), start) {
      (true, None) => start = Some(i),
      (false, Some(s)) => {
        let whole =
          !t[..s].ends_with(['°', '॰', '-', '˚', '०']) && !t[i..].starts_with(['°', '॰', '˚']);
        if whole && t[s..i].chars().count() > 1 {
          out.push(s..i);
        }
        start = None;
      }
      _ => {}
    }
  }
  out
}

fn digit(c: char) -> Option<u32> {
  c.to_digit(10)
    .or_else(|| ('०'..='९').contains(&c).then(|| c as u32 - '०' as u32))
}

/// A number at the start of `t`, and what follows it.
fn number(t: &str) -> Option<(u32, &str)> {
  let end = t.find(|c| digit(c).is_none()).unwrap_or(t.len());
  let n = t[..end].chars().filter_map(digit);
  (end > 0 && t[..end].chars().count() <= 3).then(|| (n.fold(0, |a, d| a * 10 + d), &t[end..]))
}

fn sutra_id(a: u32, p: u32, n: u32) -> Option<String> {
  ((1..=8).contains(&a) && (1..=4).contains(&p) && (1..=224).contains(&n))
    .then(|| format!("{a}.{p}.{n:03}"))
}

/// `6.1.77` (in any digits, `।` between them too) at the start of `t`: its id and its length.
fn sutra_at(t: &str, spaced: bool) -> Option<(String, usize)> {
  let sep = |t: &'_ str| -> Option<usize> {
    let s = if spaced { t.trim_start() } else { t };
    let r = s.strip_prefix(['.', '।'])?;
    let r = if spaced { r.trim_start() } else { r };
    Some(t.len() - r.len())
  };
  let (a, r) = number(t)?;
  let r = &r[sep(r)?..];
  let (p, r) = number(r)?;
  let r = &r[sep(r)?..];
  let (n, r) = number(r)?;
  // `6.1.1.2` is some other book's
  let longer = r.starts_with('.') && r[1..].starts_with(|c| digit(c).is_some());
  (!longer).then_some(())?;
  Some((sutra_id(a, p, n)?, t.len() - r.len()))
}

fn whole_sutra(t: &str) -> Option<String> {
  let t = t.trim();
  sutra_at(t, false).filter(|x| x.1 == t.len()).map(|x| x.0)
}

/// `vi, 2, 161` / `I. 1. 14` at the start of `t`.
fn roman_at(t: &str) -> Option<(String, usize)> {
  const ROMAN: [&str; 8] = ["i", "ii", "iii", "iv", "v", "vi", "vii", "viii"];
  let end = t.find(|c: char| !"ivIV".contains(c))?;
  let a = ROMAN.iter().position(|r| *r == t[..end].to_lowercase())? as u32 + 1;
  let sep = |r: &'_ str| -> Option<usize> {
    let x = r.strip_prefix(['.', ','])?.trim_start();
    Some(r.len() - x.len())
  };
  let r = &t[end..];
  let (p, r) = number(&r[sep(r)?..])?;
  let (n, r) = number(&r[sep(r)?..])?;
  Some((sutra_id(a, p, n)?, t.len() - r.len()))
}

/// The sūtras a text cites: `Pāṇ. vi, 2, 161` (Monier-Williams), `P. I. 1. 14` (Apte),
/// `पा॰ ६।१।१०१`, and in the works on the Aṣṭādhyāyī the bare `6.1.101`.
fn citations(t: &str, panini: bool) -> Vec<(Range<usize>, String)> {
  let mut out: Vec<(Range<usize>, String)> = Vec::new();
  let mut add = |range: Range<usize>, id: String| {
    if out.last().is_none_or(|l| l.0.end <= range.start) {
      out.push((range, id));
    }
  };
  let mut before = ' ';
  for (i, c) in t.char_indices() {
    let fresh =
      !before.is_alphanumeric() && before != '.' && !matches!(before, '\u{93e}'..='\u{94d}');
    before = c;
    if !fresh {
      continue;
    }
    let rest = &t[i..];
    if let Some(after) = rest
      .strip_prefix("Pāṇ.")
      .or_else(|| rest.strip_prefix("P."))
    {
      let x = after.trim_start();
      let upper = rest.starts_with("Pā") || x.starts_with(['I', 'V']);
      if let Some((id, n)) = roman_at(x).filter(|_| upper) {
        add(i..t.len() - x.len() + n, id);
      }
    } else if let Some(after) = rest.strip_prefix("पा") {
      let x = after.trim_start_matches(['०', '॰', '.']).trim_start();
      if let Some((id, n)) = sutra_at(x, true) {
        add(i..t.len() - x.len() + n, id);
      }
    } else if panini
      && digit(c).is_some()
      && let Some((id, n)) = sutra_at(rest, false)
    {
      add(i..i + n, id);
    }
  }
  out
}

fn unescape(s: &str) -> String {
  if !s.contains('&') {
    return s.to_string();
  }
  let mut out = String::with_capacity(s.len());
  let mut rest = s;
  while let Some(i) = rest.find('&') {
    out.push_str(&rest[..i]);
    rest = &rest[i..];
    let Some(end) = rest.find(';').filter(|e| *e <= 10) else {
      out.push('&');
      rest = &rest[1..];
      continue;
    };
    let ent = &rest[1..end];
    let ch = match ent {
      "amp" => Some('&'),
      "lt" => Some('<'),
      "gt" => Some('>'),
      "quot" => Some('"'),
      "apos" | "#39" => Some('\''),
      "nbsp" => Some('\u{a0}'),
      _ if ent.starts_with("#x") || ent.starts_with("#X") => u32::from_str_radix(&ent[2..], 16)
        .ok()
        .and_then(char::from_u32),
      _ if ent.starts_with('#') => ent[1..].parse().ok().and_then(char::from_u32),
      _ => None,
    };
    match ch {
      Some(c) => {
        out.push(c);
        rest = &rest[end + 1..];
      }
      None => {
        out.push('&');
        rest = &rest[1..];
      }
    }
  }
  out.push_str(rest);
  out
}

fn attr(tag: &str, name: &str) -> Option<String> {
  let i = tag.find(&format!("{name}="))?;
  let rest = &tag[i + name.len() + 1..];
  let q = rest.chars().next()?;
  if q == '"' || q == '\'' {
    let end = rest[1..].find(q)?;
    Some(unescape(&rest[1..1 + end]))
  } else {
    let end = rest.find([' ', '>', '/']).unwrap_or(rest.len());
    Some(unescape(&rest[..end]))
  }
}

#[derive(Clone)]
enum Open {
  B,
  I,
  Small,
  Sup,
  Sub,
  Page,
  Cite,
  Lost,
  Plain,
  Link,
}

/// The runs of one sanitized fragment, adjacent runs of one style merged.
pub fn parse(html: &str) -> Vec<Run> {
  let mut runs: Vec<Run> = Vec::new();
  let mut stack: Vec<(Open, Option<Link>)> = Vec::new();
  let style_of = |stack: &[(Open, Option<Link>)]| {
    let mut s = Style::default();
    for (o, l) in stack {
      match o {
        Open::B => s.bold = true,
        Open::I => s.italic = true,
        Open::Small => s.small = true,
        Open::Sup => s.sup = true,
        Open::Sub => s.sub = true,
        Open::Page => s.page = true,
        Open::Cite => s.cite = true,
        Open::Lost => s.lost = true,
        Open::Plain => {}
        Open::Link => s.link = l.clone(),
      }
    }
    s
  };
  let push = |runs: &mut Vec<Run>, text: String, style: Style| {
    if text.is_empty() {
      return;
    }
    if let Some(last) = runs.last_mut()
      && last.style == style
    {
      last.text.push_str(&text);
      return;
    }
    runs.push(Run { text, style });
  };
  let mut rest = html;
  while !rest.is_empty() {
    let Some(lt) = rest.find('<') else {
      push(&mut runs, unescape(rest), style_of(&stack));
      break;
    };
    if lt > 0 {
      push(&mut runs, unescape(&rest[..lt]), style_of(&stack));
    }
    rest = &rest[lt..];
    let Some(gt) = rest.find('>') else {
      push(&mut runs, unescape(rest), style_of(&stack));
      break;
    };
    let tag = &rest[1..gt];
    rest = &rest[gt + 1..];
    let closing = tag.starts_with('/');
    let name: String = tag
      .trim_start_matches('/')
      .chars()
      .take_while(|c| c.is_ascii_alphanumeric())
      .collect::<String>()
      .to_ascii_lowercase();
    if name == "br" {
      push(&mut runs, "\n".into(), style_of(&stack));
      continue;
    }
    if closing {
      if !stack.is_empty() {
        stack.pop();
      }
      continue;
    }
    if tag.ends_with('/') {
      continue;
    }
    let class = attr(tag, "class").unwrap_or_default();
    let open = match name.as_str() {
      "b" | "strong" => (Open::B, None),
      "i" | "em" => (Open::I, None),
      "small" => (Open::Small, None),
      "sup" => (Open::Sup, None),
      "sub" => (Open::Sub, None),
      "span" if class.split(' ').any(|c| c == "page") => (Open::Page, None),
      "span" if class.split(' ').any(|c| c == "ref") => (Open::Cite, None),
      "span" if class.split(' ').any(|c| c == "lost") => (Open::Lost, None),
      "a" => {
        let link = if let Some(q) = attr(tag, "data-q") {
          Some(Link::Search(q))
        } else {
          attr(tag, "href")
            .filter(|h| h.starts_with("http://") || h.starts_with("https://"))
            .map(Link::Url)
        };
        (Open::Link, link)
      }
      _ => (Open::Plain, None),
    };
    stack.push(open);
  }
  runs
}

/// The plain text of a fragment.
pub fn plain(html: &str) -> String {
  parse(html).into_iter().map(|r| r.text).collect()
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn styles_and_links() {
    let runs = parse(
      r#"<b>धर्म</b> m. law, <i>duty</i> <a data-q="कर्मन्">see कर्मन्</a><br><span class="ref">Mn. i, 2</span> &amp; more"#,
    );
    assert_eq!(runs[0].text, "धर्म");
    assert!(runs[0].style.bold);
    assert!(runs.iter().any(|r| r.style.italic && r.text == "duty"));
    let link = runs.iter().find(|r| r.style.link.is_some()).unwrap();
    assert_eq!(link.style.link, Some(Link::Search("कर्मन्".into())));
    assert_eq!(link.text, "see कर्मन्");
    assert!(runs.iter().any(|r| r.style.cite && r.text == "Mn. i, 2"));
    assert!(plain(r#"a &amp; b<br/>c"#).contains("a & b\nc"));
  }

  #[test]
  fn external_links_only_http() {
    let runs = parse(r#"<a href="javascript:x">x</a><a href="https://a.b">y</a>"#);
    assert_eq!(runs[0].style.link, None);
    assert_eq!(runs[1].style.link, Some(Link::Url("https://a.b".into())));
  }

  fn led(t: &str, panini: bool) -> Vec<(String, Go)> {
    let r = Rich::new(t, panini);
    let text = |s: &Spot| r.text[s.range.clone()].to_string();
    r.spots.iter().map(|s| (text(s), s.go.clone())).collect()
  }

  #[test]
  fn sutras_cited() {
    let s = |t: &str, id: &str| (t.to_string(), Go::Sutra(id.into()));
    assert_eq!(
      led("(<i>Pāṇ. vi, 2, 161</i>; RV. i, 1, 4)", false),
      [s("Pāṇ. vi, 2, 161", "6.2.161")]
    );
    assert_eq!(
      led("so P. I. 1. 14. S", false),
      [s("P. I. 1. 14", "1.1.014")]
    );
    assert_eq!(
      led("(पा॰ ६ । १ । ३ सू", false)[0],
      s("पा॰ ६ । १ । ३", "6.1.003")
    );
    assert_eq!(led("पा० १।४।२४)", false), [s("पा० १।४।२४", "1.4.024")]);
    // any book's number, a longer one, no such sūtra
    assert!(led("Ms. 1.3.5 · 1.2.3.4 · 9.9.1", false).is_empty());
    assert_eq!(
      led("1.3.5 · 1.2.3.4 · 9.9.1", true),
      [s("1.3.5", "1.3.005")]
    );
    // a link to a sūtra by its number, or with the number beside it
    assert_eq!(
      led(
        r#"<a data-q="संहितायाम्">संहितायाम्</a> <span class="ref">6.1.72</span>"#,
        false
      ),
      [s("संहितायाम्", "6.1.072")]
    );
    assert_eq!(
      led(r#"<a data-q="एचः">1.1.70</a>"#, false),
      [s("1.1.70", "1.1.070")]
    );
  }

  #[test]
  fn words_of_a_text() {
    let w = |t: &str| (t.to_string(), Go::Word(t.into()));
    assert_eq!(
      led("the धर्म of रामः, °मात्, न", false),
      [w("धर्म"), w("रामः")]
    );
    // accents are left out of what is looked up
    assert_eq!(
      led("अ॒ग्निम्", false),
      [("अ॒ग्निम्".to_string(), Go::Word("अग्निम्".into()))]
    );
    let r = Rich::new("<b>धर्म</b> is law", false).start(4);
    assert_eq!((r.text.as_str(), r.spots.len()), ("धर्म", 1));
  }
}
