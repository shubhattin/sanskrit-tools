//! Sanskrit Tools for the desktop: the dictionaries and the grammar tools of the website, offline.
//!
//! `sanskrit-tools [word]` opens (with a search); `--open <kind>:<text>` opens another screen
//! (`en`, `split`, `join`, `cheda`, `chandas`, `noun`, `sutra`, `dhatu`, `work`), and each
//! `--over <kind>:<text>` one over it, as a link would (`word`, `derive` too); `--check` reads the
//! data without a window and says whether all is well (the release builds run it).
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod about;
mod app;
mod blocks;
mod chrome;
mod config;
mod layers;
mod rich;
mod screens;
mod theme;
mod typing;
mod ui;
#[cfg(test)]
mod ui_tests;
mod update;

use dict_store::Store;
use dict_store::page::{self, Block, DhatuTab, Route};
use gpui_kit::{
  AppContext as _, Bounds, KeyBinding, QuitMode, TitlebarOptions, WindowBounds, WindowDecorations,
  WindowOptions, px, size,
};
use sans_dict::vidyut::prakriya::{LingaId, VacanaId, VibhaktiId, WordSpec};

pub const NAME: &str = "Sanskrit Tools";
pub const WEBSITE: &str = "https://tools.thesanskritchannel.org";
pub const SOURCE: &str = "https://github.com/shubhattin/sanskrit-tools";

/// The screen the command line asks for.
fn asked(args: &[String], store: Option<&Store>) -> Route {
  match args.iter().position(|a| a == "--open") {
    Some(i) => named(args.get(i + 1).map_or("", |s| s), store),
    None => match args.iter().position(|a| !a.starts_with("--")) {
      Some(i) if i == 0 || args[i - 1] != "--over" => Route::search(args[i].clone()),
      _ => Route::Home,
    },
  }
}

/// A screen by name: `sutra:6.1.077`.
fn named(spec: &str, store: Option<&Store>) -> Route {
  let (kind, text) = spec.split_once(':').unwrap_or((spec, ""));
  let text = text.to_string();
  match kind {
    "sa" => Route::search(text),
    "en" => Route::Search {
      q: text,
      english: true,
    },
    "split" => Route::Split(text),
    "join" => Route::Join(text),
    "cheda" => Route::Cheda(text),
    "chandas" => Route::Chandas(text),
    "noun" => Route::noun(&text, LingaId::Pum),
    "word" => Route::word(text),
    "derive" => {
      let spec = WordSpec::Subanta {
        stem: page::stem_of(&text),
        linga: LingaId::Pum,
        vibhakti: VibhaktiId::Trtiya,
        vacana: VacanaId::Eka,
      };
      Route::derive(spec, None)
    }
    "sutra" => Route::sutra(text),
    "shivasutras" => Route::Shivasutras,
    "pratyaharas" => Route::Pratyaharas,
    "works" => Route::Works,
    "about" => Route::About,
    "dhatu" => store
      .and_then(|s| s.dhatu_by_number(&text).ok().flatten())
      .map_or(Route::Home, Route::dhatu),
    "krdanta" => match store
      .and_then(|s| s.dhatu_by_number(&text).ok().flatten())
      .map(Route::dhatu)
    {
      Some(Route::Dhatu { id, prayoga, .. }) => Route::Dhatu {
        id,
        tab: DhatuTab::Krdanta,
        prayoga,
        sanadi: vec![],
        upasargas: vec![],
        work: None,
        mark: None,
      },
      _ => Route::Home,
    },
    "work" => {
      let (slug, q) = text.split_once('/').unwrap_or((&text, ""));
      let found = store.and_then(|s| {
        let d = s.dictionary_by_slug(slug)?;
        Some(Route::Work {
          dict: d.id,
          seq: s.browse_jump(d.id, q).ok().flatten().unwrap_or(0),
        })
      });
      found.unwrap_or(Route::Works)
    }
    _ => Route::Home,
  }
}

/// `--check`: one screen of each kind, no window.
fn check() -> Result<String, String> {
  let s = Store::open_default().map_err(|e| e.to_string())?;
  let args = |spec: &str| vec!["--open".to_string(), spec.to_string()];
  for spec in [
    "sa:धर्म",
    "sa:रामेण",
    "en:fire",
    "split:रामश्चैव",
    "join:न इति",
    "cheda:रामश्चैव गच्छति",
    "chandas:धर्मक्षेत्रे कुरुक्षेत्रे समवेता युयुत्सवः",
    "noun:राम",
    "sutra:1.1.001",
    "dhatu:01.0001",
    "krdanta:01.0001",
    "work:mw/अग्नि",
  ] {
    let route = asked(&args(spec), Some(&s));
    let p = page::load(&s, &route, None);
    if p.blocks.len() < 2 && !matches!(route, Route::Work { .. }) || p.blocks.is_empty() {
      return Err(format!("{spec}: nothing found"));
    }
    if let Some(Block::Error(e)) = p.blocks.iter().find(|b| matches!(b, Block::Error(_))) {
      return Err(format!("{spec}: {e}"));
    }
  }
  Ok(format!(
    "data {} in {}: {} works, all screens load",
    s.data_version(),
    s.dir().display(),
    s.dictionaries().len()
  ))
}

