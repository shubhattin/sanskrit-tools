//! Entry HTML → styled runs. Entries hold sanitized fragments with only the tags of `docs/api.md`:
//! `b`, `i`, `br`, `small`, `sup`, `sub`, `span.page`, `span.ref`, `span.sa`, `span.lost[title]`,
//! `a[data-q]` (cross reference: search for the Devanagari value) and `a[href]` (external link).
//! Anything else is read as text.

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
}
