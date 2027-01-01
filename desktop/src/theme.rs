//! Colours (the website's: paper and emerald, night blue and mint), fonts and icons.

use gpui_kit::assets::{Assets as ComponentAssets, icon_assets};
use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::{
  App, AssetSource, BoxShadow, Hsla, Result, SharedString, WindowAppearance, point, px, rgb,
};
use std::borrow::Cow;
use std::sync::{Arc, LazyLock};

pub const LATIN: &str = "Inter";
/// What Inter lacks: Greek with its accents (Monier-Williams), a few signs
pub const WIDE: &str = "Noto Sans";
pub const DEVA: &str = "Noto Sans Devanagari";
pub const KANNADA: &str = "Noto Sans Kannada";
pub const TAMIL: &str = "Noto Sans Tamil";

/// Signs the others lack (`scripts/symbols-font.py`)
pub const SYMBOLS: &str = "Sanskrit Tools Symbols";

// Each file has Latin letters too (Noto's "full" builds): on Linux GPUI passes over a face without
// an `m`, and would take the bold for the regular.
const FONTS: [&[u8]; 13] = [
  include_bytes!("../assets/fonts/SanskritToolsSymbols.ttf"),
  include_bytes!("../assets/fonts/Inter-Regular.ttf"),
  include_bytes!("../assets/fonts/Inter-Medium.ttf"),
  include_bytes!("../assets/fonts/Inter-SemiBold.ttf"),
  include_bytes!("../assets/fonts/Inter-Italic.ttf"),
  include_bytes!("../assets/fonts/Inter-SemiBoldItalic.ttf"),
  include_bytes!("../assets/fonts/NotoSans.ttf"),
  include_bytes!("../assets/fonts/NotoSansDevanagari.ttf"),
  include_bytes!("../assets/fonts/NotoSansDevanagari-Bold.ttf"),
  include_bytes!("../assets/fonts/NotoSansKannada.ttf"),
  include_bytes!("../assets/fonts/NotoSansKannada-Bold.ttf"),
  include_bytes!("../assets/fonts/NotoSansTamil.ttf"),
  include_bytes!("../assets/fonts/NotoSansTamil-Bold.ttf"),
];

icon_assets!(pub ExtraIcons, [
  Keyboard, KeyboardOff, LibraryBig, ScrollText, Sprout, Table2, Combine, TextSearch, Music, SunMoon,
  GitBranch, Sparkles, BookOpen, Clock, Maximize2, AArrowDown, AArrowUp, UnfoldHorizontal,
  HandHeart, RefreshCw, Download, Github, Globe, ExternalLink,
]);

/// The varṇamālā arch of the first screen (`scripts/arch-svg.py`)
pub const ARCH: &str = "app/arch.svg";
/// A soft light falling from above (a gradient of GPUI's only runs one way)
pub const GLOW: &str = "app/glow.svg";

pub struct AppAssets;

impl AssetSource for AppAssets {
  fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
    let own: Option<&'static [u8]> = match path {
      ARCH => Some(include_bytes!("../assets/arch.svg")),
      GLOW => Some(include_bytes!("../assets/glow.svg")),
      "app/icon.png" => Some(include_bytes!("../assets/icon.png")),
      "app/support/tsc-icon.png" => Some(include_bytes!("../assets/support/tsc-icon.png")),
      "app/support/upi.svg" => Some(include_bytes!("../assets/support/upi.svg")),
      "app/support/razorpay.svg" => Some(include_bytes!("../assets/support/razorpay.svg")),
      "app/support/razorpay-dark.svg" => {
        Some(include_bytes!("../assets/support/razorpay-dark.svg"))
      }
      "app/support/paypal.svg" => Some(include_bytes!("../assets/support/paypal.svg")),
      "app/support/patreon.svg" => Some(include_bytes!("../assets/support/patreon.svg")),
      "app/support/youtube.svg" => Some(include_bytes!("../assets/support/youtube.svg")),
      "app/support/contribute.svg" => Some(include_bytes!("../assets/support/contribute.svg")),
      crate::about::QR => Some(crate::about::qr_svg()),
      _ => None,
    };
    if let Some(bytes) = own {
      return Ok(Some(Cow::Borrowed(bytes)));
    }
    if let Some(bytes) = ExtraIcons.load(path)? {
      return Ok(Some(bytes));
    }
    ComponentAssets.load(path)
  }

  fn list(&self, path: &str) -> Result<Vec<SharedString>> {
    let mut paths = ComponentAssets.list(path)?;
    paths.extend(ExtraIcons.list(path)?);
    Ok(paths)
  }
}

/// The app icon, for the window (X11).
pub fn icon_rgba() -> Option<Arc<image::RgbaImage>> {
  static ICON: LazyLock<Option<Arc<image::RgbaImage>>> = LazyLock::new(|| {
    image::load_from_memory(include_bytes!("../assets/icon.png"))
      .ok()
      .map(|i| Arc::new(i.to_rgba8()))
  });
  ICON.clone()
}

