//! Small pieces everything is made of.

use crate::rich;
use crate::theme::{DEVA, Palette, shadow};
use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
  App, Div, ElementId, FontWeight, Hsla, InteractiveElement as _, ParentElement as _, SharedString,
  Stateful, Styled as _, Window, div, px, relative,
};

/// A clickable piece with a hover colour.
pub fn press(id: impl Into<ElementId>, p: &Palette) -> Stateful<Div> {
  let hover = p.hover;
  div().id(id).cursor_pointer().hover(move |s| s.bg(hover))
}

/// The same, or the chosen one of several, in the colour given.
pub fn press_or_on(id: impl Into<ElementId>, on: Option<Hsla>, p: &Palette) -> Stateful<Div> {
  match on {
    Some(c) => div().id(id).cursor_pointer().bg(c),
    None => press(id, p),
  }
}

pub fn deva(t: impl Into<SharedString>) -> Div {
  div().font_family(DEVA).child(t.into())
}

/// What lies on the page.
pub fn surface(p: &Palette) -> Div {
  div()
    .rounded(px(12.))
    .bg(p.card)
    .border_1()
    .border_color(p.border)
    .shadow(shadow(1, p))
}

pub fn badge(t: impl Into<SharedString>, c: Hsla) -> Div {
  div()
    .flex_none()
    .px_1p5()
    .rounded(px(5.))
    .text_size(px(11.5))
    .line_height(relative(1.65))
    .font_weight(FontWeight::MEDIUM)
    .bg(c.opacity(0.11))
    .border_1()
    .border_color(c.opacity(0.22))
    .text_color(c)
    .child(rich::text(t))
}

pub fn dot(c: Hsla) -> Div {
  div().flex_none().size(px(7.)).rounded_full().bg(c)
}

/// An icon alone.
pub fn icon_button(id: impl Into<ElementId>, icon: IconName, p: &Palette) -> Stateful<Div> {
  press(id, p)
    .flex_none()
    .p_1p5()
    .rounded(px(7.))
    .child(Icon::new(icon).small().text_color(p.muted_fg))
}

/// An icon with a word: what can be done here.
pub fn action(id: impl Into<ElementId>, icon: IconName, t: &str, p: &Palette) -> Stateful<Div> {
  press(id, p)
    .flex()
    .flex_none()
    .items_center()
    .gap_1()
    .px_1p5()
    .py_0p5()
    .rounded(px(6.))
    .text_size(px(12.5))
    .font_weight(FontWeight::MEDIUM)
    .text_color(p.fg.opacity(0.85))
    .child(Icon::new(icon).xsmall().text_color(p.muted_fg))
    .child(rich::text(t.to_string()))
}

/// A filled button.
pub fn main_button(id: impl Into<ElementId>, t: &'static str, p: &Palette) -> Stateful<Div> {
  div()
    .id(id)
    .flex_none()
    .cursor_pointer()
    .px_4()
    .py_1p5()
    .rounded(px(9.))
    .bg(p.primary)
    .text_color(p.primary_fg)
    .text_sm()
    .font_weight(FontWeight::SEMIBOLD)
    .hover(|s| s.opacity(0.9))
    .child(t)
}

/// A rounded chip, filled when on.
pub fn chip(id: impl Into<ElementId>, on: bool, p: &Palette) -> Stateful<Div> {
  press_or_on(id, on.then(|| p.primary.opacity(0.13)), p)
    .flex()
    .flex_none()
    .items_center()
    .gap_1p5()
    .px_2p5()
    .py(px(2.5))
    .rounded_full()
    .border_1()
    .border_color(if on {
      p.primary.opacity(0.45)
    } else {
      p.border
    })
    .text_size(px(13.))
    .line_height(relative(1.5))
    .when(on, |d| {
      d.text_color(p.primary).font_weight(FontWeight::SEMIBOLD)
    })
    .when(!on, |d| d.bg(p.card))
}

pub fn tip(
  t: impl Into<SharedString>,
) -> impl Fn(&mut Window, &mut App) -> gpui_kit::AnyView + 'static {
  let t: SharedString = t.into();
  move |window, cx| gpui_kit::component::tooltip::Tooltip::new(t.clone()).build(window, cx)
}

pub fn thousands(n: i64) -> String {
  let s = n.to_string();
  let mut out = String::new();
  for (i, c) in s.chars().enumerate() {
    if i > 0 && (s.len() - i).is_multiple_of(3) {
      out.push(',');
    }
    out.push(c);
  }
  out
}

pub fn language(code: &str) -> &'static str {
  match code {
    "sa" => "Sanskrit",
    "en" => "English",
    "hi" => "Hindi",
    "kn" => "Kannada",
    "ta" => "Tamil",
    _ => "",
  }
}
