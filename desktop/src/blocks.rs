//! How each block of a page looks.

use crate::app::{AppView, deva, press, thousands, tip};
use crate::rich;
use crate::theme::{Palette, pal, work_tone};
use dict_store::markup::{self, Link};
use dict_store::page::{Block, Cell, Choice, EntryBlock, Kind, Route, Word};
use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
  AnyElement, App, Context, Div, FontWeight, Hsla, InteractiveElement as _, IntoElement,
  ListOffset, ParentElement as _, StatefulInteractiveElement as _, Styled as _, Window, div, px,
  relative,
};

fn tone_of(k: Kind, p: &Palette) -> (Hsla, &'static str) {
  match k {
    Kind::Verb => (p.primary, "क्रियापदम्"),
    Kind::Noun => (p.sky, "सुबन्तम्"),
    Kind::Avyaya => (p.amber, "अव्ययम्"),
  }
}

fn badge(t: impl Into<gpui_kit::SharedString>, c: Hsla) -> Div {
  div()
    .flex_none()
    .px_1p5()
    .rounded(px(5.))
    .text_xs()
    .line_height(relative(1.7))
    .bg(c.opacity(0.12))
    .text_color(c)
    .child(rich::text(t))
}

impl AppView {
  pub fn block(&mut self, ix: usize, cx: &mut Context<Self>) -> AnyElement {
    let p = pal(cx);
    let Some(b) = self.page.blocks.get(ix).cloned() else {
      return div().into_any_element();
    };
    let inner = match b {
      Block::Title { text, sub, tags } => v_flex()
        .pt_3()
        .gap_1()
        .child(
          div()
            .text_2xl()
            .line_height(relative(1.45))
            .font_weight(FontWeight::BOLD)
            .child(rich::text(text)),
        )
        .child(
          h_flex()
            .gap_2()
            .flex_wrap()
            .when(!sub.is_empty(), |d| {
              d.child(div().text_color(p.muted_fg).child(rich::text(sub)))
            })
            .children(tags.into_iter().map(|t| badge(t, p.primary))),
        )
        .into_any_element(),
      Block::Heading { text, hint } => h_flex()
        .pt_3()
        .gap_2()
        .items_baseline()
        .child(div().font_weight(FontWeight::BOLD).child(rich::text(text)))
        .child(
          div()
            .text_sm()
            .text_color(p.muted_fg)
            .child(rich::text(hint)),
        )
        .into_any_element(),
      Block::Note(t) => div()
        .text_sm()
        .text_color(p.muted_fg)
        .child(rich::text(t))
        .into_any_element(),
      Block::Error(t) => h_flex()
        .gap_2()
        .p_3()
        .rounded(px(8.))
        .bg(p.danger.opacity(0.08))
        .text_color(p.danger)
        .child(Icon::new(IconName::TriangleAlert).small())
        .child(rich::text(t))
        .into_any_element(),
      Block::Choices { label, items } => self.choices(label, items, &p, cx),
      Block::Links { label, items } => self.links(label, items, &p, cx),
      Block::Jump(items) => h_flex()
        .pt_1()
        .gap_1p5()
        .flex_wrap()
        .children(items.into_iter().enumerate().map(|(i, (name, n, to))| {
          press(("jump", i), &p)
            .flex()
            .gap_1p5()
            .px_2()
            .py_0p5()
            .rounded_full()
            .bg(p.card)
            .border_1()
            .border_color(p.border)
            .text_xs()
            .child(rich::text(name))
            .child(div().text_color(p.muted_fg).child(n.to_string()))
            .on_click(cx.listener(move |this, _, _, cx| {
              this.list.scroll_to(ListOffset {
                item_ix: to,
                offset_in_item: px(0.),
              });
              cx.notify();
            }))
        }))
        .into_any_element(),
      Block::Work { dict, shown, total } => {
        let tone = work_tone(&dict.kind, &p);
        let id = dict.id;
        h_flex()
          .pt_4()
          .pb_1()
          .gap_2()
          .items_center()
          .child(div().w(px(4.)).h(px(18.)).rounded_full().bg(tone))
          .child(
            press("open-work", &p)
              .px_1()
              .rounded(px(5.))
              .font_weight(FontWeight::BOLD)
              .child(rich::text(dict.name))
              .tooltip(tip("Open this work"))
              .on_click(cx.listener(move |this, _, window, cx| {
                this.go(Route::Work { dict: id, seq: 0 }, window, cx)
              })),
          )
          .child(
            div()
              .text_sm()
              .text_color(p.muted_fg)
              .child(if total > shown as i64 {
                format!("{shown} of {}", thousands(total))
              } else if total > 1 {
                total.to_string()
              } else {
                String::new()
              }),
          )
          .into_any_element()
      }
      Block::Entry(e) => self.entry(ix, *e, &p, cx),
      Block::Analysis {
        kind,
        lemma,
        root,
        detail,
        source,
        to,
        lookup,
      } => {
        let (c, name) = tone_of(kind, &p);
        h_flex()
          .gap_2()
          .px_3()
          .py_1p5()
          .rounded(px(8.))
          .bg(p.card)
          .border_1()
          .border_color(p.border)
          .child(badge(name, c))
          .child(
            press("lemma", &p)
              .flex_none()
              .px_1()
              .rounded(px(5.))
              .text_color(c)
              .font_weight(FontWeight::BOLD)
              .child(rich::text(lemma))
              .tooltip(tip("Look this up"))
              .on_click(
                cx.listener(move |this, _, window, cx| this.go(lookup.clone(), window, cx)),
              ),
          )
          .children(root.map(|r| {
            div()
              .flex_none()
              .text_sm()
              .text_color(p.muted_fg)
              .child(rich::text(format!("({r})")))
          }))
          .child(div().flex_1().min_w_0().text_sm().child(rich::text(detail)))
          .child(
            div()
              .flex_none()
              .text_xs()
              .text_color(p.muted_fg)
              .child(source),
          )
          .children(to.map(|r| {
            let t = if matches!(r, Route::Derive(_)) {
              "प्रक्रिया"
            } else {
              "रूपाणि"
            };
            press("how", &p)
              .flex_none()
              .px_2()
              .rounded(px(5.))
              .border_1()
              .border_color(p.border)
              .text_sm()
              .child(rich::text(t))
              .on_click(cx.listener(move |this, _, window, cx| this.go(r.clone(), window, cx)))
          }))
          .into_any_element()
      }
      Block::Table {
        title,
        hint,
        cols,
        rows,
      } => self.table(title, hint, cols, rows, &p, cx),
      Block::Scan {
        syllables,
        ganas,
        matras,
      } => v_flex()
        .gap_1p5()
        .p_3()
        .rounded(px(10.))
        .bg(p.card)
        .border_1()
        .border_color(p.border)
        .child(
          h_flex()
            .gap_1()
            .flex_wrap()
            .children(syllables.into_iter().map(|(t, guru)| {
              let c = if guru { p.primary } else { p.amber };
              v_flex()
                .items_center()
                .px_1p5()
                .rounded(px(6.))
                .bg(c.opacity(0.12))
                .child(deva(t).text_lg())
                .child(
                  div()
                    .text_xs()
                    .line_height(relative(1.3))
                    .text_color(c)
                    .child(rich::text(if guru { "—" } else { "⏑" })),
                )
            })),
        )
        .child(
          div()
            .text_sm()
            .text_color(p.muted_fg)
            .child(rich::text(format!("{ganas}   ·   {matras} mātrās"))),
        )
        .into_any_element(),
      Block::Step {
        n,
        code,
        rule,
        terms,
        to,
      } => {
        let last = terms.len();
        h_flex()
          .gap_3()
          .items_start()
          .py_1()
          .border_b_1()
          .border_color(p.border.opacity(0.6))
          .child(
            div()
              .w(px(24.))
              .flex_none()
              .text_xs()
              .line_height(relative(2.))
              .text_color(p.muted_fg)
              .child(n.to_string()),
          )
          .child(
            h_flex()
              .w(relative(0.42))
              .flex_none()
              .gap_1()
              .flex_wrap()
              .children(terms.into_iter().enumerate().flat_map(|(i, (t, changed))| {
                let term = deva(t).when(changed, |d| {
                  d.text_color(p.primary).font_weight(FontWeight::BOLD)
                });
                let plus = (i + 1 < last).then(|| div().text_color(p.muted_fg).child("+"));
                [Some(term), plus].into_iter().flatten()
              })),
          )
          .child(
            press("rule", &p)
              .flex_1()
              .min_w_0()
              .px_1()
              .rounded(px(5.))
              .when(to.is_none(), |d| d.cursor_default())
              .child(rich::runs(
                "rule-text",
                &markup::parse(&format!("<small>{code}</small>  {rule}")),
                &p,
                |_, _, _| {},
              ))
              .when_some(to, |d, r| {
                d.on_click(cx.listener(move |this, _, window, cx| this.go(r.clone(), window, cx)))
              }),
          )
          .into_any_element()
      }
      Block::Reading { words, share } => self.reading(words, share, &p, cx),
    };
    div()
      .id(("block", ix))
      .w_full()
      .px_5()
      .py_1()
      .when(ix == 0, |d| d.pt_3())
      .child(inner)
      .into_any_element()
  }

