//! What lies over the page: the panel at the side, the dialog with tables, and what pops up at the
//! pointer. And the frame that holds it all together.

use crate::app::*;
use crate::chrome::{PLACES, RAIL, SIDE_LIST};
use crate::rich;
use crate::theme::{self, Palette, pal, shadow, work_tone};
use crate::ui::*;
use dict_store::page::{Route, Section};
use gpui_kit::assets::IconName;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
  Anchor, Animation, AnimationExt as _, AnyElement, Context, FontWeight, InteractiveElement as _,
  IntoElement, MouseButton, NavigationDirection, ParentElement as _, Render,
  StatefulInteractiveElement as _, Styled as _, Window, anchored, deferred, div, linear_color_stop,
  linear_gradient, list, px, relative, svg,
};
use std::time::Duration;

/// The widest a page's column gets, before the zoom.
pub const COLUMN: f32 = 900.;

/// How the window is divided: widths, in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plan {
  /// The panel, when it is open
  pub side: f32,
  /// It stands beside the page; otherwise over it
  pub beside: bool,
  /// Where the page is (without the lists)
  pub main: f32,
  pub dialog: f32,
  /// The dialog and the panel stand side by side
  pub share: bool,
  /// The list of works found in stands beside the results
  pub places: bool,
}

pub fn plan(w: f32, zoom: f32, list: bool, side: bool, places: bool) -> Plan {
  let rest = w - RAIL * zoom;
  let list = if list { SIDE_LIST * zoom } else { 0. };
  let panel = (w * 0.35).clamp(390. * zoom, 540. * zoom).min(rest - 40.);
  let beside = side && rest - list - panel >= 470. * zoom;
  let main = rest - list - if beside { panel } else { 0. };
  let places = places && main >= (PLACES + 560.) * zoom;
  let share = side && w - panel >= 620. * zoom;
  let free = if share { w - panel } else { w };
  Plan {
    side: panel,
    beside,
    main: main - if places { PLACES * zoom } else { 0. },
    dialog: (free - 40.).min(1040. * zoom),
    share,
    places,
  }
}

fn kind_of(r: &Route) -> (&'static str, IconName) {
  match r {
    Route::Word(_) => ("Word", IconName::BookOpen),
    Route::Entry(_) => ("Entry", IconName::BookOpen),
    Route::Sutra { .. } => ("Sūtra", IconName::ScrollText),
    Route::Derive { .. } => ("Derivation", IconName::GitBranch),
    Route::Dhatu { .. } => ("Root", IconName::Sprout),
    Route::Noun { .. } => ("Declension", IconName::Table2),
    Route::Paradigm { .. } => ("Table of forms", IconName::Table2),
    _ => ("", IconName::BookOpen),
  }
}

impl AppView {
  pub(crate) fn plan(&self, window: &Window) -> Plan {
    plan(
      f32::from(window.viewport_size().width),
      self.config.zoom,
      self.has_side_list(),
      !self.side.is_empty(),
      self.main.page.places.len() > 1,
    )
  }

  /// The room a page's blocks have.
  pub(crate) fn room(&self, pane: Pane, window: &Window) -> f32 {
    let plan = self.plan(window);
    let z = self.config.zoom;
    match pane {
      Pane::Main => plan.main.min(COLUMN * z) - 40.,
      Pane::Side => plan.side - 36.,
      Pane::Dialog => plan.dialog - 48.,
    }
  }

  /// The blocks of what `pane` shows.
  pub(crate) fn blocks(&self, pane: Pane, cx: &mut Context<Self>) -> AnyElement {
    let Some(v) = self.view(pane) else {
      return div().into_any_element();
    };
    if v.loading && v.page.blocks.is_empty() {
      return self.waiting(v.serial, cx);
    }
    let rows = list(
      v.list.clone(),
      cx.processor(move |this, ix: usize, window, cx| this.block(pane, ix, window, cx)),
    )
    .size_full();
    div()
      .id(("blocks", v.serial))
      .relative()
      .size_full()
      .when(v.loading && !v.page.blocks.is_empty(), |d| d.opacity(0.7))
      .child(rows)
      .vertical_scrollbar(&v.list)
      .into_any_element()
  }