/// Cmd on macOS, Ctrl elsewhere.
macro_rules! main_key {
  ($k:literal) => {
    if cfg!(target_os = "macos") {
      concat!("cmd-", $k)
    } else {
      concat!("ctrl-", $k)
    }
  };
}

fn shortcuts() -> Vec<KeyBinding> {
  use app::*;
  vec![
    KeyBinding::new(main_key!("k"), FocusSearch, None),
    KeyBinding::new(main_key!("f"), FocusSearch, None),
    KeyBinding::new(main_key!("="), ZoomIn, None),
    KeyBinding::new(main_key!("+"), ZoomIn, None),
    KeyBinding::new(main_key!("-"), ZoomOut, None),
    KeyBinding::new(main_key!("0"), ZoomReset, None),
    KeyBinding::new(main_key!("q"), Quit, None),
    KeyBinding::new(main_key!("["), Back, None),
    KeyBinding::new(main_key!("]"), Forward, None),
    KeyBinding::new("alt-left", Back, None),
    KeyBinding::new("alt-right", Forward, None),
    KeyBinding::new("alt-up", Previous, None),
    KeyBinding::new("alt-down", Next, None),
    KeyBinding::new("escape", Close, None),
  ]
}

fn main() {
  let args: Vec<String> = std::env::args().skip(1).collect();
  if args.iter().any(|a| a == "--version") {
    println!("{NAME} {}", env!("CARGO_PKG_VERSION"));
    return;
  }
  if args.iter().any(|a| a == "--check") {
    match check() {
      Ok(m) => println!("ok: {m}"),
      Err(e) => {
        eprintln!("failed: {e}");
        std::process::exit(1);
      }
    }
    return;
  }

  let app = gpui_kit::application()
    .with_assets(theme::AppAssets)
    .with_quit_mode(QuitMode::LastWindowClosed);
  app.run(move |cx| {
    gpui_kit::init(cx);
    theme::register_fonts(cx);
    let config = config::Config::load();
    theme::apply(config.look, config.zoom, cx);

    cx.bind_keys(shortcuts());
    cx.on_action(|_: &app::Quit, cx| cx.quit());
    #[cfg(target_os = "macos")]
    cx.set_menus(
      [gpui_kit::Menu::new(NAME).items([gpui_kit::MenuItem::action(
        format!("Quit {NAME}"),
        app::Quit,
      )])],
    );

    let (w, h) = cx
      .primary_display()
      .map(|d| {
        let s = d.bounds().size;
        (
          (f32::from(s.width) * 0.9).min(1240.),
          (f32::from(s.height) * 0.9).min(820.),
        )
      })
      .unwrap_or((1240., 820.));
    let options = WindowOptions {
      window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
        None,
        size(px(w), px(h)),
        cx,
      ))),
      titlebar: Some(TitlebarOptions {
        title: Some(NAME.into()),
        ..Default::default()
      }),
      window_min_size: Some(size(px(720.), px(480.))),
      app_id: Some("sanskrit-tools".into()),
      icon: theme::icon_rgba(),
      window_decorations: Some(WindowDecorations::Server),
      ..Default::default()
    };
    let opened = gpui_kit::open_window(options, cx, |window, cx| {
      cx.new(|cx| {
        let store = Store::open_default();
        let route = asked(&args, store.as_ref().ok());
        let over = args.windows(2).filter(|a| a[0] == "--over");
        let over: Vec<Route> = over.map(|a| named(&a[1], store.as_ref().ok())).collect();
        let mut app = app::AppView::new(store, config, route, window, cx);
        if args
          .windows(2)
          .any(|a| a[0] == "--open" && a[1] == "support:")
        {
          app.open_support(cx);
        }
        for r in over {
          app.follow(app.top(), r, window, cx);
        }
        app
      })
    });
    if let Err(e) = opened {
      eprintln!("the window could not be opened: {e}");
      std::process::exit(1);
    }
    cx.activate(true);
  });
}

#[cfg(test)]
mod tests {
  use super::*;

  /// A shortcut GPUI cannot read would end the app as it starts.
  #[test]
  fn shortcuts_are_valid() {
    assert!(!shortcuts().is_empty());
  }

  #[test]
  fn command_line() {
    let open = |a: &[&str]| asked(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>(), None);
    assert_eq!(open(&[]), Route::Home);
    assert_eq!(open(&["धर्म"]), Route::search("धर्म"));
    assert_eq!(
      open(&["--open", "en:son of"]),
      Route::Search {
        q: "son of".into(),
        english: true
      }
    );
    assert_eq!(open(&["--open", "nonsense"]), Route::Home);
  }
}