  fn choices(
    &self,
    label: String,
    items: Vec<Choice>,
    p: &Palette,
    cx: &mut Context<Self>,
  ) -> AnyElement {
    h_flex()
      .gap_1()
      .flex_wrap()
      .when(!label.is_empty(), |d| {
        d.child(
          div()
            .mr_1()
            .text_sm()
            .text_color(p.muted_fg)
            .child(rich::text(label)),
        )
      })
      .children(items.into_iter().enumerate().map(|(i, c)| {
        let to = c.to;
        press(("choice", i), p)
          .px_2p5()
          .py_0p5()
          .rounded(px(7.))
          .text_sm()
          .border_1()
          .border_color(if c.on { p.primary } else { p.border })
          .when(c.on, |d| {
            d.bg(p.accent)
              .text_color(p.primary)
              .font_weight(FontWeight::BOLD)
          })
          .child(rich::text(c.label))
          .on_click(cx.listener(move |this, _, window, cx| this.go(to.clone(), window, cx)))
      }))
      .into_any_element()
  }

  fn links(
    &self,
    label: String,
    items: Vec<(String, Route)>,
    p: &Palette,
    cx: &mut Context<Self>,
  ) -> AnyElement {
    h_flex()
      .gap_1p5()
      .flex_wrap()
      .when(!label.is_empty(), |d| {
        d.child(
          div()
            .text_sm()
            .text_color(p.muted_fg)
            .child(rich::text(label)),
        )
      })
      .children(items.into_iter().enumerate().map(|(i, (t, to))| {
        press(("link", i), p)
          .max_w_full()
          .px_2()
          .py_0p5()
          .rounded(px(7.))
          .bg(p.card)
          .border_1()
          .border_color(p.border)
          .text_sm()
          .text_color(p.primary)
          .child(rich::text(t))
          .on_click(cx.listener(move |this, _, window, cx| this.go(to.clone(), window, cx)))
      }))
      .into_any_element()
  }

