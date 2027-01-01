//! The About dialog: the version and the update check, links, how to support The Sanskrit
//! Channel (as on its other sites), and who made what the app is made of. And the notice of a
//! newer version.

use crate::app::AppView;
use crate::layers::tick;
use crate::rich;
use crate::screens::columns;
use crate::theme::{Palette, pal, shadow, work_tone};
use crate::ui::*;
use crate::update::{self, Status};
use gpui_kit::assets::IconName;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
  Animation, AnimationExt as _, AnyElement, ClickEvent, Context, FontWeight,
  InteractiveElement as _, IntoElement, ParentElement as _, StatefulInteractiveElement as _,
  Styled as _, Window, div, img, linear_color_stop, linear_gradient, px, relative,
};
use std::sync::LazyLock;
use std::time::Duration;

const UPI_ID: &str = "thesanskritchannel@okicici";
const UPI_LINK: &str = "upi://pay?pa=thesanskritchannel@okicici&pn=The%20Sanskrit%20Channel&cu=INR";
/// The asset of the UPI link's QR code
pub const QR: &str = "app/support/upi-qr.svg";

/// The QR code of the UPI link, black on white (the channel's mark goes over its middle: the
/// highest error correction keeps it readable).
pub fn qr_svg() -> &'static [u8] {
  static SVG: LazyLock<Vec<u8>> = LazyLock::new(|| {
    use qrcode::render::svg;
    let code = qrcode::QrCode::with_error_correction_level(UPI_LINK, qrcode::EcLevel::H)
      .expect("a short link fits a QR code");
    let image = code
      .render::<svg::Color>()
      .min_dimensions(320, 320)
      .dark_color(svg::Color("#000000"))
      .light_color(svg::Color("#ffffff"))
      .build();
    image.into_bytes()
  });
  &SVG
}

/// Which of the two dialogs is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dialog {
  About,
  Support,
}

/// What the app is made with: (name, what for, where).
const MADE_WITH: [(&str, &str, &str); 10] = [
  (
    "vidyut",
    "Ambuda's grammar: derivations, declension, sandhi, meter, word analysis",
    "https://github.com/ambuda-org/vidyut",
  ),
  (
    "Lipi Lekhika",
    "Typing Devanagari in Latin letters: dharma → धर्म",
    "https://lipilekhika.in",
  ),
  (
    "ashtadhyayi.com",
    "The sūtras and their commentaries, the Dhātupāṭha, Śivasūtras, declensions",
    "https://ashtadhyayi.com",
  ),
  (
    "Cologne Digital Sanskrit Dictionaries",
    "Monier-Williams, Apte, Macdonell, Vācaspatyam and more",
    "https://www.sanskrit-lexicon.uni-koeln.de",
  ),
  (
    "indic-dict",
    "The StarDict and Babylon editions of many dictionaries",
    "https://github.com/indic-dict",
  ),
  (
    "IndoWordNet",
    "Sanskrit, Hindi and English word senses (IIT Bombay)",
    "https://www.cfilt.iitb.ac.in/indowordnet/",
  ),
  (
    "The Sanskrit Heritage Site",
    "Inflection tables of stems and roots (Gérard Huet, INRIA)",
    "https://sanskrit.inria.fr",
  ),
  (
    "GPUI and gpui-kit",
    "The window, from the Zed editor's makers and Longbridge",
    "https://www.gpui.rs",
  ),
  (
    "SQLite",
    "The dictionaries on this computer",
    "https://sqlite.org",
  ),
  (
    "Inter and Noto",
    "The fonts (SIL Open Font License)",
    "https://fonts.google.com/noto",
  ),
];

impl AppView {
  pub(crate) fn open_about(&mut self, cx: &mut Context<Self>) {
    self.open_dialog(Dialog::About, cx)
  }

  pub(crate) fn open_support(&mut self, cx: &mut Context<Self>) {
    self.open_dialog(Dialog::Support, cx)
  }

  fn open_dialog(&mut self, d: Dialog, cx: &mut Context<Self>) {
    self.about = Some(d);
    self.popup = None;
    cx.notify();
  }

