//! The window without a screen: every kind of screen is drawn, and the search bar is used as a
//! reader does. What is drawn from the data needs the data (`desktop/data`): without it, the
//! window says what is missing, and that is drawn too.

use crate::app::{AppView, Back};
use crate::{asked, config, theme};
use dict_store::Store;
use dict_store::page::Route;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext, WindowOptions};

fn open(cx: &mut TestAppContext, spec: &str) -> Option<(AnyWindowHandle, Entity<AppView>)> {
  cx.executor().allow_parking();
  let store = Store::open_default();
  let (has, route) = (
    store.is_ok(),
    asked(&["--open".into(), spec.into()], store.as_ref().ok()),
  );
  let opened = cx.update(|cx| {
    gpui_kit::init(cx);
    theme::register_fonts(cx);
    theme::apply(theme::Look::Light, 1., cx);
    cx.bind_keys(crate::shortcuts());
    gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
      cx.new(|cx| AppView::new(store, config::Config::default(), route, window, cx))
    })
    .unwrap()
  });
  settle(cx, opened.0);
  has.then_some(opened)
}

fn settle(cx: &mut TestAppContext, w: AnyWindowHandle) {
  for _ in 0..3 {
    cx.run_until_parked();
    cx.update_window(w, |_, window, cx| window.render_frame(cx))
      .unwrap();
  }
}

#[gpui_kit::test]
fn every_screen_is_drawn(cx: &mut TestAppContext) {
  let Some((w, view)) = open(cx, "home") else {
    return;
  };
  for spec in [
    "sa:धर्म",
    "sa:रामेण",
    "en:fire",
    "sa:yudhisthiraka",
    "split:रामश्चैव",
    "split:",
    "join:न इति",
    "cheda:रामश्चैव गच्छति",
    "cheda:",
    "chandas:धर्मक्षेत्रे कुरुक्षेत्रे समवेता युयुत्सवः",
    "noun:राम",
    "noun:",
    "sutra:6.1.077",
    "dhatu:01.0001",
    "krdanta:01.0001",
    "work:mw/अग्नि",
    "work:samskritam-tamizham/अग्नि",
    "works:",
    "about:",
  ] {
    for look in [theme::Look::Light, theme::Look::Dark] {
      let route = asked(
        &["--open".into(), spec.into()],
        view.read_with(cx, |v, _| v.store.clone()).as_deref(),
      );
      cx.update_window(w, |_, window, cx| {
        theme::apply(look, 1., cx);
        view.update(cx, |v, cx| v.go(route.clone(), window, cx));
      })
      .unwrap();
      settle(cx, w);
      view.read_with(cx, |v, _| assert_eq!(v.route, route, "{spec}"));
    }
  }
}

#[gpui_kit::test]
fn typing_suggestions_and_back(cx: &mut TestAppContext) {
  let Some((w, view)) = open(cx, "home") else {
    return;
  };
  let press = |cx: &mut TestAppContext, keys: &[&str]| {
    for k in keys {
      cx.update_window(w, |_, window, cx| window.press(k, cx))
        .unwrap();
    }
    cx.executor()
      .advance_clock(std::time::Duration::from_millis(60));
    settle(cx, w);
  };
  // the search bar has the focus; Latin letters become Devanagari
  press(cx, &["d", "h", "a", "r", "m", "a"]);
  view.read_with(cx, |v, cx| {
    assert_eq!(v.search_text(cx), "धर्म");
    assert_eq!(
      v.suggestion_words().first().map(String::as_str),
      Some("धर्म")
    );
  });
  press(cx, &["down", "down", "enter"]);
  let second = view.read_with(cx, |v, _| v.route.clone());
  let Route::Search { q, english: false } = &second else {
    panic!("{second:?}")
  };
  assert!(q.starts_with("धर्म") && q != "धर्म", "{q}");
  view.read_with(cx, |v, _| {
    assert!(!v.page.blocks.is_empty() && v.suggestion_words().is_empty())
  });
  // Alt+X: English, typed as it is
  press(cx, &["alt-x"]);
  let select_all = if cfg!(target_os = "macos") {
    "cmd-a"
  } else {
    "ctrl-a"
  };
  press(cx, &[select_all]);
  press(cx, &["f", "i", "r", "e", "enter"]);
  view.read_with(cx, |v, _| {
    assert_eq!(
      v.route,
      Route::Search {
        q: "fire".into(),
        english: true
      }
    )
  });
  cx.update_window(w, |_, window, cx| {
    window.dispatch_action(Box::new(Back), cx)
  })
  .unwrap();
  settle(cx, w);
  view.read_with(cx, |v, _| assert_eq!(v.route, second));
}

#[gpui_kit::test]
fn without_the_data(cx: &mut TestAppContext) {
  let w = cx.update(|cx| {
    gpui_kit::init(cx);
    theme::apply(theme::Look::Light, 1., cx);
    let missing = Store::open(std::path::Path::new("/nowhere"));
    gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
      cx.new(|cx| AppView::new(missing, config::Config::default(), Route::Home, window, cx))
    })
    .unwrap()
    .0
  });
  settle(cx, w);
}
