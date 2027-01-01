//! The screens that are not made of blocks: the first one, the works, what this is.

use crate::app::AppView;
use crate::layers::tick;
use crate::rich;
use crate::theme::{self, ARCH, Palette, pal, work_tone};
use crate::ui::*;
use dict_store::page::Route;
use gpui_kit::assets::IconName;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
  AnyElement, Context, FontWeight, Hsla, InteractiveElement as _, IntoElement, ParentElement as _,
  StatefulInteractiveElement as _, Styled as _, Window, div, px, relative, svg,
};

/// How many cards of at least `min` fit side by side in `room`.
pub fn columns(room: f32, min: f32, most: usize) -> usize {
  (((room + 12.) / (min + 12.)) as usize).clamp(1, most)
}

impl AppView {
  pub(crate) fn home(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
    let p = pal(cx);
    let z = self.config.zoom;
    let Some(s) = &self.store else {
      return div().into_any_element();
    };
    let entries: i64 = s.dictionaries().iter().map(|d| d.entry_count).sum();
    let recent = &self.config.recent;
    let samples = ["अग्नि", "धर्म", "रामेण", "गच्छति", "आत्मन्", "मेघदूत"];
    // (a few to try, until there are enough of the reader's own)
    let mut words: Vec<String> = recent.iter().take(8).cloned().collect();
    let more = samples.iter().filter(|w| !recent.iter().any(|r| r == *w));
    words.extend(
      more
        .take(6usize.saturating_sub(recent.len()))
        .map(|w| w.to_string()),
    );
    let first_dhatu = self.dhatus.first().map(|d| d.0.id).unwrap_or(1);
    let cards: [(IconName, &str, &str, &str, Hsla, Route); 4] = [
      (
        IconName::LibraryBig,
        "Kośas",
        "कोशाः",
        "Every dictionary in book order, and which ones to search.",
        p.primary,
        Route::Works,
      ),
      (
        IconName::ScrollText,
        "Aṣṭādhyāyī",
        "अष्टाध्यायी",
        "3,983 sūtras with their commentaries, Śivasūtras and pratyāhāras.",
        p.sky,
        Route::sutra("1.1.001"),
      ),
      (
        IconName::Sprout,
        "Dhātupāṭha",
        "धातुपाठः",
        "2,259 roots with their conjugations, kṛdantas and commentaries.",
        p.saffron,
        Route::dhatu(first_dhatu),
      ),
      (
        IconName::TextSearch,
        "Reading",
        "पदच्छेदः",
        "A verse word by word: what each form is, and what it means.",
        p.iris,
        Route::Cheda(String::new()),
      ),
    ];
    let room = (self.plan(window).main - 48.).min(980. * z);
    let n = match columns(room, 200. * z, 4) {
      3 => 2,
      n => n,
    };
    let card_w = (room - 12. * (n as f32 - 1.)) / n as f32;
    let page = v_flex()
      .relative()
      .w_full()
      .items_center()
      .px_6()
      .pt(px(64. * z))
      .pb_8()
      .child(
        div()
          .absolute()
          .top(px(10. * z))
          .left_0()
          .right_0()
          .flex()
          .justify_center()
          .child(
            svg()
              .path(ARCH)
              .w(px(760. * z))
              .h(px(380. * z))
              .text_color(p.primary.opacity(0.42)),
          ),
      )
      .child(
        div()
          .font_family(theme::DEVA)
          .text_size(px(60. * z))
          .line_height(relative(1.5))
          .font_weight(FontWeight::BOLD)
          .child(rich::shaded(
            "संस्कृतसाधनानि",
            &[p.fg, p.primary, p.saffron, p.fg],
          )),
      )
      .child(
        div()
          .text_color(p.fg.opacity(0.8))
          .child("Sanskrit dictionaries, sūtras, verbal roots and grammar in one place."),
      )
      .child(
        div()
          .mt_1()
          .text_size(px(13.))
          .text_color(p.muted_fg)
          .child(rich::text(format!(
            "{} works · {} entries · all on this computer",
            s.dictionaries().len(),
            thousands(entries)
          ))),
      )
      .child(
        div()
          .mt_6()
          .w_full()
          .max_w(px(720. * z))
          .child(self.search_box(true, window, cx)),
      )
      .child(
        h_flex()
          .mt_4()
          .gap_1p5()
          .flex_wrap()
          .justify_center()
          .max_w(px(760. * z))
          .when(!recent.is_empty(), |d| {
            d.child(
              Icon::new(IconName::Clock)
                .xsmall()
                .text_color(p.muted_fg),
            )
          })
          .children(words.into_iter().enumerate().map(|(i, w)| {
            let english = !sans_dict::translit::has_devanagari(&w) && self.english;
            chip(("word", i), false, &p)
              .text_size(px(14.))
              .text_color(p.muted_fg)
              .child(rich::text(w.clone()))
              .on_click(cx.listener(move |this, _, window, cx| {
                let q = w.clone();
                this.go(Route::Search { q, english }, window, cx)
              }))
          }))
          .when(!recent.is_empty(), |d| {
            d.child(
              icon_button("forget", IconName::Close, &p)
                .tooltip(tip("Forget these searches"))
                .on_click(cx.listener(|this, _, _, cx| {
                  this.config.recent.clear();
                  this.settings_changed(cx);
                })),
            )
          }),
      )
      .child(
        h_flex()
          .mt(px(44. * z))
          .w(px(room))
          .items_stretch()
          .flex_wrap()
          .gap_3()
          .children(
            cards
              .into_iter()
              .enumerate()
              .map(|(i, (icon, name, sa, what, c, to))| {
                let edge = c.opacity(0.45);
                surface(&p)
                  .id(("card", i))
                  .cursor_pointer()
                  .w(px(card_w.floor()))
                  .p_4()
                  .rounded(px(16.))
                  .hover(move |s| s.border_color(edge))
                  .flex()
                  .flex_col()
                  .child(
                    div()
                      .size(px(38. * z))
                      .rounded(px(11.))
                      .bg(c.opacity(0.11))
                      .border_1()
                      .border_color(c.opacity(0.22))
                      .flex()
                      .items_center()
                      .justify_center()
                      .child(Icon::new(icon).text_color(c)),
                  )
                  .child(
                    h_flex()
                      .mt_3()
                      .gap_2()
                      .items_baseline()
                      .child(div().font_weight(FontWeight::SEMIBOLD).child(name))
                      .child(deva(sa).text_size(px(13.)).text_color(p.muted_fg)),
                  )
                  .child(
                    div()
                      .mt_1()
                      .text_size(px(13.))
                      .line_height(relative(1.55))
                      .text_color(p.muted_fg)
                      .child(what),
                  )
                  .on_click(
                    cx.listener(move |this, _, window, cx| this.go(to.clone(), window, cx)),
                  )
              }),
          ),
      )
      .child(
        div()
          .mt_8()
          .text_size(px(12.))
          .text_color(p.muted_fg)
          .child(rich::text(if cfg!(target_os = "macos") {
            "Click any Sanskrit word to look it up in place  ·  ⌘ K search  ·  Esc close  ·  ⌥ ← back"
          } else {
            "Click any Sanskrit word to look it up in place  ·  Ctrl K search  ·  Esc close  ·  Alt ← back"
          })),
      );
    div()
      .id("home-page")
      .size_full()
      .child(page.overflow_y_scrollbar())
      .into_any_element()
  }