  /// A newer version to tell of, unless the reader said not to.
  pub(crate) fn newer(&self) -> Option<&update::Release> {
    let newer = self.config.update.as_ref()?.newer.as_ref()?;
    let newest = update::current().to_string();
    let told = self.config.update_dismissed.as_deref() == Some(newer.version.as_str());
    (!told && newer.version != newest).then_some(newer)
  }

  /// The About dialog over everything, when it is open.
  pub(crate) fn about_dialog(&self, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
    let kind = self.about?;
    let p = pal(cx);
    let z = self.config.zoom;
    let size = window.viewport_size();
    let (w, h) = (f32::from(size.width), f32::from(size.height));
    if kind == Dialog::Support {
      let card = (w - 48.).min(340. * z);
      let front = div()
        .id("support-dialog")
        .relative()
        .rounded(px(16.))
        .bg(p.raised)
        .shadow(shadow(2, &p))
        .child(self.support_card(card, &p, cx))
        .child(
          div().absolute().top(px(8.)).right(px(8.)).child(
            icon_button("support-close", IconName::Close, &p)
              .tooltip(tip("Close (Esc)"))
              .on_click(cx.listener(|this, _, _, cx| {
                this.about = None;
                cx.notify();
              })),
          ),
        )
        .with_animation(
          "support-in",
          Animation::new(Duration::from_millis(160)).with_easing(gpui_kit::ease_out_quint()),
          |d, t| d.opacity(0.2 + 0.8 * t).mt(px((1. - t) * 14.)),
        );
      return Some(self.shade(front.into_any_element(), &p, cx));
    }
    let wide = (w - 48.).min(1080. * z);
    let room = wide - 56.;
    // the support card beside the rest, when there is room for both
    let two = room >= 760. * z;
    let card = 300. * z;
    let main = if two { room - card - 24. } else { room };
    let body = h_flex()
      .items_start()
      .gap_6()
      .when(!two, |d| d.flex_col())
      .child(
        v_flex()
          .w(px(main))
          .flex_none()
          .gap_6()
          .child(self.about_head(&p, cx))
          .child(self.update_card(&p, cx))
          .child(self.links(&p, cx))
          .when(!two, |d| {
            d.child(self.support_card(card.max(main.min(360.)), &p, cx))
          })
          .child(self.made_with(main, &p, cx))
          .child(self.works_credits(main, &p)),
      )
      .when(two, |d| d.child(self.support_card(card, &p, cx)));
    let panel = v_flex()
      .id("about")
      .occlude()
      .w(px(wide))
      .h(px((h - 48.).min(840. * z)))
      .rounded(px(18.))
      .bg(p.raised)
      .border_1()
      .border_color(p.border)
      .shadow(shadow(2, &p))
      .child(
        h_flex()
          .flex_none()
          .h(px(44. * z))
          .pl_5()
          .pr_2()
          .rounded_t(px(17.))
          .border_b_1()
          .border_color(p.border)
          .bg(linear_gradient(
            100.,
            linear_color_stop(p.primary.opacity(0.09), 0.),
            linear_color_stop(p.saffron.opacity(0.07), 1.),
          ))
          .child(
            div()
              .flex_1()
              .text_size(px(13.))
              .font_weight(FontWeight::MEDIUM)
              .text_color(p.muted_fg)
              .child("About"),
          )
          .child(
            icon_button("about-close", IconName::Close, &p)
              .tooltip(tip("Close (Esc)"))
              .on_click(cx.listener(|this, _, _, cx| {
                this.about = None;
                cx.notify();
              })),
          ),
      )
      .child(
        div()
          .id("about-body")
          .flex_1()
          .min_h_0()
          .child(div().px_7().py_6().child(body).overflow_y_scrollbar()),
      )
      .with_animation(
        "about-in",
        Animation::new(Duration::from_millis(160)).with_easing(gpui_kit::ease_out_quint()),
        |d, t| d.opacity(0.2 + 0.8 * t).mt(px((1. - t) * 14.)),
      );
    Some(self.shade(panel.into_any_element(), &p, cx))
  }