  fn entry(&self, ix: usize, e: EntryBlock, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
    let view = cx.entity().downgrade();
    let open = move |l: &Link, window: &mut Window, cx: &mut App| match l {
      Link::Url(u) => cx.open_url(u),
      Link::Search(q) => {
        let _ = view.update(cx, |this, cx| this.go(Route::search(q.clone()), window, cx));
      }
    };
    let (id, sutra, dhatu) = (e.entry.id, e.entry.sutra_id.clone(), e.entry.dhatu_id);
    let here = match &self.route {
      Route::Sutra(s) => Some(s) == sutra.as_ref(),
      Route::Dhatu { .. } => true,
      _ => false,
    };
    let plain = {
      let senses = e
        .entry
        .senses
        .iter()
        .map(|s| markup::plain(s))
        .collect::<Vec<_>>()
        .join("\n");
      format!("{}\n{senses}", e.entry.headword)
    };
    let many = e.entry.senses.len() > 1;
    let copied = self.copied == Some(ix);
    let small = |id: &'static str, t: &'static str| {
      press(id, p)
        .px_1p5()
        .rounded(px(5.))
        .text_xs()
        .line_height(relative(1.8))
        .text_color(p.primary)
        .child(rich::text(t))
    };
    v_flex()
      .gap_1()
      .px_4()
      .py_2p5()
      .rounded(px(10.))
      .bg(p.card)
      .border_1()
      .border_color(p.border)
      .child(
        h_flex()
          .gap_2()
          .child(
            div()
              .flex_1()
              .min_w_0()
              .text_lg()
              .font_weight(FontWeight::BOLD)
              .child(rich::text(e.entry.headword.clone())),
          )
          .children(match e.match_kind {
            Some("form") => Some(badge("stem of the form", p.sky)),
            Some("fuzzy") => Some(badge("similar", p.amber)),
            Some("prefix") => Some(badge("begins so", p.violet)),
            _ => None,
          })
          .when(!here, |d| {
            d.children(sutra.map(|s| {
              small("to-sutra", "सूत्रम्").on_click(
                cx.listener(move |this, _, window, cx| {
                  this.go(Route::Sutra(s.clone()), window, cx)
                }),
              )
            }))
            .children(dhatu.map(|d| {
              small("to-dhatu", "धातुः").on_click(
                cx.listener(move |this, _, window, cx| this.go(Route::dhatu(d), window, cx)),
              )
            }))
          })
          .child(
            press("copy", p)
              .p_1()
              .rounded(px(5.))
              .child(
                Icon::new(if copied {
                  IconName::Check
                } else {
                  IconName::Copy
                })
                .xsmall()
                .text_color(if copied { p.primary } else { p.muted_fg }),
              )
              .tooltip(tip("Copy the entry"))
              .on_click(cx.listener(move |this, _, _, cx| this.copy(ix, plain.clone(), cx))),
          ),
      )
      .children(e.snippet.map(|s| {
        div()
          .text_sm()
          .px_2()
          .py_0p5()
          .rounded(px(6.))
          .bg(p.accent.opacity(0.6))
          .child(rich::runs("snippet", &rich::snippet(&s), p, |_, _, _| {}))
      }))
      .children(e.entry.senses.iter().enumerate().map(|(i, s)| {
        h_flex()
          .items_start()
          .gap_2()
          .when(many, |d| {
            d.child(
              div()
                .flex_none()
                .w(px(18.))
                .text_xs()
                .line_height(relative(2.1))
                .text_color(p.muted_fg)
                .child((i + 1).to_string()),
            )
          })
          .child(
            div()
              .flex_1()
              .min_w_0()
              .line_height(relative(1.65))
              .child(rich::runs(("sense", i), &markup::parse(s), p, open.clone())),
          )
      }))
      .when(!e.extra.is_empty(), |d| {
        d.child(
          h_flex()
            .gap_x_4()
            .gap_y_1()
            .flex_wrap()
            .children(e.extra.into_iter().map(|(k, v)| {
              h_flex()
                .max_w_full()
                .items_baseline()
                .gap_1p5()
                .child(div().flex_none().text_xs().text_color(p.muted_fg).child(k))
                .child(div().min_w_0().text_sm().child(rich::text(v)))
            })),
        )
      })
      .when(e.cut, |d| {
        d.child(
          small("whole", "The whole entry →").on_click(
            cx.listener(move |this, _, window, cx| this.go(Route::Entry(id), window, cx)),
          ),
        )
      })
      .into_any_element()
  }