  /// In place of a page not made yet: its outline.
  fn waiting(&self, serial: usize, cx: &mut Context<Self>) -> AnyElement {
    let p = pal(cx);
    let z = self.config.zoom;
    let bar = |w: f32, h: f32| {
      div()
        .w(relative(w))
        .h(px(h * z))
        .rounded(px(10.))
        .bg(p.fg.opacity(0.08))
    };
    div()
      .size_full()
      .p_5()
      .child(
        v_flex()
          .w_full()
          .max_w(px(COLUMN * z - 40.))
          .mx_auto()
          .gap_3()
          .child(bar(0.4, 30.))
          .child(bar(1., 96.))
          .child(bar(1., 190.))
          .child(bar(0.7, 16.)),
      )
      .with_animation(
        ("waiting", serial),
        Animation::new(Duration::from_millis(1600)).repeat(),
        move |d, t| d.opacity(0.35 + 0.65 * (t * std::f32::consts::PI).sin().abs()),
      )
      .into_any_element()
  }

  /// The head of a panel: where one came from, what it is, out to a page of its own.
  /// (Corners are rounded piece by piece: GPUI does not cut children at their parent's.)
  fn head(&self, pane: Pane, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
    let trail = match pane {
      Pane::Dialog => &self.dialog,
      _ => &self.side,
    };
    let Some(v) = trail.last() else {
      return div().into_any_element();
    };
    let (name, icon) = kind_of(&v.route);
    let n = trail.len();
    let route = v.route.clone();
    let title = |v: &View| match &v.route {
      Route::Word(w) => w.text.clone(),
      Route::Sutra { id, .. } => id.clone(),
      _ if v.page.title.is_empty() => "…".into(),
      _ => v.page.title.clone(),
    };
    // the last few it came through
    let before = trail[..n - 1].iter().enumerate().skip(n.saturating_sub(4));
    h_flex()
      .flex_none()
      .gap_1()
      .pl_3()
      .pr_2()
      .h(px(42. * self.config.zoom))
      .when(pane == Pane::Dialog, |d| d.rounded_t(px(15.)))
      .border_b_1()
      .border_color(p.border)
      .bg(linear_gradient(
        100.,
        linear_color_stop(p.primary.opacity(0.09), 0.),
        linear_color_stop(p.saffron.opacity(0.07), 1.),
      ))
      .when(n > 1, |d| {
        d.child(
          icon_button("trail-back", IconName::ArrowLeft, p)
            .tooltip(tip("Back (Alt ←)"))
            .on_click(cx.listener(move |this, _, _, cx| this.back_to(pane, n - 1, cx))),
        )
      })
      .children(before.map(|(i, v)| {
        h_flex()
          .flex_none()
          .child(
            press(("crumb", i), p)
              .max_w(px(96.))
              .truncate()
              .px_1()
              .rounded(px(5.))
              .text_size(px(12.5))
              .text_color(p.muted_fg)
              .child(rich::text(title(v)))
              .on_click(cx.listener(move |this, _, _, cx| this.back_to(pane, i + 1, cx))),
          )
          .child(
            Icon::new(IconName::ChevronRight)
              .xsmall()
              .text_color(p.muted_fg.opacity(0.6)),
          )
      }))
      .child(
        h_flex()
          .flex_1()
          .min_w_0()
          .gap_1p5()
          .pl_1()
          .text_size(px(12.5))
          .font_weight(FontWeight::MEDIUM)
          .text_color(p.muted_fg)
          .child(Icon::new(icon).xsmall().text_color(p.primary))
          .child(name),
      )
      .child(
        icon_button("as-page", IconName::Maximize2, p)
          .tooltip(tip("Open as the page (Ctrl click does it from a link)"))
          .on_click(
            cx.listener(move |this, _, window, cx| this.open_page(route.clone(), window, cx)),
          ),
      )
      .child(
        icon_button("close", IconName::Close, p)
          .tooltip(tip("Close (Esc)"))
          .on_click(cx.listener(move |this, _, _, cx| this.close_pane(pane, cx))),
      )
      .into_any_element()
  }