  /// A dialog over a dimmed window; a click beside it closes it.
  fn shade(&self, front: AnyElement, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
    div()
      .id("about-back")
      .occlude()
      .absolute()
      .inset_0()
      .flex()
      .items_center()
      .justify_center()
      .bg(gpui_kit::black().opacity(if p.dark { 0.55 } else { 0.25 }))
      .on_click(cx.listener(|this, _, _, cx| {
        this.about = None;
        cx.notify();
      }))
      .child(
        div()
          .id("about-front")
          .on_click(|_, _, cx| cx.stop_propagation())
          .child(front),
      )
      .into_any_element()
  }

  fn about_head(&self, p: &Palette, _cx: &mut Context<Self>) -> AnyElement {
    let data = self.store.as_ref().map(|s| {
      format!(
        "Data version {} · {} works · in {}",
        s.data_version(),
        s.dictionaries().len(),
        s.dir().display()
      )
    });
    h_flex()
      .gap_4()
      .child(
        img("app/icon.png")
          .size(px(64. * self.config.zoom))
          .flex_none()
          .rounded(px(16.)),
      )
      .child(
        v_flex()
          .min_w_0()
          .gap_0p5()
          .child(
            h_flex()
              .gap_2p5()
              .items_baseline()
              .child(
                div()
                  .text_size(px(24.))
                  .font_weight(FontWeight::SEMIBOLD)
                  .child(crate::NAME),
              )
              .child(deva("संस्कृतसाधनानि").text_color(p.muted_fg)),
          )
          .child(
            h_flex()
              .gap_2()
              .flex_wrap()
              .child(badge(
                format!("Version {}", env!("CARGO_PKG_VERSION")),
                p.primary,
              ))
              .child(badge("Experimental", p.saffron)),
          )
          .children(data.map(|d| {
            div()
              .pt_1()
              .text_size(px(12.))
              .text_color(p.muted_fg)
              .child(rich::text(d))
          })),
      )
      .into_any_element()
  }

  fn update_card(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
    let newer = self.config.update.as_ref().and_then(|c| c.newer.clone());
    let checking = self.update_status == Status::Checking;
    let (line, tone) = match (&self.update_status, &newer, &self.config.update) {
      (Status::Checking, ..) => ("Checking…".to_string(), p.muted_fg),
      (_, Some(n), _) => (format!("Version {} is available.", n.version), p.primary),
      (Status::Failed(why), ..) => (format!("Could not check: {why}."), p.danger),
      (_, None, Some(_)) => ("This is the latest version.".to_string(), p.muted_fg),
      (_, None, None) => ("Not checked yet.".to_string(), p.muted_fg),
    };
    let auto = self.config.check_updates;
    surface(p)
      .px_4()
      .py_3()
      .flex()
      .flex_col()
      .gap_2()
      .child(
        h_flex()
          .gap_3()
          .flex_wrap()
          .child(
            div()
              .flex_1()
              .min_w(px(200.))
              .text_sm()
              .text_color(tone)
              .font_weight(FontWeight::MEDIUM)
              .child(line),
          )
          .children(newer.map(|n| {
            let url = n.url.clone();
            main_button("download", "Download", p)
              .flex()
              .items_center()
              .gap_1p5()
              .on_click(move |_, _, cx| cx.open_url(&url))
          }))
          .child(
            action(
              "check-now",
              IconName::RefreshCw,
              if checking {
                "Checking…"
              } else {
                "Check for updates"
              },
              p,
            )
            .when(checking, |d| d.opacity(0.6))
            .on_click(cx.listener(|this, _, _, cx| this.check_updates(true, cx))),
          ),
      )
      .child(
        h_flex()
          .id("auto-check")
          .cursor_pointer()
          .gap_2()
          .text_size(px(12.5))
          .text_color(p.muted_fg)
          .child(tick(auto, p))
          .child("Check for updates automatically")
          .on_click(cx.listener(move |this, _, _, cx| {
            this.config.check_updates = !auto;
            this.settings_changed(cx);
            if !auto {
              this.check_updates(false, cx);
            }
          })),
      )
      .into_any_element()
  }