  fn table(
    &self,
    title: String,
    hint: String,
    cols: Vec<String>,
    rows: Vec<(String, Vec<Cell>)>,
    p: &Palette,
    cx: &mut Context<Self>,
  ) -> AnyElement {
    let n = rows.iter().map(|r| r.1.len()).max().unwrap_or(0);
    // lists (kṛdantas, meters) have no column names; their rows' names can be long
    let label_w = if cols.len() == 3 { 0.17 } else { 0.26 };
    let mut body = v_flex()
      .rounded(px(10.))
      .bg(p.card)
      .border_1()
      .border_color(p.border)
      .overflow_hidden();
    if !cols.is_empty() {
      body = body.child(
        h_flex()
          .bg(p.muted)
          .child(div().w(relative(label_w)).flex_none())
          .children(cols.into_iter().map(|c| {
            div()
              .flex_1()
              .min_w_0()
              .px_3()
              .py_1()
              .text_sm()
              .text_color(p.muted_fg)
              .child(rich::text(c))
          })),
      );
    }
    for (r, (label, cells)) in rows.into_iter().enumerate() {
      let missing = n - cells.len();
      body = body.child(
        h_flex()
          .items_start()
          .when(r > 0, |d| {
            d.border_t_1().border_color(p.border.opacity(0.7))
          })
          .child(
            div()
              .w(relative(label_w))
              .flex_none()
              .px_3()
              .py_1p5()
              .text_sm()
              .text_color(p.muted_fg)
              .child(rich::text(label)),
          )
          .children(cells.into_iter().enumerate().map(|(c, cell)| {
            let link = cell.to.is_some();
            let t = if cell.forms.is_empty() {
              "–".to_string()
            } else {
              cell.forms.join(", ")
            };
            let d = div()
              .id(("cell", r * 16 + c))
              .flex_1()
              .min_w_0()
              .px_3()
              .py_1()
              .child(rich::text(t));
            match cell.to {
              Some(to) => {
                let hover = p.accent;
                d.cursor_pointer()
                  .hover(move |s| s.bg(hover))
                  .on_click(cx.listener(move |this, _, window, cx| this.go(to.clone(), window, cx)))
              }
              None => d.when(!link && n == 2, |d| d.text_sm().text_color(p.muted_fg)),
            }
          }))
          .children((0..missing).map(|_| div().flex_1())),
      );
    }
    v_flex()
      .pt_1()
      .gap_1()
      .when(!title.is_empty() || !hint.is_empty(), |d| {
        d.child(
          h_flex()
            .gap_2()
            .items_baseline()
            .child(
              div()
                .font_weight(FontWeight::BOLD)
                .text_color(p.primary)
                .child(rich::text(title)),
            )
            .child(
              div()
                .text_xs()
                .text_color(p.muted_fg)
                .child(rich::text(hint)),
            ),
        )
      })
      .child(body)
      .into_any_element()
  }