  fn side_panel(&self, plan: &Plan, cx: &mut Context<Self>) -> Option<AnyElement> {
    let first = self.side.first()?.serial;
    let p = pal(cx);
    let w = plan.side;
    let panel = v_flex()
      .id("side-panel")
      .occlude()
      .w(px(w))
      .h_full()
      .flex_none()
      .bg(p.raised)
      .border_l_1()
      .border_color(p.border)
      .when(!plan.beside, |d| d.shadow(shadow(2, &p)))
      .child(self.head(Pane::Side, &p, cx))
      .child(
        div()
          .flex_1()
          .min_h_0()
          .w_full()
          .child(self.blocks(Pane::Side, cx)),
      );
    Some(
      panel
        .with_animation(
          ("side-in", first),
          Animation::new(Duration::from_millis(170)).with_easing(gpui_kit::ease_out_quint()),
          move |d, t| d.opacity(0.3 + 0.7 * t).mr(px(-(1. - t) * 56.)),
        )
        .into_any_element(),
    )
  }

  fn dialog(&self, plan: &Plan, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
    let first = self.dialog.first()?.serial;
    let p = pal(cx);
    let z = self.config.zoom;
    let h = f32::from(window.viewport_size().height);
    let narrow = matches!(
      self.dialog.last()?.route,
      Route::Noun { .. } | Route::Paradigm { .. }
    ) && !self
      .dialog
      .last()?
      .page
      .blocks
      .iter()
      .any(|b| matches!(b, dict_store::page::Block::Grid(g) if g.len() > 1));
    let w = if narrow {
      plan.dialog.min(680. * z)
    } else {
      plan.dialog
    };
    let panel = v_flex()
      .id("dialog")
      .occlude()
      .w(px(w))
      .h(px((h - 56.).min(if narrow { 660. } else { 780. } * z)))
      .rounded(px(16.))
      .overflow_hidden()
      .bg(p.raised)
      .border_1()
      .border_color(p.border)
      .shadow(shadow(2, &p))
      .child(self.head(Pane::Dialog, &p, cx))
      .child(
        div()
          .flex_1()
          .min_h_0()
          .w_full()
          .child(self.blocks(Pane::Dialog, cx)),
      )
      .with_animation(
        ("dialog-in", first),
        Animation::new(Duration::from_millis(160)).with_easing(gpui_kit::ease_out_quint()),
        |d, t| d.opacity(0.2 + 0.8 * t).mt(px((1. - t) * 14.)),
      );
    Some(
      div()
        .id("dialog-back")
        .occlude()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .bg(gpui_kit::black().opacity(if p.dark { 0.5 } else { 0.22 }))
        .on_click(cx.listener(|this, _, _, cx| this.close_pane(Pane::Dialog, cx)))
        // (a click inside is none on what is behind)
        .child(
          div()
            .id("dialog-front")
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(panel),
        )
        .into_any_element(),
    )
  }

