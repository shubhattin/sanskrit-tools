//! How each block of a page looks. The same blocks make a page, the panel and the dialog: `At` says
//! which, and how much room there is.

use crate::app::{AppView, Pane, PopupKind, act_icon};
use crate::layers::COLUMN;
use crate::rich::{self, Touch};
use crate::screens::columns;
use crate::theme::{Palette, pal, shadow, work_tone};
use crate::ui::*;
use dict_store::cards::{Card, Line, Source};
use dict_store::labels::Feature;
use dict_store::markup::{Go, Rich};
use dict_store::page::*;
use dict_store::terms;
use dict_store::types::Dictionary;
use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
  AnyElement, App, ClickEvent, Context, Div, ElementId, FontWeight, Hsla, InteractiveElement as _,
  IntoElement, ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _,
  Window, div, linear_color_stop, linear_gradient, px, relative,
};

type Cx<'a> = Context<'a, AppView>;

/// Where a block is drawn.
#[derive(Clone, Copy)]
struct At {
  pane: Pane,
  ix: usize,
  room: f32,
  zoom: f32,
  p: Palette,
}

/// An entry longer than this (bytes of its text) starts folded.
const FOLD: usize = 900;

fn tone_of(k: Kind, p: &Palette) -> (Hsla, &'static str) {
  match k {
    Kind::Verb => (p.primary, "Verb"),
    Kind::Noun => (p.sky, "Noun"),
    Kind::Avyaya => (p.saffron, "Indeclinable"),
  }
}

/// A term of grammar that explains itself; plain text when the glossary lacks it.
fn term(id: impl Into<ElementId>, t: &str, at: At, cx: &mut Cx) -> AnyElement {
  term_as(id, t, t, at, cx)
}

fn term_as(id: impl Into<ElementId>, t: &str, shown: &str, at: At, cx: &mut Cx) -> AnyElement {
  let text = rich::text(shown.to_string());
  if terms::lookup(t).is_none() {
    return div().child(text).into_any_element();
  }
  let (p, t) = (at.p, t.to_string());
  div()
    .id(id)
    .cursor_pointer()
    .flex_none()
    .border_b_1()
    .border_dashed()
    .border_color(p.primary.opacity(0.35))
    .hover(move |s| s.text_color(p.primary).border_color(p.primary))
    .child(text)
    .on_click(cx.listener(move |this, e: &ClickEvent, _, cx| {
      cx.stop_propagation();
      this.explain(&t, e.position(), cx)
    }))
    .into_any_element()
}