  fn links(&self, p: &Palette, _cx: &mut Context<Self>) -> AnyElement {
    let links: [(IconName, &str, String); 5] = [
      (IconName::Globe, "The website", crate::WEBSITE.into()),
      (IconName::Github, "Source code", crate::SOURCE.into()),
      (
        IconName::Download,
        "All releases",
        format!("{}/releases", crate::SOURCE),
      ),
      (
        IconName::ExternalLink,
        "The Sanskrit Channel",
        "https://www.thesanskritchannel.org/".into(),
      ),
      (
        IconName::ExternalLink,
        "YouTube",
        "https://www.youtube.com/@TheSanskritChannel".into(),
      ),
    ];
    h_flex()
      .gap_2()
      .flex_wrap()
      .children(links.into_iter().enumerate().map(|(i, (icon, name, url))| {
        chip(("about-link", i), false, p)
          .text_color(p.primary)
          .child(Icon::new(icon).xsmall())
          .child(name)
          .on_click(move |_, _, cx| cx.open_url(&url))
      }))
      .into_any_element()
  }

  fn support_card(&self, w: f32, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
    let z = self.config.zoom;
    let way = |id: &'static str,
               icon: &'static str,
               iw: f32,
               ih: f32,
               t: &'static str,
               url: &'static str| {
      let c = p.primary;
      h_flex()
        .id(id)
        .cursor_pointer()
        .justify_center()
        .gap_2()
        .px_2()
        .py_1()
        .rounded(px(8.))
        .text_size(px(13.5))
        .text_color(c)
        .hover(move |s| s.bg(c.opacity(0.08)))
        .child(
          // (Patreon's mark is black: on a white tile it shows in the dark too)
          div()
            .flex_none()
            .rounded(px(3.))
            .when(icon.contains("patreon"), |d| {
              d.bg(gpui_kit::white()).p(px(1.))
            })
            .child(img(icon).w(px(iw)).h(px(ih))),
        )
        .child(t)
        .on_click(move |_, _, cx| cx.open_url(url))
    };
    let heading = |t: &'static str| {
      div()
        .text_size(px(11.5))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(p.muted_fg)
        .child(t.to_uppercase())
    };
    let qr = 164. * z;
    let razorpay = if p.dark {
      "app/support/razorpay-dark.svg"
    } else {
      "app/support/razorpay.svg"
    };
    let _ = cx;
    v_flex()
      .w(px(w))
      .flex_none()
      .gap_3()
      .px_4()
      .py_4()
      .rounded(px(16.))
      .border_1()
      .border_color(p.saffron.opacity(0.3))
      .bg(linear_gradient(
        160.,
        linear_color_stop(p.saffron.opacity(if p.dark { 0.1 } else { 0.08 }), 0.),
        linear_color_stop(p.card, 0.55),
      ))
      .shadow(shadow(1, p))
      .child(
        v_flex()
          .items_center()
          .child(
            h_flex()
              .gap_2()
              .child(
                gpui_kit::svg()
                  .path("app/support/contribute.svg")
                  .size(px(22.))
                  .text_color(p.rose),
              )
              .child(
                div()
                  .text_lg()
                  .font_weight(FontWeight::BOLD)
                  .text_color(p.saffron)
                  .child("Support Our Projects"),
              ),
          )
          .child(
            div()
              .text_size(px(13.))
              .font_weight(FontWeight::MEDIUM)
              .text_color(p.saffron)
              .child("Pay as you wish"),
          ),
      )
      .child(heading("One-time contributions"))
      .child(
        h_flex()
          .id("upi")
          .cursor_pointer()
          .justify_center()
          .gap_1p5()
          .text_size(px(13.5))
          .child(img("app/support/upi.svg").size(px(22.)))
          .child("UPI:")
          .child(
            div()
              .font_weight(FontWeight::MEDIUM)
              .text_color(p.primary)
              .child(UPI_ID),
          )
          .tooltip(tip("Copy the UPI ID"))
          .on_click(cx.listener(|this, _, _, cx| {
            cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(UPI_ID.into()));
            this.upi_copied = true;
            cx.notify();
          })),
      )
      .when(self.upi_copied, |d| {
        d.child(
          div()
            .text_center()
            .text_size(px(11.5))
            .text_color(p.primary)
            .child("Copied"),
        )
      })
      .child(
        h_flex().justify_center().child(
          div()
            .relative()
            .size(px(qr + 10.))
            .p(px(5.))
            .rounded(px(10.))
            .bg(gpui_kit::white())
            .border_1()
            .border_color(p.border)
            .child(img(QR).size(px(qr)))
            .child(
              div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .child(
                  div()
                    .size(px(44.))
                    .p(px(3.))
                    .rounded_full()
                    .bg(gpui_kit::white())
                    .shadow(shadow(1, p))
                    .child(img("app/support/tsc-icon.png").size_full().rounded_full()),
                ),
            ),
        ),
      )
      .child(way(
        "razorpay",
        razorpay,
        74.,
        15.6,
        "rzp.com/thesanskritchannel",
        "https://pages.razorpay.com/thesanskritchannel",
      ))
      .child(way(
        "paypal",
        "app/support/paypal.svg",
        26.,
        15.,
        "paypal.me/thesanskritchannel",
        "https://www.paypal.me/thesanskritchannel",
      ))
      .child(div().pt_1().child(heading("Monthly memberships")))
      .child(way(
        "patreon",
        "app/support/patreon.svg",
        18.,
        18.,
        "Join on Patreon",
        "https://www.patreon.com/thesanskritchannel",
      ))
      .child(way(
        "youtube-join",
        "app/support/youtube.svg",
        24.,
        17.,
        "Join on YouTube",
        "https://www.youtube.com/channel/UCqFg6QnwgtVHo1iFgpxrx-A/join",
      ))
      .into_any_element()
  }

  fn made_with(&self, room: f32, p: &Palette, _cx: &mut Context<Self>) -> AnyElement {
    let z = self.config.zoom;
    let n = columns(room, 230. * z, 3);
    let w = ((room - 10. * (n as f32 - 1.)) / n as f32).floor();
    v_flex()
      .gap_2p5()
      .child(section_title("Made with", p))
      .child(h_flex().items_stretch().flex_wrap().gap(px(10.)).children(
        MADE_WITH.iter().enumerate().map(|(i, (name, what, url))| {
          let edge = p.primary.opacity(0.45);
          let url = *url;
          surface(p)
            .id(("made-with", i))
            .cursor_pointer()
            .w(px(w))
            .px_3()
            .py_2p5()
            .hover(move |s| s.border_color(edge))
            .child(
              h_flex()
                .gap_1p5()
                .child(
                  div()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(*name),
                )
                .child(
                  Icon::new(IconName::ExternalLink)
                    .xsmall()
                    .text_color(p.muted_fg),
                ),
            )
            .child(
              div()
                .pt_0p5()
                .text_size(px(12.5))
                .line_height(relative(1.5))
                .text_color(p.muted_fg)
                .child(rich::text(*what)),
            )
            .tooltip(tip(url))
            .on_click(move |_: &ClickEvent, _, cx| cx.open_url(url))
        }),
      ))
      .into_any_element()
  }

  fn works_credits(&self, room: f32, p: &Palette) -> AnyElement {
    let z = self.config.zoom;
    let n = columns(room, 250. * z, 3);
    let w = ((room - 10. * (n as f32 - 1.)) / n as f32).floor();
    let works = self.store.iter().flat_map(|s| s.dictionaries());
    v_flex()
      .gap_2p5()
      .child(section_title("The works", p))
      .child(
        h_flex()
          .items_stretch()
          .flex_wrap()
          .gap(px(10.))
          .children(works.map(|d| {
            let tone = work_tone(&d.kind, p);
            let from = d
              .attribution
              .as_deref()
              .map(dict_store::markup::plain)
              .unwrap_or_default();
            v_flex()
              .w(px(w))
              .gap_1()
              .px_3()
              .py_2p5()
              .rounded(px(12.))
              .bg(p.card)
              .border_1()
              .border_color(p.border)
              .child(h_flex().child(badge(d.short_name.clone(), tone)))
              .child(
                div()
                  .text_size(px(13.))
                  .font_weight(FontWeight::MEDIUM)
                  .line_height(relative(1.4))
                  .child(rich::text(d.name.clone())),
              )
              .when(!from.is_empty(), |x| {
                x.child(
                  div()
                    .text_size(px(12.))
                    .line_height(relative(1.5))
                    .text_color(p.muted_fg)
                    .child(rich::text(from)),
                )
              })
          })),
      )
      .into_any_element()
  }

  /// The notice of a newer version, at the foot of the window.
  pub(crate) fn update_notice(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
    let n = self.newer()?.clone();
    let p = pal(cx);
    let (url, version) = (n.url.clone(), n.version.clone());
    Some(
      div()
        .absolute()
        .bottom(px(18.))
        .right(px(18.))
        .child(
          h_flex()
            .id("update-notice")
            .occlude()
            .gap_3()
            .pl_3p5()
            .pr_2()
            .py_2()
            .rounded(px(14.))
            .bg(p.raised)
            .border_1()
            .border_color(p.primary.opacity(0.35))
            .shadow(shadow(2, &p))
            .child(
              div()
                .size(px(30.))
                .rounded_full()
                .bg(p.primary.opacity(0.12))
                .flex()
                .items_center()
                .justify_center()
                .child(Icon::new(IconName::Download).small().text_color(p.primary)),
            )
            .child(
              v_flex()
                .child(
                  div()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(format!("Version {} is available", n.version)),
                )
                .child(
                  div()
                    .text_size(px(12.))
                    .text_color(p.muted_fg)
                    .child(format!("Now {}", env!("CARGO_PKG_VERSION"))),
                ),
            )
            .child(
              main_button("notice-download", "Download", &p)
                .on_click(move |_, _, cx| cx.open_url(&url)),
            )
            .child(
              icon_button("notice-dismiss", IconName::Close, &p)
                .tooltip(tip("Dismiss"))
                .on_click(cx.listener(move |this, _, _, cx| {
                  this.config.update_dismissed = Some(version.clone());
                  this.settings_changed(cx);
                })),
            )
            .with_animation(
              "notice-in",
              Animation::new(Duration::from_millis(220)).with_easing(gpui_kit::ease_out_quint()),
              |d, t| d.opacity(t).mb(px((1. - t) * -16.)),
            ),
        )
        .into_any_element(),
    )
  }

  // ---- asking ----

  /// Asks now (`asked`: by the reader), or when the last answer is due, and then again and again.
  pub(crate) fn check_updates(&mut self, asked: bool, cx: &mut Context<Self>) {
    if self.update_status == Status::Checking || (!asked && !self.config.check_updates) {
      return;
    }
    let first = if asked {
      Duration::ZERO
    } else {
      update::due_in(self.config.update.as_ref())
    };
    self.update_task = Some(cx.spawn(async move |this, cx| {
      let mut wait = first;
      let mut failures = 0u32;
      loop {
        cx.background_executor().timer(wait).await;
        let go = this.update(cx, |this, cx| {
          let go = asked || this.config.check_updates;
          if go {
            this.update_status = Status::Checking;
            cx.notify();
          }
          go
        });
        if !go.unwrap_or(false) {
          break;
        }
        let answer = cx
          .background_executor()
          .spawn(async { update::ask() })
          .await;
        let next = this.update(cx, |this, cx| {
          let next = match answer {
            Ok(newer) => {
              failures = 0;
              this.config.update = Some(update::Checked {
                at: update::now(),
                newer,
              });
              this.update_status = Status::Idle;
              this.save_settings(cx);
              update::EVERY
            }
            Err(f) => {
              failures += 1;
              this.update_status = Status::Failed(f.why);
              f.wait.unwrap_or_else(|| update::backoff(failures))
            }
          };
          cx.notify();
          next
        });
        match next {
          Ok(n) => wait = n,
          Err(_) => break,
        }
      }
    }));
    cx.notify();
  }
}

fn section_title(t: &'static str, _p: &Palette) -> AnyElement {
  div()
    .text_lg()
    .font_weight(FontWeight::SEMIBOLD)
    .child(t)
    .into_any_element()
}
