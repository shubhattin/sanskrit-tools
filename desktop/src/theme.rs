//! Colours (the website's: paper and emerald, night blue and mint), fonts and icons.

use gpui_kit::assets::{Assets as ComponentAssets, icon_assets};
use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::{App, AssetSource, Hsla, Result, SharedString, WindowAppearance, px, rgb};
use std::borrow::Cow;
use std::sync::{Arc, LazyLock};

pub const LATIN: &str = "Noto Sans";
pub const DEVA: &str = "Noto Sans Devanagari";
pub const KANNADA: &str = "Noto Sans Kannada";
pub const TAMIL: &str = "Noto Sans Tamil";

/// Signs the others lack (`scripts/symbols-font.py`)
pub const SYMBOLS: &str = "Sanskrit Tools Symbols";

// Each file has Latin letters too (Noto's "full" builds): on Linux GPUI passes over a face without
// an `m`, and would take the bold for the regular.
const FONTS: [&[u8]; 11] = [
  include_bytes!("../assets/fonts/SanskritToolsSymbols.ttf"),
  include_bytes!("../assets/fonts/NotoSans.ttf"),
  include_bytes!("../assets/fonts/NotoSansDevanagari.ttf"),
  include_bytes!("../assets/fonts/NotoSansKannada.ttf"),
  include_bytes!("../assets/fonts/NotoSansTamil.ttf"),
  include_bytes!("../assets/fonts/NotoSans-Bold.ttf"),
  include_bytes!("../assets/fonts/NotoSans-Italic.ttf"),
  include_bytes!("../assets/fonts/NotoSans-BoldItalic.ttf"),
  include_bytes!("../assets/fonts/NotoSansDevanagari-Bold.ttf"),
  include_bytes!("../assets/fonts/NotoSansKannada-Bold.ttf"),
  include_bytes!("../assets/fonts/NotoSansTamil-Bold.ttf"),
];

icon_assets!(pub ExtraIcons, [
  Keyboard, KeyboardOff, Library, ScrollText, Sprout, Table2, Combine, TextSearch, Music, SunMoon,
]);

pub struct AppAssets;

impl AssetSource for AppAssets {
  fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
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

/// The colours of the app's own pieces.
#[derive(Clone, Copy)]
pub struct Palette {
  pub bg: Hsla,
  pub card: Hsla,
  pub fg: Hsla,
  pub muted: Hsla,
  pub muted_fg: Hsla,
  pub border: Hsla,
  pub side: Hsla,
  pub primary: Hsla,
  pub primary_fg: Hsla,
  pub accent: Hsla,
  pub sky: Hsla,
  pub amber: Hsla,
  pub violet: Hsla,
  pub rose: Hsla,
  pub danger: Hsla,
}

pub fn palette(dark: bool) -> Palette {
  let c = |light: u32, night: u32| -> Hsla { rgb(if dark { night } else { light }).into() };
  Palette {
    bg: c(0xfaf9f6, 0x0e1120),
    card: c(0xffffff, 0x161a2d),
    fg: c(0x262b3f, 0xe3e6f0),
    muted: c(0xf1efea, 0x1d2238),
    muted_fg: c(0x646a7d, 0x99a1b8),
    border: c(0xe3e0d8, 0x2a3049),
    side: c(0xf4f2ec, 0x0b0e1a),
    primary: c(0x15803d, 0x34d399),
    primary_fg: c(0xffffff, 0x06281c),
    accent: c(0xdff3e6, 0x17382f),
    sky: c(0x0369a1, 0x7dd3fc),
    amber: c(0xb45309, 0xfcd34d),
    violet: c(0x6d28d9, 0xc4b5fd),
    rose: c(0xbe123c, 0xfda4af),
    danger: c(0xb91c1c, 0xfca5a5),
  }
}

pub fn pal(cx: &App) -> Palette {
  palette(Theme::global(cx).is_dark())
}

/// The colour of a kind of work (as on the website).
pub fn work_tone(kind: &str, p: &Palette) -> Hsla {
  match kind {
    "thesaurus" => p.violet,
    "dhatu_work" => p.amber,
    "sutra_commentary" => p.sky,
    "concordance" => p.rose,
    _ => p.primary,
  }
}

pub const BASE: f32 = 16.;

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
    t.accent = p.accent;
    t.accent_foreground = p.fg;
    t.popover = p.card;
    t.popover_foreground = p.fg;
    t.selection = p.primary.opacity(0.25);
  });
  cx.refresh_windows();
}