  fn popup(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
    let p = pal(cx);
    let z = self.config.zoom;
    let pop = self.popup.as_ref()?;
    let serial = pop.serial;
    let body = match &pop.kind {
      PopupKind::Term(t) => {
        let lang = |tag: &'static str, t: &str| {
          h_flex()
            .items_start()
            .gap_2p5()
            .child(
              div()
                .flex_none()
                .w(px(44.))
                .text_center()
                .rounded(px(5.))
                .bg(p.muted)
                .text_size(px(11.))
                .line_height(relative(1.7))
                .text_color(p.muted_fg)
                .child(rich::text(tag)),
            )
            .child(div().flex_1().min_w_0().child(rich::text(t.to_string())))
        };
        v_flex()
          .w(px(320. * z))
          .child(
            h_flex()
              .gap_2()
              .flex_wrap()
              .items_baseline()
              .px_3p5()
              .py_2p5()
              .rounded_t(px(11.))
              .border_b_1()
              .border_color(p.border)
              .bg(linear_gradient(
                100.,
                linear_color_stop(p.primary.opacity(0.11), 0.),
                linear_color_stop(p.saffron.opacity(0.09), 1.),
              ))
              .child(
                deva(t.sa.clone())
                  .text_lg()
                  .line_height(relative(1.4))
                  .font_weight(FontWeight::BOLD),
              )
              .children(t.iast.clone().map(|i| {
                div()
                  .text_xs()
                  .italic()
                  .text_color(p.muted_fg)
                  .child(rich::text(i))
              }))
              .child(div().flex_1())
              .child(badge(t.category.clone(), p.primary)),
          )
          .child(
            v_flex()
              .gap_1p5()
              .px_3p5()
              .py_3()
              .text_sm()
              .line_height(relative(1.5))
              .child(lang("EN", &t.en))
              .child(lang("हिन्दी", &t.hi)),
          )
          .children(t.note.clone().map(|n| {
            div()
              .px_3p5()
              .py_2()
              .rounded_b(px(11.))
              .border_t_1()
              .border_color(p.border)
              .bg(p.muted.opacity(0.5))
              .text_size(px(12.5))
              .line_height(relative(1.55))
              .text_color(p.muted_fg)
              .child(rich::text(n))
          }))
          .into_any_element()
      }
      PopupKind::Menu(pane, items) => {
        let pane = *pane;
        v_flex()
          .p_1()
          .min_w(px(180. * z))
          .children(items.iter().enumerate().map(|(i, (t, to))| {
            let to = to.clone();
            press(("menu", i), &p)
              .px_2p5()
              .py_1()
              .rounded(px(7.))
              .text_sm()
              .child(rich::text(t.clone()))
              .on_click(
                cx.listener(move |this, _, window, cx| this.follow(pane, to.clone(), window, cx)),
              )
          }))
          .into_any_element()
      }
      PopupKind::Works => self.works_menu(&p, cx),
    };
    Some(
      deferred(
        anchored()
          .position(pop.at)
          .anchor(Anchor::TopLeft)
          .offset(gpui_kit::point(px(-12.), px(14.)))
          .snap_to_window_with_margin(px(10.))
          .child(
            div()
              .id(("popup", serial))
              .occlude()
              .rounded(px(12.))
              .overflow_hidden()
              .bg(p.raised)
              .border_1()
              .border_color(p.border)
              .shadow(shadow(2, &p))
              .on_mouse_down_out(
                cx.listener(move |this, _, window, cx| this.close_popup(serial, window, cx)),
              )
              .child(body)
              .with_animation(
                ("popup-in", serial),
                Animation::new(Duration::from_millis(110)),
                |d, t| d.opacity(t),
              ),
          ),
      )
      .with_priority(3)
      .into_any_element(),
    )
  }

  /// The works search looks in, to tick.
  fn works_menu(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
    let Some(s) = &self.store else {
      return div().into_any_element();
    };
    let z = self.config.zoom;
    let off = &self.config.works_off;
    let all: Vec<String> = s.dictionaries().iter().map(|d| d.slug.clone()).collect();
    let only = |slugs: &'static [&'static str]| {
      let all = all.clone();
      cx.listener(move |this: &mut AppView, _: &gpui_kit::ClickEvent, _, cx| {
        let rest = all.iter().filter(|s| !slugs.contains(&s.as_str()));
        let rest: Vec<String> = if slugs.is_empty() {
          vec![]
        } else {
          rest.cloned().collect()
        };
        this.toggle_works(all.clone(), true, cx);
        this.toggle_works(rest, false, cx);
      })
    };
    v_flex()
      .w(px(330. * z))
      .max_h(px(430. * z))
      .child(
        h_flex()
          .flex_none()
          .gap_1p5()
          .p_2p5()
          .border_b_1()
          .border_color(p.border)
          .child(
            div()
              .flex_1()
              .text_sm()
              .font_weight(FontWeight::SEMIBOLD)
              .child("Search in"),
          )
          .child(
            chip("only-two", false, p)
              .child("MW + Apte")
              .on_click(only(&["mw", "apte"])),
          )
          .child(
            chip("all-works", off.is_empty(), p)
              .child("All")
              .on_click(only(&[])),
          ),
      )
      .child(
        v_flex()
          .id("works-menu")
          .flex_1()
          .min_h_0()
          .p_1p5()
          .overflow_y_scroll()
          .children(s.dictionaries().iter().enumerate().map(|(i, d)| {
            let on = !off.contains(&d.slug);
            let slug = d.slug.clone();
            press(("work-tick", i), p)
              .flex()
              .flex_none()
              .items_center()
              .gap_2()
              .px_2()
              .py(px(4.))
              .rounded(px(7.))
              .text_size(px(13.))
              .child(tick(on, p))
              .child(dot(work_tone(&d.kind, p)))
              .child(
                div()
                  .flex_1()
                  .min_w_0()
                  .truncate()
                  .when(!on, |d| d.text_color(p.muted_fg))
                  .child(rich::text(d.name.clone())),
              )
              .on_click(
                cx.listener(move |this, _, _, cx| this.toggle_works(vec![slug.clone()], !on, cx)),
              )
          })),
      )
      .into_any_element()
  }

  fn main_view(&self, plan: &Plan, window: &Window, cx: &mut Context<Self>) -> AnyElement {
    let p = pal(cx);
    if let Some(e) = &self.error {
      return self.no_data(e, cx);
    }
    match self.main.route {
      Route::Home => return self.home(window, cx),
      Route::Works => return self.works_page(window, cx),
      _ => {}
    }
    if !self.main.loading && self.main.page.blocks.is_empty() {
      return div()
        .size_full()
        .flex()
        .justify_center()
        .pt(px(56.))
        .text_sm()
        .text_color(p.muted_fg)
        .child(match self.main.route.section() {
          Section::Nouns => {
            "The stem without its ending: राम, मति, राजन्. Two or more make a compound."
          }
          Section::Cheda => {
            "Each word opens with its grammar, its forms and the dictionaries on it."
          }
          Section::Chandas => "The syllables are weighed line by line.",
          _ => "",
        })
        .into_any_element();
    }
    h_flex()
      .size_full()
      .items_start()
      .when(plan.places, |d| d.children(self.places(cx)))
      .child(
        div()
          .flex_1()
          .min_w_0()
          .h_full()
          .child(self.blocks(Pane::Main, cx)),
      )
      .into_any_element()
  }
}