  pub(crate) fn works_page(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
    let p = pal(cx);
    let z = self.config.zoom;
    let Some(s) = &self.store else {
      return div().into_any_element();
    };
    let kinds = [
      ("lexicon", "कोशाः", "Dictionaries"),
      ("thesaurus", "पर्यायकोशाः", "Thesauri"),
      ("sutra_commentary", "सूत्रव्याख्याः", "On the sūtras"),
      ("dhatu_work", "धातुग्रन्थाः", "On the roots"),
      ("concordance", "पदानुक्रमण्यः", "Concordances"),
    ];
    let room = (self.plan(window).main - 48.).min(1052. * z);
    let n = columns(room, 236. * z, 4);
    let card_w = ((room - 10. * (n as f32 - 1.)) / n as f32).floor();
    let all_on = self.config.works_off.is_empty();
    let all: Vec<String> = s.dictionaries().iter().map(|d| d.slug.clone()).collect();
    let mut page =
      v_flex()
        .w_full()
        .max_w(px(1100. * z))
        .mx_auto()
        .px(px(24.))
        .pt_3()
        .pb_8()
        .gap_5()
        .child(
          h_flex()
            .justify_between()
            .child(
              v_flex()
                .child(deva("कोशाः").text_2xl().font_weight(FontWeight::BOLD))
                .child(div().text_sm().text_color(p.muted_fg).child(
                  "Open a work to read it in book order. The ticks say where search looks.",
                )),
            )
            .child(
              chip("all-works-page", all_on, &p)
                .child(if all_on {
                  "Searching all"
                } else {
                  "Search all"
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                  let on = !this.config.works_off.is_empty();
                  this.toggle_works(all.clone(), on, cx)
                })),
            ),
        );
    for (kind, name, hint) in kinds {
      let tone = work_tone(kind, &p);
      let of: Vec<_> = s.dictionaries().iter().filter(|d| d.kind == kind).collect();
      let n = of.len();
      let cards = of.into_iter().map(|d| {
        let on = !self.config.works_off.contains(&d.slug);
        let (id, slug) = (d.id, d.slug.clone());
        let edge = tone.opacity(0.5);
        surface(&p)
          .id(("work-card", d.id as usize))
          .cursor_pointer()
          .hover(move |s| s.border_color(edge))
          .w(px(card_w))
          .flex()
          .items_start()
          .gap_2()
          .p_3()
          .when(!on, |x| x.opacity(0.7))
          .child(
            v_flex()
              .flex_1()
              .min_w_0()
              .gap_1()
              .child(h_flex().child(badge(d.short_name.clone(), tone).max_w_full().truncate()))
              .child(
                div()
                  .text_sm()
                  .font_weight(FontWeight::MEDIUM)
                  .line_height(relative(1.4))
                  .child(rich::text(d.name.clone())),
              )
              .child(
                div()
                  .text_size(px(12.))
                  .text_color(p.muted_fg)
                  .child(rich::text(format!(
                    "{} → {} · {} entries",
                    language(&d.src_lang),
                    language(&d.tgt_lang),
                    thousands(d.entry_count)
                  ))),
              ),
          )
          .child(
            tick(on, &p)
              .id(("tick", d.id as usize))
              .mt(px(2.))
              .tooltip(tip(if on {
                "Search looks here"
              } else {
                "Search leaves this out"
              }))
              .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.toggle_works(vec![slug.clone()], !on, cx)
              })),
          )
          .on_click(cx.listener(move |this, _, window, cx| {
            this.go(Route::Work { dict: id, seq: 0 }, window, cx)
          }))
      });
      page = page.child(
        v_flex()
          .gap_2()
          .child(
            h_flex()
              .gap_2()
              .child(dot(tone))
              .child(deva(name).font_weight(FontWeight::BOLD))
              .child(
                div()
                  .text_size(px(13.))
                  .text_color(p.muted_fg)
                  .child(format!("{hint} · {n}")),
              ),
          )
          .child(div().flex().flex_wrap().gap(px(10.)).children(cards)),
      );
    }
    div()
      .id("works")
      .size_full()
      .child(v_flex().items_center().child(page).overflow_y_scrollbar())
      .into_any_element()
  }

  pub(crate) fn about(&self, cx: &mut Context<Self>) -> AnyElement {
    let p = pal(cx);
    let link = |id: &'static str, label: &'static str, url: &'static str| {
      chip(id, false, &p)
        .text_color(p.primary)
        .child(label)
        .on_click(move |_, _, cx| cx.open_url(url))
    };
    let data = self
      .store
      .as_ref()
      .map(|s| format!("Data version {} in {}", s.data_version(), s.dir().display()));
    let credits = self
      .store
      .iter()
      .flat_map(|s| s.dictionaries())
      .filter_map(|d| {
        let a = d.attribution.as_ref()?;
        Some(
          v_flex()
            .py_1p5()
            .border_t_1()
            .border_color(p.border)
            .child(
              div()
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .child(rich::text(d.name.clone())),
            )
            .child(
              div()
                .text_size(px(13.))
                .text_color(p.muted_fg)
                .child(rich::text(dict_store::markup::plain(a))),
            ),
        )
      });
    let page = v_flex()
      .w_full()
      .max_w(px(760. * self.config.zoom))
      .mx_auto()
      .p_6()
      .gap_3()
      .child(
        div()
          .text_2xl()
          .font_weight(FontWeight::SEMIBOLD)
          .child(crate::NAME),
      )
      .child(format!("Version {}", env!("CARGO_PKG_VERSION")))
      .children(data.map(|d| div().text_sm().text_color(p.muted_fg).child(d)))
      .child(
        h_flex()
          .gap_2()
          .child(link("site", "The website", crate::WEBSITE))
          .child(link("source", "Source code", crate::SOURCE)),
      )
      .child(
        div()
          .text_sm()
          .child("Grammar: Ambuda's vidyut. Typing: Lipi Lekhika. Śivasūtras and pratyāhāras: ashtadhyayi.com. Fonts: Inter and Noto (SIL Open Font License)."),
      )
      .child(
        div()
          .mt_3()
          .text_lg()
          .font_weight(FontWeight::SEMIBOLD)
          .child("Where the works come from"),
      )
      .children(credits);
    div()
      .id("about-page")
      .size_full()
      .child(v_flex().items_center().child(page).overflow_y_scrollbar())
      .into_any_element()
  }

  /// No data: what is missing and where it is looked for.
  pub(crate) fn no_data(&self, error: &str, cx: &mut Context<Self>) -> AnyElement {
    let p: Palette = pal(cx);
    v_flex()
      .size_full()
      .items_center()
      .justify_center()
      .gap_3()
      .p_8()
      .child(
        Icon::new(IconName::TriangleAlert)
          .large()
          .text_color(p.amber),
      )
      .child(
        div()
          .text_xl()
          .font_weight(FontWeight::SEMIBOLD)
          .child("The dictionary data is missing"),
      )
      .child(
        v_flex()
          .text_sm()
          .text_color(p.muted_fg)
          .children(error.lines().map(|l| div().child(l.to_string()))),
      )
      .into_any_element()
  }
}
