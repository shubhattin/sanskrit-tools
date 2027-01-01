//! What frames the page: the rail, the search bar with its suggestions, the lists at the side and
//! the boxes of the tools.

use crate::app::{AppView, Pane, PopupKind};
use crate::rich;
use crate::theme::{DEVA, pal, shadow};
use crate::ui::*;
use dict_store::page::{Route, Section};
use dict_store::{Store, labels};
use gpui_kit::assets::IconName;
use gpui_kit::component::input::{Input, Textarea};
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
  AnyElement, Context, Focusable as _, FontWeight, InteractiveElement as _, IntoElement,
  MouseButton, ParentElement as _, StatefulInteractiveElement as _, Styled as _, Window, deferred,
  div, px, relative, uniform_list,
};
use sans_dict::vidyut::prakriya::LingaId;
use std::ops::Range;

/// Widths, before the zoom.
pub const RAIL: f32 = 74.;
pub const SIDE_LIST: f32 = 264.;

impl AppView {
  fn nav(
    &self,
    icon: IconName,
    name: &'static str,
    hint: &'static str,
    to: Route,
    cx: &mut Context<Self>,
  ) -> impl IntoElement + use<> {
    let p = pal(cx);
    let on = self.main.route.section() == to.section();
    let hover = p.hover;
    v_flex()
      .id(name)
      .cursor_pointer()
      .group("nav")
      .flex_none()
      .w_full()
      .items_center()
      .gap(px(1.))
      .py_1()
      .child(
        div()
          .px_3()
          .py_1()
          .rounded_full()
          .when(on, |d| d.bg(p.primary.opacity(0.14)))
          .when(!on, |d| d.group_hover("nav", move |s| s.bg(hover)))
          .child(
            Icon::new(icon)
              .size(px(18.))
              .text_color(if on { p.primary } else { p.muted_fg }),
          ),
      )
      .child(
        deva(name)
          .text_size(px(11.5))
          .line_height(relative(1.45))
          .text_color(if on { p.fg } else { p.muted_fg })
          .when(on, |d| d.font_weight(FontWeight::BOLD)),
      )
      .tooltip(tip(hint))
      .on_click(cx.listener(move |this, _, window, cx| this.go(to.clone(), window, cx)))
  }

