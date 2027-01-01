//! Text → GPUI text: one wrapping text with styled runs, and the words in it that lead somewhere.
//! Each run gets the bundled font of its script (GPUI would pick any installed one for Devanagari
//! in Latin text).

use crate::theme::{DEVA, KANNADA, LATIN, Palette, SYMBOLS, TAMIL, WIDE};
use dict_store::markup::{Go, Rich, Style};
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
    '\u{0310}' | '\u{0370}'..='\u{03ff}' | '\u{1f00}'..='\u{1fff}' => Some(WIDE),
    '¹' | '²' | '³' | '\u{2070}'..='\u{209f}' => Some(LATIN),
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
  let plain = parts
    .iter()
    .map(|(r, _)| (r.clone(), HighlightStyle::default()))
    .collect::<Vec<_>>();
  StyledText::new(t)
    .with_highlights(plain)
    .with_font_family_overrides(
      parts
        .into_iter()
        .map(|(r, f)| (r, f.into()))
        .collect::<Vec<_>>(),
    )
}

fn highlight(s: &Style, p: &Palette) -> HighlightStyle {
  let mut h = HighlightStyle::default();
  if s.bold {
    h.font_weight = Some(FontWeight::SEMIBOLD);
  }
  if s.italic {
    h.font_style = Some(FontStyle::Italic);
  }
  if s.small || s.page || s.cite || s.lost {
    h.color = Some(p.muted_fg);
  }
  h
}

/// What a fragment's words do: pressed, and pointed at (the index of a spot, or of none).
pub struct Touch<P, H> {
  pub press: P,
  pub point: H,
  /// The spot pointed at now
  pub at: Option<usize>,
}

/// A fragment as one element.
pub fn rich<P, H>(id: impl Into<ElementId>, r: &Rich, p: &Palette, touch: Touch<P, H>) -> AnyElement
where
  P: Fn(&Go, &mut Window, &mut App) + 'static,
  H: Fn(Option<usize>, &mut Window, &mut App) + 'static,
{
  // cut at every change: of style, of font, of spot
  let mut cuts: Vec<usize> = r
    .spans
    .iter()
    .map(|s| s.0.start)
    .chain(r.spots.iter().flat_map(|s| [s.range.start, s.range.end]))
    .collect();
  let fonts = by_font(&r.text);
  cuts.extend(fonts.iter().map(|f| f.0.start));
  cuts.push(r.text.len());
  cuts.sort_unstable();
  cuts.dedup();
  let (mut span, mut spot) = (0, 0);
  let mut marks = Vec::with_capacity(cuts.len());
  for w in cuts.windows(2) {
    let (a, b) = (w[0], w[1]);
    while span + 1 < r.spans.len() && r.spans[span].0.end <= a {
      span += 1;
    }
    while spot < r.spots.len() && r.spots[spot].range.end <= a {
      spot += 1;
    }
    let mut h = r
      .spans
      .get(span)
      .map(|s| highlight(&s.1, p))
      .unwrap_or_default();
    if let Some(s) = r.spots.get(spot).filter(|s| s.range.start <= a) {
      let here = touch.at == Some(spot);
      if s.marked || here {
        h.color = Some(p.primary);
        h.underline = Some(UnderlineStyle {
          thickness: px(1.),
          color: Some(p.primary.opacity(if here { 0.9 } else { 0.35 })),
          wavy: false,
        });
      }
    }
    marks.push((a..b, h));
  }
  let styled = StyledText::new(r.text.clone())
    .with_highlights(marks)
    .with_font_family_overrides(
      fonts
        .into_iter()
        .map(|(r, f)| (r, SharedString::from(f)))
        .collect::<Vec<_>>(),
    );
  if r.spots.is_empty() {
    return styled.into_any_element();
  }
  let ranges: Vec<Range<usize>> = r.spots.iter().map(|s| s.range.clone()).collect();
  let gos: Vec<Go> = r.spots.iter().map(|s| s.go.clone()).collect();
  let (find, press, point) = (ranges.clone(), touch.press, touch.point);
  InteractiveText::new(id, styled)
    .on_click(ranges, move |i, window, cx| press(&gos[i], window, cx))
    .on_hover(move |i, _, window, cx| {
      point(
        i.and_then(|i| find.iter().position(|r| r.contains(&i))),
        window,
        cx,
      )
    })
    .into_any_element()
}

/// `t` coloured from one end to the other, a syllable at a time (a gradient, which text cannot have).
pub fn shaded(t: &str, stops: &[gpui_kit::Hsla]) -> StyledText {
  let mut starts: Vec<usize> = Vec::new();
  let mut joined = false;
  for (i, c) in t.char_indices() {
    let sign = matches!(c, '\u{900}'..='\u{903}' | '\u{93a}'..='\u{94f}');
    if !sign && !joined {
      starts.push(i);
    }
    joined = c == '\u{94d}';
  }
  let n = starts.len().max(2) - 1;
  starts.push(t.len());
  let mix = |x: f32| {
    let x = x * (stops.len() - 1) as f32;
    let i = (x as usize).min(stops.len() - 2);
    let (a, b, f) = (stops[i].to_rgb(), stops[i + 1].to_rgb(), x - i as f32);
    let m = |a: f32, b: f32| a + (b - a) * f;
    gpui_kit::Rgba {
      r: m(a.r, b.r),
      g: m(a.g, b.g),
      b: m(a.b, b.b),
      a: 1.,
    }
  };
  let marks: Vec<_> = starts
    .windows(2)
    .enumerate()
    .map(|(i, w)| {
      let h = HighlightStyle {
        color: Some(mix(i as f32 / n as f32).into()),
        ..Default::default()
      };
      (w[0]..w[1], h)
    })
    .collect();
  StyledText::new(t.to_string()).with_highlights(marks)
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
      by_font("(√ गम्) Gk. ἄγω")
        .iter()
        .map(|x| x.1)
        .collect::<Vec<_>>(),
      [LATIN, SYMBOLS, DEVA, LATIN, WIDE]
    );
  }
}