/// What pressing a choice does: the page is made again with it.
fn pick(
  at: At,
  to: &Route,
  cx: &mut Cx,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static + use<> {
  let (view, to) = (cx.entity().downgrade(), to.clone());
  move |_, window, cx| {
    let _ = view.update(cx, |this, cx| this.choose(at.pane, to.clone(), window, cx));
  }
}

/// What pressing a link does.
fn link(
  at: At,
  to: Route,
  cx: &mut Cx,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static + use<> {
  let view = cx.entity().downgrade();
  move |_, window, cx| {
    cx.stop_propagation();
    let _ = view.update(cx, |this, cx| this.follow(at.pane, to.clone(), window, cx));
  }
}

fn small(t: impl Into<SharedString>, p: &Palette) -> Div {
  div()
    .text_size(px(12.5))
    .text_color(p.muted_fg)
    .child(rich::text(t))
}

impl AppView {
  pub fn block(&mut self, pane: Pane, ix: usize, window: &mut Window, cx: &mut Cx) -> AnyElement {
    let Some(page) = self.view(pane).map(|v| v.page.clone()) else {
      return div().into_any_element();
    };
    let Some(b) = page.blocks.get(ix) else {
      return div().into_any_element();
    };
    let at = At {
      pane,
      ix,
      room: self.room(pane, window),
      zoom: self.config.zoom,
      p: pal(cx),
    };
    let p = at.p;
    // (space above, below)
    let (above, below) = match b {
      Block::Work { .. } => (14., 0.),
      Block::Entry(_) | Block::Step { .. } => (0., 0.),
      Block::Heading { .. } => (14., 4.),
      Block::Title { .. } | Block::Hero(_) => (8., 4.),
      _ => (5., 5.),
    };
    let inner = match b {
      Block::Hero(h) => self.hero(h, at, cx),
      Block::Title { text, sub, tags } => v_flex()
        .gap_0p5()
        .child(
          div()
            .text_size(px(if pane == Pane::Main { 30. } else { 25. } * at.zoom))
            .line_height(relative(1.45))
            .font_weight(FontWeight::BOLD)
            .child(rich::text(text.clone())),
        )
        .when(!sub.is_empty() || !tags.is_empty(), |d| {
          d.child(
            h_flex()
              .gap_2()
              .flex_wrap()
              .when(!sub.is_empty(), |d| {
                d.child(
                  div()
                    .max_w_full()
                    .text_sm()
                    .line_height(relative(1.6))
                    .text_color(p.muted_fg)
                    .child(rich::text(sub.clone())),
                )
              })
              .children(tags.iter().map(|t| badge(t.clone(), p.primary))),
          )
        })
        .into_any_element(),
      Block::Heading { text, hint } => h_flex()
        .gap_2()
        .items_baseline()
        .text_lg()
        .font_weight(FontWeight::BOLD)
        .child(term("heading", text, at, cx))
        .child(small(hint.clone(), &p).font_weight(FontWeight::NORMAL))
        .into_any_element(),
      Block::Note(t) => div()
        .text_sm()
        .line_height(relative(1.65))
        .text_color(p.muted_fg)
        .child(rich::text(t.clone()))
        .into_any_element(),
      Block::Text { label, text } => v_flex()
        .gap_0p5()
        .child(small(label.clone(), &p).font_weight(FontWeight::MEDIUM))
        .child(
          div()
            .text_sm()
            .line_height(relative(1.7))
            .child(self.rich(text, 0, at, cx)),
        )
        .into_any_element(),
      Block::Error(t) => h_flex()
        .gap_2()
        .p_3()
        .rounded(px(10.))
        .bg(p.danger.opacity(0.08))
        .text_sm()
        .text_color(p.danger)
        .child(Icon::new(IconName::TriangleAlert).small())
        .child(div().flex_1().min_w_0().child(rich::text(t.clone())))
        .into_any_element(),
      Block::Choices {
        label,
        style,
        items,
      } => self.choices(label, *style, items, at, cx),
      Block::Fold {
        label,
        chosen,
        groups,
      } => self.fold(label, chosen, groups, at, cx),
      Block::Links { label, items } => h_flex()
        .gap_1p5()
        .flex_wrap()
        .when(!label.is_empty(), |d| {
          d.child(small(label.clone(), &p).mr_0p5())
        })
        .children(items.iter().enumerate().map(|(i, (t, to))| {
          chip(("link", i), false, &p)
            .max_w_full()
            .text_color(p.primary)
            .child(rich::text(t.clone()))
            .on_click(link(at, to.clone(), cx))
        }))
        .into_any_element(),
      Block::Actions(all) => h_flex()
        .gap_1()
        .flex_wrap()
        .ml(px(-6.))
        .children(all.iter().enumerate().map(|(i, (a, t, to))| {
          action(("act", i), act_icon(*a), t, &p).on_click(link(at, to.clone(), cx))
        }))
        .into_any_element(),
      Block::Work { dict, shown, total } => self.work_head(dict, *shown, *total, at, cx),
      Block::Entry(e) => self.entry(e, at, cx),
      Block::Grammar(c) => self.grammar(c, at, cx),
      Block::Parts { word, parts } => surface(&p)
        .px_4()
        .py_3()
        .child(
          h_flex()
            .gap_1p5()
            .child(
              Icon::new(IconName::UnfoldHorizontal)
                .xsmall()
                .text_color(p.iris),
            )
            .child(small(format!("{word} joins these words"), &p)),
        )
        .child(
          h_flex()
            .mt_1()
            .gap_2()
            .flex_wrap()
            .children(parts.iter().enumerate().flat_map(|(i, w)| {
              let plus =
                (i > 0).then(|| div().text_color(p.muted_fg).child("+").into_any_element());
              let word = self.word_link(("part", i), w, at, cx).text_lg();
              plus.into_iter().chain([word.into_any_element()])
            })),
        )
        .into_any_element(),
      Block::Features(f) => self.features(f, at, cx),
      Block::Table(t) => self.table(t, 0, false, at, cx),
      Block::Grid(g) => self.grid(g, at, cx),
      Block::List { title, items } => self.derived(title, items, at, cx),
      Block::Scan {
        syllables,
        ganas,
        matras,
      } => self.scan(syllables, ganas, *matras, at),
      Block::Optional(rules) => v_flex()
        .gap_1p5()
        .p_3()
        .rounded(px(10.))
        .border_1()
        .border_color(p.saffron.opacity(0.3))
        .bg(p.saffron.opacity(0.06))
        .child(small("The optional rules behind this form", &p).text_color(p.fg))
        .child(
          h_flex()
            .gap_x_3()
            .gap_y_1()
            .flex_wrap()
            .children(rules.iter().enumerate().map(|(i, (code, to, applied))| {
              h_flex()
                .gap_1p5()
                .child(self.code(("optional", i), code, to.clone(), at, cx))
                .child(small(if *applied { "applied" } else { "not applied" }, &p))
            })),
        )
        .into_any_element(),
      Block::Step {
        code,
        rule,
        terms,
        to,
        last,
      } => self.step(code, rule, terms, to, *last, at, cx),
      Block::Reading { words, share } => self.reading(words, *share, at, cx),
      Block::Shiva {
        n,
        sutra,
        marker,
        texts,
      } => surface(&p)
        .px_4()
        .py_2p5()
        .child(
          h_flex()
            .gap_3()
            .child(
              small(dict_store::labels::deva_num(n), &p)
                .w(px(20.))
                .text_center(),
            )
            .child(
              h_flex()
                .flex_1()
                .text_size(px(22. * at.zoom))
                .font_weight(FontWeight::BOLD)
                .child(deva(sutra.clone()))
                .child(deva(marker.clone()).text_color(p.saffron)),
            )
            .children(texts.iter().enumerate().map(|(i, (l, _))| {
              let open = self.is_open(at, i);
              chip(("explain", i), open, &p)
                .child(rich::text(l.clone()))
                .on_click(
                  cx.listener(move |this, _, _, cx| this.toggle_fold(at.pane, at.ix, i, cx)),
                )
            })),
        )
        .children(
          texts
            .iter()
            .enumerate()
            .filter(|(i, _)| self.is_open(at, *i))
            .map(|(i, (_, t))| {
              div()
                .mt_2()
                .pt_2()
                .border_t_1()
                .border_color(p.border)
                .text_sm()
                .line_height(relative(1.8))
                .child(self.rich(t, i, at, cx))
            }),
        )
        .into_any_element(),
      Block::Pratyaharas(all) => {
        let n = columns(at.room, 250. * at.zoom, 3);
        let w = ((at.room - 10. * (n as f32 - 1.)) / n as f32).floor();
        h_flex()
          .items_stretch()
          .flex_wrap()
          .gap(px(10.))
          .children(all.iter().enumerate().map(|(i, x)| {
            surface(&p)
              .w(px(w))
              .p_3()
              .flex()
              .flex_col()
              .gap_1()
              .child(
                deva(x.name.clone())
                  .text_size(px(21. * at.zoom))
                  .line_height(relative(1.45))
                  .font_weight(FontWeight::BOLD),
              )
              .child(
                div()
                  .flex_1()
                  .text_sm()
                  .line_height(relative(1.6))
                  .child(rich::text(x.sounds.clone())),
              )
              .child(
                div()
                  .pt_1p5()
                  .border_t_1()
                  .border_color(p.border)
                  .text_size(px(13.))
                  .child(match &x.to {
                    Some(to) => press(("pratyahara", i), &p)
                      .rounded(px(5.))
                      .px_1()
                      .text_color(p.primary)
                      .child(rich::text(format!("{} {}", x.sutra, x.number)))
                      .on_click(link(at, to.clone(), cx))
                      .into_any_element(),
                    None => small(format!("{} {}", x.sutra, x.number), &p).into_any_element(),
                  }),
              )
          }))
          .into_any_element()
      }
    };
    let last = ix + 1 == page.blocks.len();
    div()
      .id(("block", ix))
      .w_full()
      .px(px(match pane {
        Pane::Main => 20.,
        Pane::Side => 18.,
        Pane::Dialog => 24.,
      }))
      .pt(px(if ix == 0 { above + 8. } else { above }))
      .pb(px(if last { 40. } else { below }))
      .child(
        div()
          .w_full()
          .when(pane == Pane::Main, |d| {
            d.max_w(px(COLUMN * at.zoom - 40.)).mx_auto()
          })
          .child(inner),
      )
      .into_any_element()
  }

  fn is_open(&self, at: At, part: usize) -> bool {
    self
      .view(at.pane)
      .is_some_and(|v| v.open.contains(&(at.ix, part)))
  }

  /// A fragment whose words can be pressed. `part` tells it from the block's others.
  fn rich(&self, r: &Rich, part: usize, at: At, cx: &mut Cx) -> AnyElement {
    let (view, view2) = (cx.entity().downgrade(), cx.entity().downgrade());
    let here = (at.pane, at.ix, part);
    let pointed = self
      .pointed
      .filter(|x| (x.0, x.1, x.2) == here)
      .map(|x| x.3);
    let text = rich::rich(
      ("rich", part),
      r,
      &at.p,
      Touch {
        press: move |go: &Go, window: &mut Window, cx: &mut App| {
          let _ = view.update(cx, |this, cx| this.press_spot(at.pane, go, window, cx));
        },
        point: move |spot, _: &mut Window, cx: &mut App| {
          let _ = view2.update(cx, |this, cx| this.point_at(here, spot, cx));
        },
        at: pointed,
      },
    );
    div()
      .id(("rich-box", part))
      .child(text)
      // (the text itself does not say when the pointer leaves it)
      .on_hover(cx.listener(move |this, on: &bool, _, cx| {
        if !on {
          this.point_at(here, None, cx)
        }
      }))
      .into_any_element()
  }

  /// A word that opens where it stands.
  fn word_link(
    &self,
    id: impl Into<ElementId>,
    w: &str,
    at: At,
    cx: &mut Cx,
  ) -> gpui_kit::Stateful<Div> {
    press(id, &at.p)
      .flex_none()
      .px_1()
      .mx(px(-4.))
      .rounded(px(5.))
      .font_weight(FontWeight::BOLD)
      .text_color(at.p.primary)
      .child(rich::text(w.to_string()))
      .on_click(link(at, Route::word(w), cx))
  }

  // ---- heads and choices ----

  fn hero(&self, h: &Hero, at: At, cx: &mut Cx) -> AnyElement {
    let p = at.p;
    let turn = |id: &'static str, to: &Option<(String, Route)>, right: bool, cx: &mut Cx| {
      let Some((n, to)) = to.clone() else {
        return div().w(px(74.)).into_any_element();
      };
      let icon = Icon::new(if right {
        IconName::ArrowRight
      } else {
        IconName::ArrowLeft
      })
      .xsmall();
      press(id, &p)
        .flex()
        .items_center()
        .gap_1()
        .px_2()
        .py_1()
        .rounded_full()
        .text_size(px(12.5))
        .text_color(p.muted_fg)
        .map(|d| {
          if right {
            d.child(n).child(icon)
          } else {
            d.child(icon).child(n)
          }
        })
        .tooltip(tip(if right {
          "The next (Alt ↓)"
        } else {
          "The one before (Alt ↑)"
        }))
        .on_click(
          cx.listener(move |this, _, window, cx| this.turn(at.pane, to.clone(), window, cx)),
        )
        .into_any_element()
    };
    // a sūtra stands in the middle, between its neighbours; a root has its facts at the side
    let middle = h.prev.is_some() || h.next.is_some();
    let number = badge(h.number.clone(), p.primary).rounded_full().px_2p5();
    let big = if at.pane == Pane::Main { 36. } else { 26. };
    let title = div()
      .text_size(px(big * at.zoom))
      .line_height(relative(1.5))
      .font_weight(FontWeight::BOLD)
      .child(rich::text(h.title.clone()));
    let facts = h
      .facts
      .iter()
      .enumerate()
      .map(|(i, (what, value))| {
        h_flex()
          .flex_none()
          .gap_1p5()
          .px_2()
          .py(px(2.))
          .rounded(px(8.))
          .border_1()
          .border_color(p.border)
          .bg(p.card.opacity(0.7))
          .text_size(px(13.))
          .child(div().text_size(px(12.)).text_color(p.muted_fg).child(term(
            ("what", i),
            what,
            at,
            cx,
          )))
          .child(term(("fact", i), value, at, cx))
      })
      .collect::<Vec<_>>();
    div()
      .rounded(px(18.))
      .border_1()
      .border_color(p.border)
      .shadow(shadow(1, &p))
      .overflow_hidden()
      .bg(p.card)
      .child(
        v_flex()
          .p_4()
          .gap_2()
          .rounded(px(17.))
          .bg(linear_gradient(
            115.,
            linear_color_stop(p.primary.opacity(if p.dark { 0.16 } else { 0.12 }), 0.),
            linear_color_stop(p.iris.opacity(if p.dark { 0.12 } else { 0.07 }), 1.),
          ))
          .map(|d| {
            if middle {
              d.items_center()
                .child(
                  h_flex()
                    .w_full()
                    .justify_between()
                    .child(turn("before", &h.prev, false, cx))
                    .child(number)
                    .child(turn("after", &h.next, true, cx)),
                )
                .child(title.text_center())
                .child(
                  h_flex()
                    .gap_1p5()
                    .flex_wrap()
                    .justify_center()
                    .children(facts),
                )
            } else {
              d.child(h_flex().child(number))
                .child(
                  h_flex()
                    .items_baseline()
                    .flex_wrap()
                    .gap_x_3()
                    .child(title)
                    .child(
                      div()
                        .text_lg()
                        .text_color(p.muted_fg)
                        .child(rich::text(h.sub.clone())),
                    ),
                )
                .children(h.notes.iter().map(|n| {
                  div()
                    .text_sm()
                    .line_height(relative(1.6))
                    .child(rich::text(n.clone()))
                }))
                .child(h_flex().gap_1p5().flex_wrap().children(facts))
            }
          }),
      )
      .into_any_element()
  }

  fn choices(
    &self,
    label: &str,
    style: Style,
    items: &[Choice],
    at: At,
    cx: &mut Cx,
  ) -> AnyElement {
    let p = at.p;
    let row = h_flex().max_w_full().flex_wrap();
    let hint = |c: &Choice| {
      (!c.hint.is_empty()).then(|| {
        div()
          .text_size(px(11.5))
          .font_weight(FontWeight::NORMAL)
          .text_color(p.muted_fg)
          .child(rich::text(c.hint.clone()))
      })
    };
    let row = match style {
      Style::Chips => row
        .gap_1p5()
        .children(items.iter().enumerate().map(|(i, c)| {
          chip(("choice", i), c.on, &p)
            .max_w_full()
            .child(rich::text(c.label.clone()))
            .children(hint(c))
            .on_click(pick(at, &c.to, cx))
        })),
      _ => row
        .p(px(3.))
        .gap(px(2.))
        .rounded(px(10.))
        .bg(p.muted)
        .children(items.iter().enumerate().map(|(i, c)| {
          div()
            .id(("choice", i))
            .cursor_pointer()
            .flex()
            .items_center()
            .gap_1p5()
            .px_2p5()
            .py(px(if style == Style::Tabs { 4. } else { 2.5 }))
            .rounded(px(7.))
            .text_size(px(13.5))
            .line_height(relative(1.5))
            .map(|d| {
              if c.on {
                d.bg(p.card)
                  .font_weight(FontWeight::SEMIBOLD)
                  .text_color(if style == Style::Tabs {
                    p.fg
                  } else {
                    p.primary
                  })
                  .shadow(shadow(1, &p))
              } else {
                let c = p.fg;
                d.text_color(p.muted_fg).hover(move |s| s.text_color(c))
              }
            })
            .child(rich::text(c.label.clone()))
            .children(hint(c))
            .on_click(pick(at, &c.to, cx))
        })),
    };
    h_flex()
      .gap_2()
      .flex_wrap()
      .when(!label.is_empty(), |d| {
        d.child(div().text_size(px(12.5)).text_color(p.muted_fg).child(term(
          "choices-of",
          label,
          at,
          cx,
        )))
      })
      .child(row)
      // what the chosen one is
      .when(style == Style::Segment && !label.is_empty(), |d| {
        d.children(items.iter().find(|c| c.on).and_then(|c| {
          terms::lookup(&c.label)?;
          let t = c.label.clone();
          Some(
            icon_button("chosen-is", IconName::Info, &p)
              .tooltip(tip("What this is"))
              .on_click(
                cx.listener(move |this, e: &ClickEvent, _, cx| this.explain(&t, e.position(), cx)),
              ),
          )
        }))
      })
      .into_any_element()
  }

  fn fold(
    &self,
    label: &str,
    chosen: &str,
    groups: &[(String, Vec<Choice>)],
    at: At,
    cx: &mut Cx,
  ) -> AnyElement {
    let p = at.p;
    let open = self.is_open(at, 0);
    v_flex()
      .gap_2()
      .child(
        h_flex().child(
          press("fold", &p)
            .flex()
            .items_center()
            .gap_1p5()
            .ml(px(-6.))
            .px_1p5()
            .py_0p5()
            .rounded(px(6.))
            .text_size(px(13.))
            .text_color(p.muted_fg)
            .child(
              Icon::new(if open {
                IconName::ChevronDown
              } else {
                IconName::ChevronRight
              })
              .xsmall(),
            )
            .child(rich::text(label.to_string()))
            .when(!chosen.is_empty(), |d| {
              d.child(
                div()
                  .text_color(p.primary)
                  .font_weight(FontWeight::SEMIBOLD)
                  .child(rich::text(chosen.to_string())),
              )
            })
            .on_click(cx.listener(move |this, _, _, cx| this.toggle_fold(at.pane, at.ix, 0, cx))),
        ),
      )
      .when(open, |d| {
        d.child(
          v_flex()
            .gap_2p5()
            .p_3()
            .rounded(px(12.))
            .border_1()
            .border_color(p.border)
            .bg(p.card)
            .children(groups.iter().enumerate().map(|(g, (name, items))| {
              v_flex()
                .id(("group", g))
                .gap_1p5()
                .when(!name.is_empty(), |d| {
                  d.child(
                    h_flex()
                      .text_size(px(12.5))
                      .text_color(p.muted_fg)
                      .child(term("group-name", name, at, cx)),
                  )
                })
                .child(self.choices("", Style::Chips, items, at, cx))
            })),
        )
      })
      .into_any_element()
  }

  fn features(&self, all: &[Feature], at: At, cx: &mut Cx) -> AnyElement {
    let p = at.p;
    h_flex()
      .items_stretch()
      .gap_1p5()
      .flex_wrap()
      .children(all.iter().enumerate().map(|(i, f)| {
        let c = if i == 0 { p.primary } else { p.muted_fg };
        v_flex()
          .flex_1()
          .min_w(px(112. * at.zoom))
          .px_2p5()
          .py_1p5()
          .rounded(px(10.))
          .border_1()
          .border_color(c.opacity(0.22))
          .bg(if i == 0 {
            c.opacity(0.09)
          } else {
            p.muted.opacity(0.6)
          })
          .child(
            h_flex()
              .text_size(px(13.5))
              .font_weight(FontWeight::SEMIBOLD)
              .child(term_as(("feature", i), f.term, f.sa, at, cx)),
          )
          .child(small(f.en, &p).line_height(relative(1.45)))
      }))
      .into_any_element()
  }

  // ---- dictionaries ----

  fn work_head(&self, d: &Dictionary, shown: usize, total: i64, at: At, cx: &mut Cx) -> AnyElement {
    let p = at.p;
    let tone = work_tone(&d.kind, &p);
    let id = d.id;
    h_flex()
      .gap_2()
      .px_4()
      .py_2()
      .rounded_t(px(12.))
      .bg(p.card)
      .border_1()
      .border_color(p.border)
      .child(badge(d.short_name.clone(), tone))
      .child(
        press("open-work", &p)
          .min_w_0()
          .truncate()
          .px_1()
          .rounded(px(5.))
          .text_size(px(13.))
          .font_weight(FontWeight::MEDIUM)
          .text_color(p.muted_fg)
          .child(rich::text(d.name.clone()))
          .tooltip(tip("Open this work"))
          .on_click(cx.listener(move |this, _, window, cx| {
            this.go(Route::Work { dict: id, seq: 0 }, window, cx)
          })),
      )
      .child(div().flex_1())
      .when(total > 1 || total > shown as i64, |x| {
        x.child(small(
          if total > shown as i64 {
            format!("{shown} of {}", thousands(total))
          } else {
            format!("{total} entries")
          },
          &p,
        ))
      })
      .into_any_element()
  }

  fn entry(&self, e: &EntryBlock, at: At, cx: &mut Cx) -> AnyElement {
    let p = at.p;
    let id = e.id;
    let whole: usize = e.senses.iter().map(|s| s.text.len()).sum();
    let long = e.fold && whole > FOLD;
    let open = !long || self.is_open(at, 0);
    let many = e.senses.len() > 1;
    let plain = {
      let senses: Vec<&str> = e.senses.iter().map(|s| s.text.as_str()).collect();
      format!("{}\n{}", e.headword, senses.join("\n"))
    };
    let copied = self.copied == Some((at.pane, at.ix));
    let mut left = if open { usize::MAX } else { FOLD };
    let mut senses = Vec::new();
    for (i, s) in e.senses.iter().enumerate() {
      if left == 0 {
        break;
      }
      let text = if s.text.len() > left {
        let cut = s.start(left);
        left = 0;
        self.rich(&cut, i, at, cx)
      } else {
        left -= s.text.len();
        self.rich(s, i, at, cx)
      };
      senses.push(
        h_flex()
          .items_start()
          .gap_2p5()
          .when(many, |d| {
            d.child(
              div()
                .flex_none()
                .min_w(px(15.))
                .text_size(px(11.5))
                .line_height(relative(2.15))
                .text_color(p.muted_fg)
                .child(format!("{}.", i + 1)),
            )
          })
          .child(div().flex_1().min_w_0().child(text)),
      );
    }
    let (kind, kind_tip) = match e.match_kind {
      Some("form") => (
        Some(("inflected", p.sky)),
        "Found through an inflected form",
      ),
      Some("fuzzy") => (
        Some(("similar", p.amber)),
        "A headword spelled much like it",
      ),
      Some("prefix") => (Some(("starts with", p.iris)), "The headword starts with it"),
      _ => (None, ""),
    };
    let shows_head = !e.headword.is_empty();
    v_flex()
      .group("entry")
      .gap_1()
      .px_4()
      .pt_3()
      .pb_3p5()
      .bg(p.card)
      .border_x_1()
      .border_b_1()
      .border_color(p.border)
      .when(e.last, |d| d.rounded_b(px(12.)))
      .when(shows_head, |d| {
        d.child(
          h_flex()
            .gap_2()
            .child(
              press("headword", &p)
                .min_w_0()
                .mx(px(-4.))
                .px_1()
                .rounded(px(6.))
                .text_size(px(20. * at.zoom))
                .line_height(relative(1.5))
                .font_weight(FontWeight::BOLD)
                .child(rich::text(e.headword.clone()))
                .when(at.pane == Pane::Main, |d| {
                  d.tooltip(tip("Open the entry here"))
                    .on_click(link(at, Route::Entry(id), cx))
                }),
            )
            .children(kind.map(|(t, c)| {
              h_flex()
                .id("match")
                .gap_1p5()
                .child(dot(c))
                .child(small(t, &p))
                .tooltip(tip(kind_tip))
            }))
            .child(div().flex_1())
            .child(
              icon_button(
                "copy",
                if copied {
                  IconName::Check
                } else {
                  IconName::Copy
                },
                &p,
              )
              .when(!copied, |d| {
                d.opacity(0.).group_hover("entry", |s| s.opacity(1.))
              })
              .tooltip(tip("Copy the entry"))
              .on_click(
                cx.listener(move |this, _, _, cx| this.copy((at.pane, at.ix), plain.clone(), cx)),
              ),
            ),
        )
      })
      .children(e.snippet.as_ref().map(|s| {
        div()
          .text_sm()
          .px_2()
          .py_1()
          .rounded(px(7.))
          .bg(p.primary.opacity(0.07))
          .text_color(p.muted_fg)
          .child(self.rich(s, 9000, at, cx))
      }))
      .child(
        v_flex()
          .relative()
          .gap_1p5()
          .text_size(px(14.5 * at.zoom))
          .line_height(relative(1.7))
          .children(senses)
          .when(!open, |d| {
            d.child(
              div()
                .absolute()
                .bottom_0()
                .left_0()
                .right_0()
                .h(px(38.))
                .bg(linear_gradient(
                  180.,
                  linear_color_stop(p.card.opacity(0.), 0.),
                  linear_color_stop(p.card, 1.),
                )),
            )
          }),
      )
      .when(long, |d| {
        d.child(
          h_flex().child(
            action(
              "more",
              if open {
                IconName::ChevronUp
              } else {
                IconName::ChevronDown
              },
              if open { "Show less" } else { "Show more" },
              &p,
            )
            .ml(px(-6.))
            .on_click(cx.listener(move |this, _, _, cx| this.toggle_fold(at.pane, at.ix, 0, cx))),
          ),
        )
      })
      .when(!e.extra.is_empty() && open, |d| {
        d.child(
          v_flex()
            .pt_1()
            .gap_1()
            .children(e.extra.iter().enumerate().map(|(i, (k, v))| {
              h_flex()
                .items_start()
                .gap_2()
                .child(
                  small(k.clone(), &p)
                    .flex_none()
                    .min_w(px(84. * at.zoom))
                    .line_height(relative(1.75)),
                )
                .child(
                  div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(13.5))
                    .line_height(relative(1.6))
                    .child(self.rich(v, 10_000 + i, at, cx)),
                )
            })),
        )
      })
      .when(e.sutra.is_some() || e.dhatu.is_some(), |d| {
        d.child(
          h_flex()
            .pt_1()
            .gap_1p5()
            .children(e.sutra.clone().map(|s| {
              chip("to-sutra", false, &p)
                .text_color(p.muted_fg)
                .child(Icon::new(IconName::ScrollText).xsmall())
                .child(format!("Sūtra {s}"))
                .on_click(link(at, Route::sutra(s), cx))
            }))
            .children(e.dhatu.map(|x| {
              chip("to-dhatu", false, &p)
                .text_color(p.muted_fg)
                .child(Icon::new(IconName::Sprout).xsmall())
                .child("The root and its forms")
                .on_click(link(at, Route::dhatu(x), cx))
            })),
        )
      })
      .into_any_element()
  }

  // ---- the grammar card ----

  fn grammar(&self, c: &Card, at: At, cx: &mut Cx) -> AnyElement {
    let p = at.p;
    let open = self.is_open(at, 0);
    let n = if open { c.words.len() } else { c.likely };
    let hidden = c.words.len() - c.likely;
    surface(&p)
      .px_4()
      .pt_3()
      .pb_2p5()
      .child(
        h_flex()
          .gap_1p5()
          .child(Icon::new(IconName::Sparkles).xsmall().text_color(p.iris))
          .child(small("Inflected form", &p).font_weight(FontWeight::MEDIUM))
          .children(c.form.clone().map(|f| {
            deva(f)
              .text_lg()
              .line_height(relative(1.4))
              .font_weight(FontWeight::BOLD)
          })),
      )
      .children(c.words.iter().take(n).enumerate().map(|(i, w)| {
        let (tone, what) = tone_of(w.kind, &p);
        let root = |r: &str, id: usize, cx: &mut Cx| {
          // `उद् + भू`: the root is looked up, its prefixes are text
          let bare = bare_root(r);
          let before = r
            .split(" + ")
            .take_while(|x| *x != bare)
            .collect::<Vec<_>>();
          let after = r
            .split(" + ")
            .skip(before.len() + 1)
            .map(|x| format!("+ {x}"))
            .collect::<Vec<_>>()
            .join(" ");
          h_flex()
            .flex_none()
            .gap_1p5()
            .when(!before.is_empty(), |d| {
              d.child(rich::text(format!("{} +", before.join(" + "))))
            })
            .child(self.word_link(("root", id), &bare, at, cx))
            .when(!after.is_empty(), |d| d.child(rich::text(after)))
        };
        let lemma = if w.kind == Kind::Verb {
          root(&w.lemma, i * 2, cx).text_lg().into_any_element()
        } else {
          self
            .word_link(("lemma", i), &w.lemma, at, cx)
            .text_lg()
            .line_height(relative(1.4))
            .into_any_element()
        };
        v_flex()
          .id(("card-word", i))
          .py_1p5()
          .when(i > 0, |d| {
            d.border_t_1().border_color(p.border.opacity(0.7))
          })
          .child(
            h_flex()
              .gap_2()
              .flex_wrap()
              .child(dot(tone).id("kind").tooltip(tip(what)))
              .children(w.form.clone().map(|f| {
                h_flex()
                  .gap_1()
                  .text_lg()
                  .font_weight(FontWeight::BOLD)
                  .child(rich::text(format!("{f} ←")))
              }))
              .child(lemma)
              .children(w.root.as_ref().map(|r| {
                h_flex()
                  .gap_1()
                  .text_size(px(13.))
                  .text_color(p.muted_fg)
                  .child("from")
                  .child(root(r, i * 2 + 1, cx))
                  .children(
                    w.krt
                      .as_ref()
                      .map(|k| h_flex().gap_1().child("+").child(term("krt", k, at, cx))),
                  )
              })),
          )
          .children(
            w.lines
              .iter()
              .enumerate()
              .map(|(j, l)| self.grammar_line(l, j, at, cx)),
          )
      }))
      .when(hidden > 0, |d| {
        d.child(
          h_flex().child(
            action(
              "unlikely",
              if open {
                IconName::ChevronUp
              } else {
                IconName::ChevronDown
              },
              &if open {
                "Show fewer".to_string()
              } else {
                format!("{hidden} less likely")
              },
              &p,
            )
            .ml(px(-6.))
            .text_color(p.muted_fg)
            .on_click(cx.listener(move |this, _, _, cx| this.toggle_fold(at.pane, at.ix, 0, cx))),
          ),
        )
      })
      .into_any_element()
  }

  fn grammar_line(&self, l: &Line, j: usize, at: At, cx: &mut Cx) -> AnyElement {
    let p = at.p;
    let mut id = 0usize;
    let readings = l.readings.iter().enumerate().map(|(r, axes)| {
      let mut parts: Vec<AnyElement> = Vec::new();
      for (a, all) in axes.iter().enumerate() {
        if a > 0 {
          parts.push(div().child("·").into_any_element());
        }
        for (k, t) in all.iter().enumerate() {
          if k > 0 {
            parts.push(div().child("/").into_any_element());
          }
          id += 1;
          parts.push(term(("reading", id), t, at, cx));
        }
      }
      let more = r + 1 < l.readings.len();
      h_flex()
        .gap_1()
        .children(parts)
        .when(more, |d| d.child(";"))
    });
    let readings = readings.collect::<Vec<_>>();
    let sources = l.sources.iter().enumerate().map(|(k, s)| match s {
      Source::Vidyut { derive, forms } => {
        let menu = derive.clone();
        h_flex()
          .id(("vidyut", k))
          .gap_0p5()
          .child(
            badge("Vidyut", p.iris)
              .id("vidyut-is")
              .tooltip(tip("Forms made by Pāṇini’s rules")),
          )
          .when(!derive.is_empty(), |d| {
            d.child(
              action("derive", IconName::GitBranch, "Derivation", &p)
                .when(derive.len() > 1, |d| {
                  d.child(
                    Icon::new(IconName::ChevronDown)
                      .xsmall()
                      .text_color(p.muted_fg),
                  )
                })
                .on_click(
                  cx.listener(move |this, e: &ClickEvent, window, cx| match &menu[..] {
                    [(_, one)] => this.follow(at.pane, one.clone(), window, cx),
                    _ => this.pop(e.position(), PopupKind::Menu(at.pane, menu.clone()), cx),
                  }),
                ),
            )
          })
          .children(forms.clone().map(|f| {
            let t = if matches!(f, Route::Dhatu { .. }) {
              "Conjugate"
            } else {
              "Decline"
            };
            action("forms", IconName::Table2, t, &p).on_click(link(at, f, cx))
          }))
      }
      Source::Table {
        name,
        curated,
        part,
        to,
      } => h_flex()
        .id(("table", k))
        .gap_0p5()
        .child(badge(*name, if *curated { p.primary } else { p.muted_fg }))
        .children(part.clone().map(|t| small(t, &p).ml_1().text_size(px(11.))))
        .children(
          to.clone()
            .map(|t| action("table-of", IconName::Table2, "Table", &p).on_click(link(at, t, cx))),
        ),
    });
    let sources = sources.collect::<Vec<_>>();
    h_flex()
      .id(("line", j))
      .pl(px(15.))
      .gap_x_4()
      .gap_y_0p5()
      .flex_wrap()
      .justify_between()
      .child(
        h_flex()
          .min_w_0()
          .gap_x_1p5()
          .flex_wrap()
          .text_size(px(13.5))
          .text_color(p.muted_fg)
          .children(readings),
      )
      .child(h_flex().flex_wrap().gap_x_2().children(sources))
      .into_any_element()
  }

  // ---- tables ----

  fn grid(&self, tables: &[Table], at: At, cx: &mut Cx) -> AnyElement {
    let n = columns(at.room, 268. * at.zoom, 3).min(tables.len().max(1));
    let gap = 14.;
    let w = ((at.room - gap * (n as f32 - 1.)) / n as f32).floor();
    h_flex()
      .items_start()
      .flex_wrap()
      .gap_x(px(gap))
      .gap_y_4()
      .children(tables.iter().enumerate().map(|(i, t)| {
        div()
          .id(("grid", i))
          .w(px(w))
          .child(self.table(t, i, n > 1, at, cx))
      }))
      .into_any_element()
  }

  fn table(&self, t: &Table, ix: usize, dense: bool, at: At, cx: &mut Cx) -> AnyElement {
    let p = at.p;
    let n = t.rows.iter().map(|r| r.1.len()).max().unwrap_or(0);
    // lists (a root's stems, meters) have no column names, and longer names of rows
    let label_w = match (t.cols.len(), dense) {
      (3, true) => 0.22,
      (3, false) => 0.19,
      _ => 0.3,
    };
    let (px_cell, py_cell) = if dense { (8., 3.5) } else { (12., 5.5) };
    let size = if dense { 14. } else { 15.5 } * at.zoom;
    let mut body = v_flex()
      .rounded(px(12.))
      .bg(p.card)
      .border_1()
      .border_color(p.border)
      .shadow(shadow(1, &p))
      .overflow_hidden();
    if !t.cols.is_empty() {
      body = body.child(
        h_flex()
          .rounded_t(px(11.))
          .bg(p.primary.opacity(if p.dark { 0.1 } else { 0.06 }))
          .border_b_1()
          .border_color(p.border)
          .text_size(px(12.5))
          .font_weight(FontWeight::SEMIBOLD)
          .child(div().w(relative(label_w)).flex_none())
          .children(t.cols.iter().enumerate().map(|(i, c)| {
            div()
              .flex_1()
              .min_w_0()
              .px(px(px_cell))
              .py(px(4.5))
              .flex()
              .child(term(("col", i), c, at, cx))
          })),
      );
    }
    for (r, (label, cells)) in t.rows.iter().enumerate() {
      let missing = n - cells.len();
      body = body.child(
        h_flex()
          .items_stretch()
          .when(r > 0, |d| {
            d.border_t_1().border_color(p.border.opacity(0.65))
          })
          .child(
            div()
              .w(relative(label_w))
              .flex_none()
              .flex()
              .items_center()
              .px(px(px_cell))
              .py(px(py_cell))
              .bg(p.muted.opacity(0.45))
              .text_size(px(12.5))
              .text_color(p.muted_fg)
              .child(term(("row", r), label, at, cx)),
          )
          .children(cells.iter().enumerate().map(|(c, cell)| {
            let plain = cell.forms.iter().all(|f| f.to.is_none());
            v_flex()
              .id(("cell", r * 16 + c))
              .flex_1()
              .min_w_0()
              .justify_center()
              .items_start()
              .px(px(px_cell - 4.))
              .py(px(py_cell - 1.5))
              .text_size(px(if plain { 13.5 } else { size }))
              .line_height(relative(1.5))
              .when(cell.marked, |d| {
                d.bg(p.primary.opacity(0.13))
                  .text_color(p.primary)
                  .font_weight(FontWeight::BOLD)
              })
              .when(cell.forms.is_empty(), |d| {
                d.child(div().px_1().text_color(p.muted_fg.opacity(0.5)).child("—"))
              })
              .children(
                cell
                  .forms
                  .iter()
                  .enumerate()
                  .map(|(i, f)| self.form(("form", i), f, at, cx)),
              )
          }))
          .children((0..missing).map(|_| div().flex_1())),
      );
    }
    v_flex()
      .id(("table", ix))
      .gap_1()
      .when(!t.title.is_empty() || !t.hint.is_empty(), |d| {
        d.child(
          h_flex()
            .gap_2()
            .px_0p5()
            .items_baseline()
            .font_weight(FontWeight::BOLD)
            .child(term("title", &t.title, at, cx))
            .child(small(t.hint.clone(), &p).font_weight(FontWeight::NORMAL)),
        )
      })
      .child(body)
      .into_any_element()
  }

  /// A form that leads to how it is made.
  fn form(&self, id: impl Into<ElementId>, f: &Form, at: At, cx: &mut Cx) -> AnyElement {
    let p = at.p;
    match &f.to {
      Some(to) => {
        let (c, bg) = (p.primary, p.hover);
        div()
          .id(id)
          .cursor_pointer()
          .max_w_full()
          .px_1()
          .rounded(px(5.))
          .hover(move |s| s.bg(bg).text_color(c))
          .child(rich::text(f.text.clone()))
          .on_click(link(at, to.clone(), cx))
          .into_any_element()
      }
      None => div()
        .max_w_full()
        .px_1()
        .child(rich::text(f.text.clone()))
        .into_any_element(),
    }
  }

  fn derived(&self, title: &str, items: &[Derived], at: At, cx: &mut Cx) -> AnyElement {
    let p = at.p;
    let n = columns(at.room, 380. * at.zoom, 2);
    surface(&p)
      .overflow_hidden()
      .when(!title.is_empty(), |d| {
        d.child(
          h_flex()
            .gap_2()
            .px_4()
            .py_1p5()
            .rounded_t(px(11.))
            .bg(p.primary.opacity(if p.dark { 0.1 } else { 0.06 }))
            .border_b_1()
            .border_color(p.border)
            .text_size(px(13.5))
            .font_weight(FontWeight::SEMIBOLD)
            .child(rich::text(title.to_string()))
            .child(small(items.len().to_string(), &p).font_weight(FontWeight::NORMAL)),
        )
      })
      .child(
        h_flex()
          .items_stretch()
          .flex_wrap()
          .children(items.iter().enumerate().map(|(i, x)| {
            h_flex()
              .id(("derived", i))
              .w(relative(1. / n as f32))
              .gap_2()
              .px_4()
              .py_1p5()
              .border_b_1()
              .border_color(p.border.opacity(0.6))
              .child(
                v_flex()
                  .w(px(118. * at.zoom))
                  .flex_none()
                  .child(
                    h_flex()
                      .text_sm()
                      .font_weight(FontWeight::MEDIUM)
                      .child(term("suffix", &x.label, at, cx)),
                  )
                  .when(!x.gloss.is_empty(), |d| {
                    d.child(
                      small(x.gloss.clone(), &p)
                        .text_size(px(11.))
                        .line_height(relative(1.35)),
                    )
                  }),
              )
              .child(
                h_flex()
                  .flex_1()
                  .min_w_0()
                  .flex_wrap()
                  .gap_x_1p5()
                  .text_size(px(16. * at.zoom))
                  .children(
                    x.forms
                      .iter()
                      .enumerate()
                      .map(|(k, f)| self.form(("made", k), f, at, cx)),
                  ),
              )
              .children(x.decline.clone().map(|to| {
                icon_button("decline", IconName::Table2, &p)
                  .tooltip(tip("All its forms"))
                  .on_click(link(at, to, cx))
              }))
          })),
      )
      .into_any_element()
  }

  // ---- derivations ----

  /// The number of a rule; a sūtra's opens it.
  fn code(
    &self,
    id: impl Into<ElementId>,
    code: &str,
    to: Option<Route>,
    at: At,
    cx: &mut Cx,
  ) -> AnyElement {
    let p = at.p;
    let d = div()
      .id(id)
      .flex_none()
      .min_w(px(54.))
      .text_center()
      .px_1p5()
      .rounded(px(6.))
      .border_1()
      .text_size(px(12.))
      .line_height(relative(1.65))
      .child(if code.is_empty() {
        "—".to_string()
      } else {
        code.to_string()
      });
    match to {
      Some(to) => {
        let c = p.primary;
        d.cursor_pointer()
          .border_color(c.opacity(0.3))
          .bg(c.opacity(0.06))
          .text_color(c)
          .font_weight(FontWeight::MEDIUM)
          .hover(move |s| s.bg(c.opacity(0.16)))
          .tooltip(tip("Read the sūtra and its commentaries"))
          .on_click(link(at, to, cx))
          .into_any_element()
      }
      None => d
        .border_color(p.border)
        .text_color(p.muted_fg)
        .into_any_element(),
    }
  }

  #[allow(clippy::too_many_arguments)]
  fn step(
    &self,
    code: &str,
    rule: &str,
    terms: &[(String, bool)],
    to: &Option<Route>,
    last: bool,
    at: At,
    cx: &mut Cx,
  ) -> AnyElement {
    let p = at.p;
    let changed = terms.iter().any(|t| t.1);
    div()
      .relative()
      .pl(px(24.))
      .pb(px(if last { 4. } else { 14. }))
      // the rail: a filled mark where the rule changed the text
      .when(!last, |d| {
        d.child(
          div()
            .absolute()
            .top(px(14.))
            .bottom(px(-8.))
            .left(px(5.))
            .w(px(1.))
            .bg(p.border),
        )
      })
      .child(
        div()
          .absolute()
          .top(px(8.))
          .left_0()
          .size(px(11.))
          .rounded_full()
          .border_2()
          .border_color(if changed { p.primary } else { p.border })
          .bg(if changed { p.primary } else { p.raised }),
      )
      .child(
        h_flex()
          .flex_wrap()
          .gap_x_1p5()
          .text_size(px(17. * at.zoom))
          .line_height(relative(1.5))
          .children(terms.iter().enumerate().flat_map(|(i, (t, new))| {
            let plus = (i > 0).then(|| div().text_color(p.muted_fg.opacity(0.7)).child("+"));
            let t = deva(t.clone()).when(*new, |d| {
              d.text_color(p.primary).font_weight(FontWeight::BOLD)
            });
            plus.into_iter().chain([t])
          })),
      )
      .child(
        h_flex()
          .items_start()
          .gap_2()
          .child(self.code("rule", code, to.clone(), at, cx))
          .child(
            div()
              .flex_1()
              .min_w_0()
              .text_size(px(13.5))
              .line_height(relative(1.5))
              .text_color(p.muted_fg)
              .child(rich::text(rule.to_string())),
          ),
      )
      .into_any_element()
  }

  // ---- texts ----

  fn scan(&self, syllables: &[(String, bool)], ganas: &str, matras: i32, at: At) -> AnyElement {
    let p = at.p;
    surface(&p)
      .p_3()
      .flex()
      .flex_col()
      .gap_2()
      .child(
        h_flex()
          .gap_1()
          .flex_wrap()
          .children(syllables.iter().map(|(t, guru)| {
            let c = if *guru { p.primary } else { p.saffron };
            v_flex()
              .items_center()
              .min_w(px(30.))
              .px_1p5()
              .rounded(px(8.))
              .bg(c.opacity(0.1))
              .child(deva(t.clone()).text_lg().line_height(relative(1.5)))
              .child(
                div()
                  .mb_1()
                  .h(px(3.))
                  .w(px(if *guru { 16. } else { 6. }))
                  .rounded_full()
                  .bg(c),
              )
          })),
      )
      .child(
        h_flex()
          .gap_3()
          .child(small(ganas.to_string(), &p))
          .child(small(
            format!("{} syllables · {matras} mātrās", syllables.len()),
            &p,
          )),
      )
      .into_any_element()
  }

  fn reading(&self, words: &[Word], share: Option<f32>, at: At, cx: &mut Cx) -> AnyElement {
    let p = at.p;
    h_flex()
      .items_start()
      .gap_2()
      .flex_wrap()
      .children(words.iter().enumerate().map(|(i, w)| {
        let c = match w.kind {
          Some(k) => tone_of(k, &p).0,
          None if w.known => p.iris,
          None => p.muted_fg,
        };
        let edge = c.opacity(0.5);
        let open = matches!(
          (self.view(Pane::Side).map(|v| &v.route), &w.to),
          (Some(Route::Word(a)), Route::Word(b)) if a.text == b.text
        );
        div()
          .id(("word", i))
          .cursor_pointer()
          .min_w(px(76.))
          .max_w(px(260.))
          .px_3()
          .py_1p5()
          .rounded(px(12.))
          .bg(p.card)
          .border_1()
          .border_color(if open { p.primary } else { p.border })
          .when(!w.known, |d| d.border_dashed())
          .shadow(shadow(1, &p))
          .hover(move |s| s.border_color(edge))
          .child(
            div()
              .text_size(px(19. * at.zoom))
              .line_height(relative(1.45))
              .font_weight(FontWeight::BOLD)
              .when(!w.known, |d| d.text_color(p.muted_fg))
              .child(rich::text(w.text.clone())),
          )
          .when(!w.lemma.is_empty(), |d| {
            d.child(
              h_flex()
                .gap_1p5()
                .text_size(px(13.))
                .child(dot(c))
                .child(rich::text(w.lemma.clone())),
            )
          })
          .child(small(w.detail.clone(), &p).text_size(px(11.5)))
          .on_click(link(at, w.to.clone(), cx))
      }))
      .children(share.map(|s| small(format!("{:.0}%", s * 100.), &p).pt_2()))
      .into_any_element()
  }
}