  pub(crate) fn rail(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
    let p = pal(cx);
    let z = self.config.zoom;
    let first_sutra = self
      .sutras
      .first()
      .map(|s| s.0.id.clone())
      .unwrap_or_else(|| "1.1.001".into());
    let first_dhatu = self.dhatus.first().map(|d| d.0.id).unwrap_or(1);
    let look = self.config.look;
    v_flex()
      .id("rail")
      .w(px(RAIL * z))
      .flex_none()
      .h_full()
      .items_center()
      .py_2()
      .bg(p.side)
      .border_r_1()
      .border_color(p.border)
      .child(
        div()
          .id("home")
          .cursor_pointer()
          .mt_1()
          .mb_2()
          .size(px(34.))
          .rounded(px(10.))
          .bg(gpui_kit::linear_gradient(
            135.,
            gpui_kit::linear_color_stop(gpui_kit::rgb(0x6366f1), 0.),
            gpui_kit::linear_color_stop(gpui_kit::rgb(0x4338ca), 1.),
          ))
          .shadow(shadow(1, &p))
          .text_color(gpui_kit::white())
          .flex()
          .items_center()
          .justify_center()
          .child(deva("अ").text_size(px(19.)).font_weight(FontWeight::BOLD))
          .tooltip(tip(crate::NAME))
          .on_click(cx.listener(|this, _, window, cx| this.go(Route::Home, window, cx))),
      )
      .child(
        v_flex()
          .id("nav")
          .flex_1()
          .min_h_0()
          .w_full()
          .overflow_y_scroll()
          .child(self.nav(IconName::Search, "शब्दः", "Search", Route::Home, cx))
          .child(self.nav(
            IconName::LibraryBig,
            "कोशाः",
            "Dictionaries",
            Route::Works,
            cx,
          ))
          .child(self.nav(
            IconName::ScrollText,
            "सूत्राणि",
            "Aṣṭādhyāyī",
            Route::sutra(first_sutra),
            cx,
          ))
          .child(self.nav(
            IconName::Sprout,
            "धातवः",
            "Roots and their forms",
            Route::dhatu(first_dhatu),
            cx,
          ))
          .child(self.nav(
            IconName::Table2,
            "नामानि",
            "Declension, derived nouns, compounds",
            Route::noun("", LingaId::Pum),
            cx,
          ))
          .child(self.nav(
            IconName::Combine,
            "सन्धिः",
            "Split and join words",
            Route::Split(String::new()),
            cx,
          ))
          .child(self.nav(
            IconName::TextSearch,
            "पदच्छेदः",
            "Read a passage word by word",
            Route::Cheda(String::new()),
            cx,
          ))
          .child(self.nav(
            IconName::Music,
            "छन्दः",
            "Find the meter of a verse",
            Route::Chandas(String::new()),
            cx,
          )),
      )
      .child(
        div()
          .id("support")
          .cursor_pointer()
          .mb_1()
          .p_1p5()
          .rounded(px(8.))
          .hover(|s| s.bg(p.rose.opacity(0.12)))
          .child(
            gpui_kit::svg()
              .path("app/support/contribute.svg")
              .size(px(22.))
              .text_color(p.rose),
          )
          .tooltip(tip("Support our projects"))
          .on_click(cx.listener(|this, _, _, cx| this.open_support(cx))),
      )
      .child(
        h_flex()
          .child(
            icon_button("smaller", IconName::AArrowDown, &p)
              .tooltip(tip("Smaller text"))
              .on_click(cx.listener(|this, _, _, cx| {
                let z = this.config.zoom - 0.1;
                this.set_zoom(z, cx)
              })),
          )
          .child(
            icon_button("larger", IconName::AArrowUp, &p)
              .tooltip(tip("Larger text"))
              .on_click(cx.listener(|this, _, _, cx| {
                let z = this.config.zoom + 0.1;
                this.set_zoom(z, cx)
              })),
          ),
      )
      .child(
        h_flex()
          .child(
            icon_button("look", IconName::SunMoon, &p)
              .tooltip(tip(format!("Theme: {}", look.label())))
              .on_click(cx.listener(|this, _, _, cx| {
                this.config.look = this.config.look.next();
                this.settings_changed(cx);
              })),
          )
          .child(
            div()
              .relative()
              .child(
                icon_button("about", IconName::Info, &p)
                  .tooltip(tip(if self.newer().is_some() {
                    "About: a new version is available"
                  } else {
                    "About"
                  }))
                  .on_click(cx.listener(|this, _, _, cx| this.open_about(cx))),
              )
              .when(self.newer().is_some(), |d| {
                d.child(
                  div()
                    .absolute()
                    .top(px(3.))
                    .right(px(3.))
                    .size(px(7.))
                    .rounded_full()
                    .bg(p.primary),
                )
              }),
          ),
      )
  }