/// A light as wide as given. (An SVG keeps its shape: in a box of another one it would not start at
/// the top.)
fn glow(c: gpui_kit::Hsla, wide: f32) -> gpui_kit::Svg {
  svg()
    .path(theme::GLOW)
    .absolute()
    .top_0()
    .w(px(wide))
    .h(px(wide / 2.))
    .text_color(c)
}

pub fn tick(on: bool, p: &Palette) -> gpui_kit::Div {
  div()
    .size(px(17.))
    .flex_none()
    .rounded(px(5.))
    .border_1()
    .border_color(if on { p.primary } else { p.border })
    .when(on, |x| x.bg(p.primary))
    .flex()
    .items_center()
    .justify_center()
    .when(on, |x| {
      x.child(
        Icon::new(IconName::Check)
          .size(px(12.))
          .text_color(p.primary_fg),
      )
    })
}

impl Render for AppView {
  fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
    let p = pal(cx);
    let plan = self.plan(window);
    let light = (plan.main * 0.7).clamp(560., 1100.);
    let home = self.main.route == Route::Home && self.error.is_none();
    // the panel stands beside the page, or over it, and always over the dialog's shade
    let side = self.side_panel(&plan, cx);
    let (beside, over) = if plan.beside && self.dialog.is_empty() {
      (side, None)
    } else {
      (None, side)
    };
    // (kept free under a panel that stands beside, when the dialog lifts it out)
    let gap = (plan.beside && over.is_some()).then(|| div().w(px(plan.side)).flex_none());
    let dialog = self.dialog(&plan, window, cx);
    // without room for both, what was opened last is on top
    let under = self.top() == Pane::Dialog && !plan.share;
    let mut lifted = Vec::new();
    if let Some(d) = dialog {
      let right = if over.is_some() && plan.share {
        plan.side
      } else {
        0.
      };
      lifted.push(
        div()
          .absolute()
          .top_0()
          .left_0()
          .bottom_0()
          .right(px(right))
          .child(d)
          .into_any_element(),
      );
    }
    if let Some(s) = over {
      let s = div()
        .absolute()
        .top_0()
        .bottom_0()
        .right_0()
        .overflow_hidden()
        .child(s)
        .into_any_element();
      if under {
        lifted.insert(0, s)
      } else {
        lifted.push(s)
      }
    }
    div()
      .track_focus(&self.focus)
      .relative()
      .size_full()
      .overflow_hidden()
      .bg(p.bg)
      .text_color(p.fg)
      .font_family(theme::LATIN)
      .on_action(cx.listener(|this, _: &FocusSearch, window, cx| {
        this.search.update(cx, |s, cx| {
          s.focus(window, cx);
          let end = s.value().len();
          s.set_selected_range(0..end, cx);
        })
      }))
      .on_action(cx.listener(|this, _: &Back, window, cx| this.step_back(window, cx)))
      .on_action(cx.listener(|this, _: &Forward, window, cx| this.step_forward(window, cx)))
      .on_action(cx.listener(|this, _: &Previous, window, cx| this.turn_page(-1, window, cx)))
      .on_action(cx.listener(|this, _: &Next, window, cx| this.turn_page(1, window, cx)))
      .on_action(cx.listener(|this, _: &Close, _, cx| {
        this.close_top(cx);
      }))
      .on_action(cx.listener(|this, _: &ZoomIn, _, cx| this.set_zoom(this.config.zoom + 0.1, cx)))
      .on_action(cx.listener(|this, _: &ZoomOut, _, cx| this.set_zoom(this.config.zoom - 0.1, cx)))
      .on_action(cx.listener(|this, _: &ZoomReset, _, cx| this.set_zoom(1., cx)))
      // Esc, wherever the focus is (an input would keep it to itself)
      .capture_key_down(cx.listener(|this, e: &gpui_kit::KeyDownEvent, _, cx| {
        if e.keystroke.key == "escape"
          && !e.keystroke.modifiers.modified()
          && this.suggestions.is_empty()
          && this.close_top(cx)
        {
          cx.stop_propagation();
        }
      }))
      .on_mouse_down(
        MouseButton::Navigate(NavigationDirection::Back),
        cx.listener(|this, _, window, cx| this.step_back(window, cx)),
      )
      .on_mouse_down(
        MouseButton::Navigate(NavigationDirection::Forward),
        cx.listener(|this, _, window, cx| this.step_forward(window, cx)),
      )
      .child(
        h_flex()
          .size_full()
          .items_start()
          .child(self.rail(cx))
          .children(self.side_list(cx))
          .child(
            v_flex()
              .relative()
              .flex_1()
              .min_w_0()
              .h_full()
              // light from above, emerald and a warm lamp, as on the website
              .child(
                glow(p.primary.opacity(if p.dark { 0.2 } else { 0.17 }), light)
                  .left(px(-light * 0.25)),
              )
              .child(
                glow(p.saffron.opacity(if p.dark { 0.13 } else { 0.15 }), light)
                  .right(px(-light * 0.28)),
              )
              .when(!home, |d| {
                let indent = if plan.places {
                  PLACES * self.config.zoom
                } else {
                  0.
                };
                d.child(self.top_bar(indent, window, cx))
              })
              .children(self.tool_form(cx))
              .child(
                div()
                  .flex_1()
                  .min_h_0()
                  .w_full()
                  .child(self.main_view(&plan, window, cx)),
              ),
          )
          .children(beside)
          .children(gap),
      )
      .children(lifted)
      .children(self.update_notice(cx))
      .children(self.about_dialog(window, cx))
      .children(self.popup(cx))
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn the_window_divided() {
    // a laptop: the panel beside the page, also with a list
    let p = plan(1536., 1., true, true, false);
    assert!(p.beside && p.main >= 470., "{p:?}");
    // the works found in give way to the panel before the page does
    assert!(plan(1536., 1., false, false, true).places);
    assert!(!plan(1200., 1., false, true, true).places);
    // a narrow window: it lies over the page, and fits
    let p = plan(700., 1., true, true, false);
    assert!(!p.beside && p.side < 700. - RAIL, "{p:?}");
    for w in [480., 800., 1000., 1280., 1920., 3000.] {
      for z in [0.7, 1., 1.8] {
        let p = plan(w, z, false, true, true);
        assert!(p.dialog > 0. && p.main > 0. && p.side > 0., "{w} {z} {p:?}");
      }
    }
  }
}
