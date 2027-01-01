//! Entry markup → GPUI text: one wrapping text with styled runs and links. Each run gets the
//! bundled font of its script (GPUI would pick any installed one for Devanagari in Latin text).

use crate::theme::{DEVA, KANNADA, LATIN, Palette, SYMBOLS, TAMIL};
use dict_store::markup::{Link, Run, Style};
use gpui_kit::{
  AnyElement, App, ElementId, FontStyle, FontWeight, HighlightStyle, InteractiveText,
  IntoElement as _, SharedString, StyledText, UnderlineStyle, Window, px,
};
use std::ops::Range;

/// The font of a character's script; `None` for what goes with any (spaces, digits, signs).
fn font_of(c: char) -> Option<&'static str> {
  match c {
    '\u{0900}'..='\u{097f}' | '\u{1cd0}'..='\u{1cff}' | '\u{a8e0}'..='\u{a8ff}' => Some(DEVA),
    '\u{0c80}'..='\u{0cff}' => Some(KANNADA),
    '\u{0b80}'..='\u{0bff}' => Some(TAMIL),
    '√' | '≍' | '●' | '⋎' | '←' | '→' | '⏑' | '〈' | '〉' | '\u{2160}'..='\u{216b}' => {
      Some(SYMBOLS)
    }
    // joiners belong to the letters around them
    '\u{200c}' | '\u{200d}' | '\u{25cc}' => None,
    c if c.is_alphabetic() || c.is_ascii_graphic() => Some(LATIN),
    _ => None,
  }
}

/// The parts of a text by font, in order, covering all of it.
pub fn by_font(text: &str) -> Vec<(Range<usize>, &'static str)> {
  let mut out: Vec<(Range<usize>, &'static str)> = Vec::new();
  for (i, c) in text.char_indices() {
    let end = i + c.len_utf8();
    match (font_of(c), out.last_mut()) {
      (Some(f), Some(last)) if last.1 == f => last.0.end = end,
      (Some(f), _) => out.push((i..end, f)),
      (None, Some(last)) => last.0.end = end,
      (None, None) => out.push((i..end, LATIN)),
    }
  }
  out
}

/// Plain text, each script in its font.
pub fn text(t: impl Into<SharedString>) -> StyledText {
  let t: SharedString = t.into();
  let parts = by_font(&t);
  StyledText::new(t)
    .with_highlights(
      parts
        .iter()
        .map(|(r, _)| (r.clone(), HighlightStyle::default()))
        .collect::<Vec<_>>(),
    )
    .with_font_family_overrides(
      parts
        .into_iter()
        .map(|(r, f)| (r, f.into()))
        .collect::<Vec<_>>(),
    )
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

fn highlight(s: &Style, p: &Palette) -> HighlightStyle {
  let mut h = HighlightStyle::default();
  if s.bold {
    h.font_weight = Some(FontWeight::BOLD);
  }
  if s.italic {
    h.font_style = Some(FontStyle::Italic);
  }
  if s.small || s.page || s.cite || s.lost {
    h.color = Some(p.muted_fg);
  }
  if s.link.is_some() {
    h.color = Some(p.primary);
    h.underline = Some(UnderlineStyle {
      thickness: px(1.),
      color: Some(p.primary.opacity(0.35)),
      wavy: false,
    });
  }
  h
}

/// The runs as one element; `on_link` is called with the link clicked.
pub fn runs(
  id: impl Into<ElementId>,
  runs: &[Run],
  p: &Palette,
  on_link: impl Fn(&Link, &mut Window, &mut App) + 'static,
) -> AnyElement {
  let mut all = String::new();
  let (mut marks, mut fonts) = (Vec::new(), Vec::new());
  let (mut ranges, mut links) = (Vec::new(), Vec::new());
  for r in runs {
    let t = shifted(r);
    let at = all.len();
    let h = highlight(&r.style, p);
    for (x, f) in by_font(&t) {
      let x = at + x.start..at + x.end;
      marks.push((x.clone(), h));
      fonts.push((x, SharedString::from(f)));
    }
    if let Some(l) = &r.style.link {
      ranges.push(at..at + t.len());
      links.push(l.clone());
    }
    all.push_str(&t);
  }
  let styled = StyledText::new(all)
    .with_highlights(marks)
    .with_font_family_overrides(fonts);
  if links.is_empty() {
    return styled.into_any_element();
  }
  InteractiveText::new(id, styled)
    .on_click(ranges, move |i, window, cx| on_link(&links[i], window, cx))
    .into_any_element()
}

/// A snippet with `\u{1}`…`\u{2}` around the words searched for, as runs.
pub fn snippet(s: &str) -> Vec<Run> {
  let mut out = Vec::new();
  for (i, part) in s.split('\u{1}').enumerate() {
    let (hit, rest) = if i == 0 {
      ("", part)
    } else {
      part.split_once('\u{2}').unwrap_or((part, ""))
    };
    for (t, bold) in [(hit, true), (rest, false)] {
      if !t.is_empty() {
        out.push(Run {
          text: t.into(),
          style: Style {
            bold,
            ..Default::default()
          },
        });
      }
    }
  }
  out
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn fonts_by_script() {
    let t = "dharma धर्म्म, ಧರ್ಮ";
    let f = by_font(t);
    assert_eq!(
      f.iter().map(|x| x.1).collect::<Vec<_>>(),
      [LATIN, DEVA, LATIN, KANNADA]
    );
    assert_eq!(&t[f[1].0.clone()], "धर्म्म");
    // they cover the text without gaps
    assert!(f.windows(2).all(|w| w[0].0.end == w[1].0.start) && f.last().unwrap().0.end == t.len());
    assert!(by_font("").is_empty());
    assert_eq!(
      by_font("(√ गम्)").iter().map(|x| x.1).collect::<Vec<_>>(),
      [LATIN, SYMBOLS, DEVA, LATIN]
    );
  }

  #[test]
  fn marks_in_a_snippet() {
    let r = snippet("the \u{1}fire\u{2} of");
    assert_eq!(
      r.iter()
        .map(|x| (x.text.as_str(), x.style.bold))
        .collect::<Vec<_>>(),
      [("the ", false), ("fire", true), (" of", false)]
    );
  }
}