/// Before the first window measures any text.
pub fn register_fonts(cx: &mut App) {
  if let Err(e) = cx
    .text_system()
    .add_fonts(FONTS.iter().map(|f| Cow::Borrowed(*f)).collect())
  {
    eprintln!("the bundled fonts could not be loaded: {e}");
  }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Look {
  #[default]
  System,
  Light,
  Dark,
}

impl Look {
  pub fn next(self) -> Look {
    match self {
      Look::System => Look::Light,
      Look::Light => Look::Dark,
      Look::Dark => Look::System,
    }
  }
  pub fn label(self) -> &'static str {
    match self {
      Look::System => "As the system",
      Look::Light => "Light",
      Look::Dark => "Dark",
    }
  }
}

/// The colours of the app's own pieces: the website's (`frontend/src/styles.css`).
#[derive(Clone, Copy)]
pub struct Palette {
  pub dark: bool,
  pub bg: Hsla,
  pub card: Hsla,
  /// Panels, dialogs, menus
  pub raised: Hsla,
  pub fg: Hsla,
  pub muted: Hsla,
  pub muted_fg: Hsla,
  pub border: Hsla,
  pub side: Hsla,
  pub primary: Hsla,
  pub primary_fg: Hsla,
  /// What the pointer is on
  pub hover: Hsla,
  pub saffron: Hsla,
  pub iris: Hsla,
  pub sky: Hsla,
  pub rose: Hsla,
  pub amber: Hsla,
  pub danger: Hsla,
}

pub fn palette(dark: bool) -> Palette {
  let c = |light: u32, night: u32| -> Hsla { rgb(if dark { night } else { light }).into() };
  let primary = c(0x007f35, 0x34d399);
  Palette {
    dark,
    bg: c(0xfaf9f5, 0x0c1021),
    card: c(0xffffff, 0x171c2e),
    raised: c(0xffffff, 0x1a1f32),
    fg: c(0x272e41, 0xdbe0e8),
    muted: c(0xf3f2ee, 0x212738),
    muted_fg: c(0x5e6573, 0x9aa2b1),
    border: c(0xe2e0d9, 0x32394b),
    side: c(0xf5f3ee, 0x14182a),
    primary,
    primary_fg: c(0xffffff, 0x00181a),
    hover: primary.opacity(if dark { 0.14 } else { 0.08 }),
    saffron: c(0xc86f13, 0xf6b254),
    iris: c(0x6e53c5, 0xb19df9),
    sky: c(0x0369a1, 0x7dd3fc),
    rose: c(0xbe123c, 0xfda4af),
    amber: c(0xb45309, 0xfcd34d),
    danger: c(0xb91c1c, 0xfca5a5),
  }
}

/// A soft shadow under what lies on the page (1) or over it (2).
pub fn shadow(level: u8, p: &Palette) -> Vec<BoxShadow> {
  let ink: Hsla = rgb(if p.dark { 0x03050d } else { 0x3a3524 }).into();
  let s = |y: f32, blur: f32, spread: f32, a: f32| BoxShadow {
    color: ink.opacity(if p.dark { a * 3. } else { a }),
    offset: point(px(0.), px(y)),
    blur_radius: px(blur),
    spread_radius: px(spread),
    inset: false,
  };
  if level == 1 {
    vec![s(1., 2., 0., 0.05), s(6., 16., -8., 0.1)]
  } else {
    vec![s(6., 18., -6., 0.14), s(24., 60., -16., 0.26)]
  }
}

pub fn pal(cx: &App) -> Palette {
  palette(Theme::global(cx).is_dark())
}

/// The colour of a kind of work (as on the website).
pub fn work_tone(kind: &str, p: &Palette) -> Hsla {
  match kind {
    "thesaurus" => p.iris,
    "dhatu_work" => p.amber,
    "sutra_commentary" => p.sky,
    "concordance" => p.rose,
    _ => p.primary,
  }
}

pub const BASE: f32 = 15.;

pub fn apply(look: Look, zoom: f32, cx: &mut App) {
  let dark = match look {
    Look::Light => false,
    Look::Dark => true,
    Look::System => matches!(
      cx.window_appearance(),
      WindowAppearance::Dark | WindowAppearance::VibrantDark
    ),
  };
  Theme::change(
    if dark {
      ThemeMode::Dark
    } else {
      ThemeMode::Light
    },
    None,
    cx,
  );
  let p = palette(dark);
  Theme::update(cx, |t| {
    t.font_family = LATIN.into();
    t.font_size = px(BASE * zoom);
    t.radius = px(8.);
    t.radius_lg = px(12.);
    t.background = p.bg;
    t.foreground = p.fg;
    t.muted = p.muted;
    t.muted_foreground = p.muted_fg;
    t.border = p.border;
    t.input = p.border;
    t.primary = p.primary;
    t.primary_foreground = p.primary_fg;
    t.ring = p.primary;
    t.caret = p.primary;
    t.accent = p.hover;
    t.accent_foreground = p.fg;
    t.popover = p.raised;
    t.popover_foreground = p.fg;
    t.selection = p.primary.opacity(0.25);
  });
  cx.refresh_windows();
}