  fn reading(
    &self,
    words: Vec<Word>,
    share: Option<f32>,
    p: &Palette,
    cx: &mut Context<Self>,
  ) -> AnyElement {
    h_flex()
      .items_start()
      .gap_2()
      .flex_wrap()
      .children(words.into_iter().enumerate().map(|(i, w)| {
        let c = match w.kind {
          Some(k) => tone_of(k, p).0,
          None if w.known => p.violet,
          None => p.muted_fg,
        };
        let to = w.to;
        press(("word", i), p)
          .max_w(px(260.))
          .px_3()
          .py_1p5()
          .rounded(px(9.))
          .bg(p.card)
          .border_1()
          .border_color(c.opacity(0.35))
          .child(
            div()
              .text_lg()
              .line_height(relative(1.5))
              .text_color(c)
              .font_weight(FontWeight::BOLD)
              .child(rich::text(w.text.clone())),
          )
          .when(w.lemma != w.text, |d| {
            d.child(div().text_sm().child(rich::text(w.lemma)))
          })
          .when(!w.detail.is_empty(), |d| {
            let more = if w.others > 0 {
              format!("  +{}", w.others)
            } else {
              String::new()
            };
            d.child(
              div()
                .text_xs()
                .line_height(relative(1.6))
                .text_color(p.muted_fg)
                .child(rich::text(format!("{}{more}", w.detail))),
            )
          })
          .when(!w.known, |d| {
            d.child(div().text_xs().text_color(p.danger).child("not known"))
          })
          .on_click(cx.listener(move |this, _, window, cx| this.go(to.clone(), window, cx)))
      }))
      .children(share.map(|s| {
        div()
          .pt_2()
          .text_sm()
          .text_color(p.muted_fg)
          .child(format!("{:.0}%", s * 100.))
      }))
      .into_any_element()
  }
}