  /// The box words are searched in, with what it searches. `big`: on the first screen.
  pub(crate) fn search_box(
    &self,
    big: bool,
    window: &Window,
    cx: &mut Context<Self>,
  ) -> AnyElement {
    let p = pal(cx);
    let focused = self.search.focus_handle(cx).is_focused(window);
    let typing = self.config.typing && !self.english;
    let mode = |en: bool, id: &'static str, label: &'static str, hint: &'static str| {
      let on = self.english == en;
      div()
        .id(id)
        .cursor_pointer()
        .px_2p5()
        .py(px(2.))
        .rounded(px(6.))
        .text_size(px(12.5))
        .map(|d| {
          if on {
            d.bg(p.card)
              .font_weight(FontWeight::SEMIBOLD)
              .shadow(shadow(1, &p))
          } else {
            d.text_color(p.muted_fg)
          }
        })
        .child(rich::text(label))
        .tooltip(tip(hint))
        .on_click(cx.listener(move |this, _, window, cx| {
          this.set_english(en, window, cx);
          this.search.update(cx, |s, cx| s.focus(window, cx));
          cx.notify();
        }))
    };
    let (on, all) = self.store.as_ref().map_or((0, 0), |s| {
      let off = &self.config.works_off;
      let on = s.dictionaries().iter().filter(|d| !off.contains(&d.slug));
      (on.count(), s.dictionaries().len())
    });
    let works = press("works-searched", &p)
      .flex()
      .flex_none()
      .items_center()
      .gap_1p5()
      .px_2()
      .py(px(3.))
      .rounded(px(7.))
      .text_size(px(12.5))
      .text_color(p.muted_fg)
      .child(
        Icon::new(IconName::LibraryBig)
          .xsmall()
          .when(on < all, |i| i.text_color(p.primary)),
      )
      // (the words typed need the room more)
      .when(self.plan(window).main >= 680. * self.config.zoom, |d| {
        d.child(
          div()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(p.primary)
            .child(if on == all {
              "All works".to_string()
            } else {
              format!("{on} of {all} works")
            }),
        )
      })
      .tooltip(tip("Choose the works to search"))
      .on_click(cx.listener(|this, e: &gpui_kit::ClickEvent, _, cx| {
        this.pop(e.position(), PopupKind::Works, cx)
      }));
    let keyboard = icon_button(
      "typing",
      if typing {
        IconName::Keyboard
      } else {
        IconName::KeyboardOff
      },
      &p,
    )
    .when(typing, |d| d.bg(p.primary.opacity(0.1)))
    .tooltip(tip(if typing {
      "Lipi Lekhika typing is on: dharma → धर्म"
    } else {
      "Lipi Lekhika typing is off"
    }))
    .on_click(cx.listener(|this, _, _, cx| {
      this.config.typing = !this.config.typing;
      this.search_live.clear();
      this.settings_changed(cx);
    }));
    let modes = h_flex()
      .flex_none()
      .p(px(2.))
      .rounded(px(8.))
      .bg(p.muted)
      .child(mode(
        false,
        "mode-sa",
        "संस्कृतम्",
        "Sanskrit words and forms (Alt X)",
      ))
      .child(mode(true, "mode-en", "English", "English meanings (Alt X)"));
    let enter = div()
      .id("search-go")
      .cursor_pointer()
      .flex_none()
      .p(px(if big { 8. } else { 6. }))
      .rounded(px(9.))
      .bg(p.primary)
      .hover(|s| s.opacity(0.9))
      .child(
        Icon::new(IconName::ArrowRight)
          .small()
          .text_color(p.primary_fg),
      )
      .tooltip(tip("Search (Enter)"))
      .on_click(cx.listener(|this, _, window, cx| this.submit_search(window, cx)));
    let input = Input::new(&self.search)
      .large()
      .font_family(DEVA)
      .appearance(false)
      .cleanable(true);
    let suggestions =
      (!self.suggestions.is_empty()).then(|| deferred(self.suggestion_list(cx)).with_priority(1));
    div()
      .relative()
      .w_full()
      .capture_key_down(cx.listener(Self::search_key))
      .child(
        v_flex()
          .w_full()
          .rounded(px(if big { 16. } else { 12. }))
          .bg(p.card)
          .border_1()
          .border_color(if focused {
            p.primary.opacity(0.6)
          } else {
            p.border
          })
          .shadow(shadow(if big { 2 } else { 1 }, &p))
          .child(
            h_flex()
              .gap_1()
              .pl_3()
              .pr_1p5()
              .py(px(if big { 6. } else { 2. }))
              .child(Icon::new(IconName::Search).small().text_color(if focused {
                p.primary
              } else {
                p.muted_fg
              }))
              .child(div().flex_1().min_w_0().child(input))
              .when(!big, |d| d.child(works).child(modes).child(keyboard))
              .child(enter),
          )
          .when(big, |d| {
            // (built again: an element is used once)
            d.child(self.search_options(cx))
          }),
      )
      .children(suggestions)
      .into_any_element()
  }

  /// The second row of the first screen's box.
  fn search_options(&self, cx: &mut Context<Self>) -> AnyElement {
    let p = pal(cx);
    let mode = |en: bool, label: &'static str| {
      let on = self.english == en;
      div()
        .id(label)
        .cursor_pointer()
        .px_3()
        .py(px(3.))
        .rounded(px(6.))
        .text_size(px(12.5))
        .map(|d| {
          if on {
            d.bg(p.card)
              .font_weight(FontWeight::SEMIBOLD)
              .shadow(shadow(1, &p))
          } else {
            d.text_color(p.muted_fg)
          }
        })
        .child(rich::text(label))
        .on_click(cx.listener(move |this, _, window, cx| {
          this.set_english(en, window, cx);
          this.search.update(cx, |s, cx| s.focus(window, cx));
          cx.notify();
        }))
    };
    let off = self.config.works_off.len();
    let all = self.store.as_ref().map_or(0, |s| s.dictionaries().len());
    let typing = self.config.typing && !self.english;
    h_flex()
      .px_3()
      .pb_2p5()
      .gap_2()
      .child(
        h_flex()
          .p(px(2.))
          .rounded(px(8.))
          .bg(p.muted)
          .child(mode(false, "संस्कृतम्"))
          .child(mode(true, "English")),
      )
      .child(
        chip("works-searched-2", false, &p)
          .child(
            Icon::new(IconName::LibraryBig)
              .xsmall()
              .text_color(p.muted_fg),
          )
          .child("Dictionaries")
          .child(
            div()
              .font_weight(FontWeight::SEMIBOLD)
              .text_color(p.primary)
              .child(if off == 0 {
                "all".to_string()
              } else {
                format!("{} of {all}", all.saturating_sub(off))
              }),
          )
          .on_click(cx.listener(|this, e: &gpui_kit::ClickEvent, _, cx| {
            this.pop(e.position(), PopupKind::Works, cx)
          })),
      )
      .child(
        chip("typing-2", typing, &p)
          .child(Icon::new(IconName::Keyboard).xsmall())
          .child(rich::text("dharma → धर्म"))
          .tooltip(tip("Lipi Lekhika typing"))
          .on_click(cx.listener(|this, _, _, cx| {
            this.config.typing = !this.config.typing;
            this.search_live.clear();
            this.settings_changed(cx);
          })),
      )
      .child(div().flex_1())
      .child(
        div()
          .text_size(px(11.5))
          .text_color(p.muted_fg)
          .child(rich::text(if cfg!(target_os = "macos") {
            "⌥ X switches the language"
          } else {
            "Alt X switches the language"
          })),
      )
      .into_any_element()
  }

  pub(crate) fn top_bar(
    &self,
    // the box stands over the page's column
    indent: f32,
    window: &Window,
    cx: &mut Context<Self>,
  ) -> impl IntoElement + use<> {
    let p = pal(cx);
    let (back, forward) = self.can_step();
    h_flex()
      .relative()
      .flex_none()
      .gap_2()
      .px_3()
      .py_2p5()
      .child(
        h_flex()
          .child(
            icon_button("back", IconName::ArrowLeft, &p)
              .when(!back, |d| d.opacity(0.35))
              .tooltip(tip("Back (Alt ←)"))
              .on_click(cx.listener(|this, _, window, cx| this.step_back(window, cx))),
          )
          .child(
            icon_button("forward", IconName::ArrowRight, &p)
              .when(!forward, |d| d.opacity(0.35))
              .tooltip(tip("Forward (Alt →)"))
              .on_click(cx.listener(|this, _, window, cx| this.step_forward(window, cx))),
          ),
      )
      .child(div().w(px((indent - 60.).max(0.))).flex_none())
      .child(
        div().flex_1().min_w_0().child(
          div()
            .w_full()
            .max_w(px(860. * self.config.zoom))
            .mx_auto()
            .child(self.search_box(false, window, cx)),
        ),
      )
  }

  fn suggestion_list(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
    let p = pal(cx);
    v_flex()
      .absolute()
      .top(relative(1.))
      .left_0()
      .right_0()
      .mt_1()
      .p_1p5()
      .occlude()
      .bg(p.raised)
      .border_1()
      .border_color(p.border)
      .rounded(px(12.))
      .shadow(shadow(2, &p))
      .children(self.suggestions.iter().enumerate().map(|(i, s)| {
        let word = s.headword.clone();
        press(("suggestion", i), &p)
          .flex()
          .items_center()
          .justify_between()
          .px_3()
          .py(px(5.))
          .rounded(px(7.))
          .when(self.picked == Some(i), |d| {
            d.bg(p.primary.opacity(0.13)).text_color(p.primary)
          })
          .child(deva(s.headword.clone()))
          .child(
            div()
              .text_size(px(11.5))
              .text_color(p.muted_fg)
              .child(match s.count {
                1 => "1 entry".to_string(),
                n => format!("{n} entries"),
              }),
          )
          // (on press: the box losing focus closes the list before a click ends)
          .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _, window, cx| {
              this.go(Route::search(word.clone()), window, cx)
            }),
          )
      }))
  }

  /// Whether the page has a list at its side.
  pub(crate) fn has_side_list(&self) -> bool {
    let r = &self.main.route;
    r.section() == Section::Sutras || matches!(r, Route::Work { .. } | Route::Dhatu { .. })
  }

  /// A row of small numbers to narrow a side list by.
  fn numbers(
    &self,
    id: &'static str,
    what: &'static str,
    all: std::ops::RangeInclusive<i64>,
    on: Option<i64>,
    pick: fn(&mut AppView, i64),
    cx: &mut Context<Self>,
  ) -> AnyElement {
    let p = pal(cx);
    h_flex()
      .gap(px(2.))
      .flex_wrap()
      .child(deva(what).mr_1().text_size(px(11.5)).text_color(p.muted_fg))
      .children(all.map(|n| {
        let here = on == Some(n);
        press_or_on((id, n as usize), here.then_some(p.primary), &p)
          .min_w(px(20.))
          .text_center()
          .rounded(px(5.))
          .text_size(px(12.))
          .line_height(relative(1.65))
          .when(here, |d| {
            d.text_color(p.primary_fg).font_weight(FontWeight::SEMIBOLD)
          })
          .child(n.to_string())
          .when(id == "gana", |d| d.tooltip(tip(labels::gana(n))))
          .on_click(cx.listener(move |this, _, _, cx| {
            pick(this, n);
            this.refilter(cx);
            cx.notify();
          }))
      }))
      .into_any_element()
  }

  pub(crate) fn side_list(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
    if !self.has_side_list() {
      return None;
    }
    let p = pal(cx);
    let section = self.main.route.section();
    let store = self.store.clone()?;
    let (n, title) = match &self.main.route {
      Route::Work { dict, .. } => {
        let d = store.dictionary(*dict)?;
        (d.entry_count as usize, d.name.clone())
      }
      _ if section == Section::Sutras => (self.shown.len(), format!("{} सूत्राणि", self.shown.len())),
      _ => (self.shown.len(), format!("{} धातवः", self.shown.len())),
    };
    let rows = uniform_list(
      "side-rows",
      n,
      cx.processor(move |this, range: Range<usize>, _, cx| this.side_rows(&store, range, cx)),
    )
    .track_scroll(&self.rows)
    .size_full();
    let extra = match section {
      Section::Dhatus => vec![self.numbers(
        "gana",
        "गणः",
        1..=10,
        self.gana,
        |this, n| this.gana = (this.gana != Some(n)).then_some(n),
        cx,
      )],
      Section::Sutras => {
        let mut v = vec![self.numbers(
          "adhyaya",
          "अध्यायः",
          1..=8,
          self.adhyaya,
          |this, n| {
            this.adhyaya = (this.adhyaya != Some(n)).then_some(n);
            this.pada = None;
          },
          cx,
        )];
        if self.adhyaya.is_some() {
          v.push(self.numbers(
            "pada",
            "पादः",
            1..=4,
            self.pada,
            |this, n| this.pada = (this.pada != Some(n)).then_some(n),
            cx,
          ));
        }
        v
      }
      _ => vec![],
    };
    Some(
      v_flex()
        .w(px(SIDE_LIST * self.config.zoom))
        .flex_none()
        .h_full()
        .border_r_1()
        .border_color(p.border)
        .bg(p.side.opacity(0.6))
        .child(
          v_flex()
            .px_2p5()
            .pt_3()
            .pb_2()
            .gap_2()
            .border_b_1()
            .border_color(p.border)
            .child(
              h_flex()
                .px_1()
                .justify_between()
                .child(
                  div()
                    .min_w_0()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(rich::text(title)),
                )
                .when(section == Section::Sutras, |d| {
                  let on = matches!(self.main.route, Route::Shivasutras | Route::Pratyaharas);
                  d.child(
                    press("shivasutras", &p)
                      .px_1p5()
                      .rounded(px(5.))
                      .text_size(px(12.5))
                      .text_color(p.primary)
                      .when(on, |d| d.bg(p.hover))
                      .child(deva("शिवसूत्राणि"))
                      .tooltip(tip("The Śivasūtras and the pratyāhāras"))
                      .on_click(
                        cx.listener(|this, _, window, cx| this.go(Route::Shivasutras, window, cx)),
                      ),
                  )
                }),
            )
            .child(
              div().capture_key_down(cx.listener(Self::filter_key)).child(
                Input::new(&self.filter)
                  .small()
                  .font_family(DEVA)
                  .cleanable(true),
              ),
            )
            .children(extra),
        )
        .child(
          div()
            .relative()
            .flex_1()
            .min_h_0()
            .child(rows)
            .vertical_scrollbar(&self.rows),
        ),
    )
  }

  fn side_rows(
    &mut self,
    store: &Store,
    range: Range<usize>,
    cx: &mut Context<Self>,
  ) -> Vec<AnyElement> {
    let p = pal(cx);
    let z = self.config.zoom;
    let row = |ix: usize,
               on: bool,
               left: String,
               main: String,
               note: String,
               to: Route,
               cx: &mut Context<Self>| {
      div()
        .h(px(31. * z))
        .w_full()
        .px_1p5()
        .py(px(1.))
        .child(
          press_or_on(("row", ix), on.then(|| p.primary.opacity(0.13)), &p)
            .size_full()
            .px_2()
            .rounded(px(7.))
            .flex()
            .items_center()
            .gap_2()
            .overflow_hidden()
            .whitespace_nowrap()
            .when(!left.is_empty(), |d| {
              d.child(
                div()
                  .flex_none()
                  .text_size(px(11.))
                  .text_color(if on { p.primary } else { p.muted_fg })
                  .child(left),
              )
            })
            .child(
              div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .text_sm()
                .when(on, |d| {
                  d.text_color(p.primary).font_weight(FontWeight::SEMIBOLD)
                })
                .child(rich::text(main)),
            )
            .when(!note.is_empty(), |d| {
              d.child(
                div()
                  .flex_none()
                  .max_w(relative(0.5))
                  .overflow_hidden()
                  .text_size(px(11.5))
                  .text_color(p.muted_fg)
                  .child(rich::text(note)),
              )
            })
            .on_click(cx.listener(move |this, _, window, cx| this.go(to.clone(), window, cx))),
        )
        .into_any_element()
    };
    match self.main.route.clone() {
      Route::Work { dict, seq } => store
        .browse(dict, range.start as i64, range.end as i64)
        .unwrap_or_default()
        .into_iter()
        .map(|b| {
          row(
            b.seq as usize,
            b.seq == seq,
            String::new(),
            b.headword,
            String::new(),
            Route::Work { dict, seq: b.seq },
            cx,
          )
        })
        .collect(),
      Route::Dhatu { id, .. } => range
        .filter_map(|i| Some((i, self.dhatus.get(*self.shown.get(i)?)?.0.clone())))
        .map(|(i, d)| {
          row(
            i,
            d.id == id,
            d.number.clone(),
            d.root,
            d.artha,
            Route::dhatu(d.id),
            cx,
          )
        })
        .collect(),
      r => {
        // the commentary being read stays open
        let work = match &r {
          Route::Sutra { work, .. } => *work,
          _ => None,
        };
        range
          .filter_map(|i| Some((i, self.sutras.get(*self.shown.get(i)?)?.0.clone())))
          .map(|(i, s)| {
            let on = matches!(&r, Route::Sutra { id, .. } if *id == s.id);
            row(
              i,
              on,
              format!("{}.{}.{}", s.adhyaya, s.pada, s.num),
              s.text,
              String::new(),
              Route::Sutra { id: s.id, work },
              cx,
            )
          })
          .collect()
      }
    }
  }

  /// The box of a tool, over its answer.
  pub(crate) fn tool_form(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
    let p = pal(cx);
    let z = self.config.zoom;
    let section = self.main.route.section();
    let (title, hint) = match section {
      Section::Nouns => (
        "नामरूपाणि",
        "All forms of a stem, and the nouns made from it",
      ),
      Section::Sandhi => ("सन्धिः", "Split a word or phrase, or join words"),
      Section::Cheda => (
        "पदच्छेदः",
        "Read a passage: every word separated and explained",
      ),
      Section::Chandas => ("छन्दः", "Weigh the syllables and name the meter"),
      _ => return None,
    };
    let sample = |i: usize, t: &'static str| {
      let short: String = t.split_whitespace().take(2).collect::<Vec<_>>().join(" ");
      chip(("sample", i), false, &p).child(rich::text(short))
    };
    let form = match section {
      Section::Nouns => {
        let samples = ["राम", "नदी", "राजन्", "मनस्", "राजन् पुरुष"];
        v_flex()
          .gap_2()
          .child(
            h_flex()
              .gap_2()
              .child(
                div()
                  .flex_1()
                  .capture_key_down(cx.listener(Self::filter_key))
                  .child(
                    Input::new(&self.filter)
                      .large()
                      .font_family(DEVA)
                      .cleanable(true),
                  ),
              )
              .child(
                main_button("run", "Decline", &p)
                  .on_click(cx.listener(|this, _, window, cx| this.filter_entered(window, cx))),
              ),
          )
          .when(self.main.page.blocks.is_empty(), |d| {
            d.child(
              h_flex()
                .gap_1p5()
                .child(div().text_xs().text_color(p.muted_fg).child("Try"))
                .children(samples.into_iter().enumerate().map(|(i, t)| {
                  sample(i, t).on_click(cx.listener(move |this, _, window, cx| {
                    this.go(Route::noun(t, LingaId::Pum), window, cx)
                  }))
                })),
            )
          })
          .into_any_element()
      }
      _ => {
        let tall = section != Section::Sandhi;
        let samples: &[&'static str] = match section {
          Section::Cheda => &[
            "धर्मक्षेत्रे कुरुक्षेत्रे समवेता युयुत्सवः ।\nमामकाः पाण्डवाश्चैव किमकुर्वत सञ्जय ॥",
            "कर्मण्येवाधिकारस्ते मा फलेषु कदाचन ।\nमा कर्मफलहेतुर्भूर्मा ते सङ्गोऽस्त्वकर्मणि ॥",
          ],
          Section::Chandas => &[
            "वागर्थाविव सम्पृक्तौ वागर्थप्रतिपत्तये ।\nजगतः पितरौ वन्दे पार्वतीपरमेश्वरौ ॥",
            "कश्चित्कान्ताविरहगुरुणा स्वाधिकारात्प्रमत्तः",
          ],
          _ => &["रामश्चैव", "इत्युक्त्वा", "वागर्थाविव"],
        };
        v_flex()
          .gap_2()
          .child(
            div().capture_key_down(cx.listener(Self::tool_key)).child(
              Textarea::new(&self.tool)
                .font_family(DEVA)
                .h(px(if tall { 92. } else { 56. } * z)),
            ),
          )
          .child(
            h_flex()
              .gap_1p5()
              .items_center()
              .child(div().text_xs().text_color(p.muted_fg).child("Try"))
              .children(samples.iter().enumerate().map(|(i, t)| {
                let t = *t;
                sample(i, t).on_click(cx.listener(move |this, _, window, cx| {
                  this.tool.update(cx, |s, cx| s.set_value(t, window, cx));
                  this.run_tool(window, cx);
                }))
              }))
              .child(div().flex_1())
              .child(
                main_button(
                  "run",
                  match section {
                    Section::Cheda => "Read",
                    Section::Chandas => "Find the meter",
                    _ => "Go",
                  },
                  &p,
                )
                .tooltip(tip("Ctrl Enter"))
                .on_click(cx.listener(|this, _, window, cx| this.run_tool(window, cx))),
              ),
          )
          .into_any_element()
      }
    };
    Some(
      div()
        .flex_none()
        .w_full()
        .px(px(20.))
        .pt_2()
        .pb_3()
        .child(
          v_flex()
            .w_full()
            .max_w(px(crate::layers::COLUMN * z - 40.))
            .mx_auto()
            .gap_2()
            .child(
              h_flex()
                .gap_2()
                .items_baseline()
                .child(deva(title).text_xl().font_weight(FontWeight::BOLD))
                .child(div().text_size(px(13.)).text_color(p.muted_fg).child(hint)),
            )
            .child(form),
        )
        .into_any_element(),
    )
  }

  /// Where the results are: a list beside them, the one in view marked.
  pub(crate) fn places(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
    let p = pal(cx);
    let v = self.view(Pane::Main)?;
    let top = v.list.logical_scroll_top().item_ix;
    let at = v
      .page
      .places
      .iter()
      .rposition(|x| x.at <= top + 1)
      .unwrap_or(0);
    Some(
      v_flex()
        .id("places")
        .w(px(PLACES * self.config.zoom))
        .flex_none()
        .h_full()
        .pt_3()
        .pb_6()
        .pl_4()
        .overflow_y_scroll()
        .child(
          div()
            .pb_1p5()
            .pl_3()
            .text_size(px(11.5))
            .font_weight(FontWeight::MEDIUM)
            .text_color(p.muted_fg)
            .child("Found in"),
        )
        .children(v.page.places.iter().enumerate().map(|(i, x)| {
          let on = i == at;
          let to = x.at;
          press(("place", i), &p)
            .flex()
            .flex_none()
            .items_center()
            .gap_2()
            .pl_3()
            .pr_1()
            .py(px(3.5))
            .border_l_2()
            .border_color(if on { p.primary } else { p.border })
            .text_size(px(13.))
            .when(on, |d| d.font_weight(FontWeight::SEMIBOLD))
            .when(!on, |d| d.text_color(p.muted_fg))
            .child(
              div()
                .flex_1()
                .min_w_0()
                .truncate()
                .child(rich::text(x.name.clone())),
            )
            .child(
              div()
                .text_size(px(11.5))
                .text_color(p.muted_fg)
                .child(x.count.to_string()),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
              this.main.list.scroll_to(gpui_kit::ListOffset {
                item_ix: to,
                offset_in_item: px(0.),
              });
              cx.notify();
            }))
        }))
        .into_any_element(),
    )
  }
}

pub const PLACES: f32 = 168.;
