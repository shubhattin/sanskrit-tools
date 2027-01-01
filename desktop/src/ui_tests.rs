//! The window without a screen: every kind of screen is drawn, and the search bar is used as a
//! reader does. What is drawn from the data needs the data (`desktop/data`): without it, the
//! window says what is missing, and that is drawn too.

use crate::about::Dialog;
use crate::app::{AppView, Back, Close, Pane, PopupKind};
use crate::{asked, config, theme};
use dict_store::Store;
use dict_store::page::{Block, Route};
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
    "noun:राजन् पुरुष",
    "sutra:6.1.077",
    "shivasutras",
    "pratyaharas",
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
      view.update(cx, |v, cx| {
        // (About is a dialog over the page)
        if route == Route::About {
          assert!(v.about.is_some());
          v.close_top(cx);
        } else {
          assert_eq!(v.main.route, route, "{spec}");
        }
      });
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
  let second = view.read_with(cx, |v, _| v.main.route.clone());
  let Route::Search { q, english: false } = &second else {
    panic!("{second:?}")
  };
  assert!(q.starts_with("धर्म") && q != "धर्म", "{q}");
  view.read_with(cx, |v, _| {
    assert!(!v.main.page.blocks.is_empty() && v.suggestion_words().is_empty())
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
      v.main.route,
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
  view.read_with(cx, |v, _| assert_eq!(v.main.route, second));
}

/// Links open over the page, which stays; the panel keeps its trail; Esc and Back undo.
#[gpui_kit::test]
fn panels_over_the_page(cx: &mut TestAppContext) {
  let Some((w, view)) = open(cx, "sa:रामेण") else {
    return;
  };
  let follow = |cx: &mut TestAppContext, from: Pane, spec: &str| {
    let to = crate::named(spec, view.read_with(cx, |v, _| v.store.clone()).as_deref());
    cx.update_window(w, |_, window, cx| {
      view.update(cx, |v, cx| v.follow(from, to, window, cx))
    })
    .unwrap();
    settle(cx, w);
  };
  let act = |cx: &mut TestAppContext, a: Box<dyn gpui_kit::Action>| {
    cx.update_window(w, |_, window, cx| window.dispatch_action(a, cx))
      .unwrap();
    settle(cx, w);
  };
  let depth = |cx: &TestAppContext| view.read_with(cx, |v, _| (v.dialog.len(), v.side.len()));
  let page = view.read_with(cx, |v, _| v.main.route.clone());

  follow(cx, Pane::Main, "noun:राम");
  assert_eq!(depth(cx), (1, 0));
  follow(cx, Pane::Dialog, "derive:राम");
  follow(cx, Pane::Side, "sutra:7.1.012");
  follow(cx, Pane::Side, "word:अङ्ग");
  assert_eq!(depth(cx), (1, 3));
  view.read_with(cx, |v, _| {
    assert_eq!(v.main.route, page);
    for p in [Pane::Dialog, Pane::Side] {
      assert!(v.view(p).is_some_and(|x| !x.page.blocks.is_empty()));
    }
    assert_eq!(v.top(), Pane::Side);
  });
  // another choice takes the place of the page it is on
  let other = view.read_with(cx, |v, _| {
    let blocks = &v.view(Pane::Side).unwrap().page.blocks;
    blocks.iter().find_map(|b| match b {
      Block::Choices { items, .. } => items.iter().find(|c| !c.on).map(|c| c.to.clone()),
      _ => None,
    })
  });
  let other = other.expect("the word is in several works");
  cx.update_window(w, |_, window, cx| {
    view.update(cx, |v, cx| v.choose(Pane::Side, other.clone(), window, cx))
  })
  .unwrap();
  settle(cx, w);
  view.read_with(cx, |v, _| {
    assert_eq!(v.view(Pane::Side).unwrap().route, other);
  });
  act(cx, Box::new(Back));
  assert_eq!(depth(cx), (1, 2));
  act(cx, Box::new(Close));
  assert_eq!(depth(cx), (1, 0));
  // a term explained goes before the dialog does
  cx.update_window(w, |_, window, cx| {
    view.update(cx, |v, cx| {
      v.explain(
        "तृतीया",
        gpui_kit::point(gpui_kit::px(700.), gpui_kit::px(300.)),
        cx,
      );
      assert!(matches!(
        v.popup.as_ref().map(|p| &p.kind),
        Some(PopupKind::Term(_))
      ));
    });
    window.render_frame(cx)
  })
  .unwrap();
  cx.update_window(w, |_, window, cx| window.press("escape", cx))
    .unwrap();
  settle(cx, w);
  view.read_with(cx, |v, _| assert!(v.popup.is_none()));
  assert_eq!(depth(cx), (1, 0));
  cx.update_window(w, |_, window, cx| window.press("escape", cx))
    .unwrap();
  settle(cx, w);
  assert_eq!(depth(cx), (0, 0));
  // what has no smaller form is a page, and takes what is over the last one away
  follow(cx, Pane::Main, "sutra:6.1.077");
  assert_eq!(depth(cx), (0, 1));
  follow(cx, Pane::Side, "sa:इक्");
  assert_eq!(depth(cx), (0, 0));
  act(cx, Box::new(Back));
  view.read_with(cx, |v, _| assert_eq!(v.main.route, page));
}

/// With the mouse: a word of a text, a form in a table, a chip; and a click beside the dialog.
#[gpui_kit::test]
fn clicked(cx: &mut TestAppContext) {
  let Some((w, view)) = open(cx, "sutra:6.1.077") else {
    return;
  };
  let at = |cx: &TestAppContext, f: fn(&Block) -> bool, pane: Pane| {
    view.read_with(cx, |v, _| {
      let blocks = &v.view(pane).unwrap().page.blocks;
      blocks.iter().position(f).unwrap()
    })
  };
  // where a block is, and a point in it from its column's top left
  let press = |cx: &mut TestAppContext, pane: Pane, ix: usize, x: f32, y: f32| {
    let b = view.read_with(cx, |v, _| v.view(pane).unwrap().list.bounds_for_item(ix));
    let b = b.expect("the block is in view");
    let (wide, z) = (f32::from(b.size.width), crate::layers::COLUMN - 40.);
    let (edge, most) = match pane {
      Pane::Main => (20., z),
      _ => (24., f32::MAX),
    };
    let left = edge + ((wide - 2. * edge - most) / 2.).max(0.);
    let position = b.origin + gpui_kit::point(gpui_kit::px(left + x), gpui_kit::px(y));
    let button = gpui_kit::MouseButton::Left;
    let send = |cx: &mut TestAppContext, e: gpui_kit::PlatformInput| {
      cx.update_window(w, |_, window, cx| {
        window.dispatch_event(e, cx);
        window.render_frame(cx)
      })
      .unwrap();
    };
    send(
      cx,
      gpui_kit::PlatformInput::MouseMove(gpui_kit::MouseMoveEvent {
        position,
        ..Default::default()
      }),
    );
    send(
      cx,
      gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent {
        button,
        position,
        click_count: 1,
        ..Default::default()
      }),
    );
    send(
      cx,
      gpui_kit::PlatformInput::MouseUp(gpui_kit::MouseUpEvent {
        button,
        position,
        click_count: 1,
        ..Default::default()
      }),
    );
  };
  // “An इक् letter …”: the second word of the meaning
  let ix = at(cx, |b| matches!(b, Block::Entry(_)), Pane::Main);
  press(cx, Pane::Main, ix, 48., 24.);
  settle(cx, w);
  view.read_with(cx, |v, _| {
    let Some(Route::Word(x)) = v.view(Pane::Side).map(|v| &v.route) else {
      panic!("{:?}", v.view(Pane::Side).map(|v| &v.route))
    };
    assert_eq!(x.text, "इक्");
  });
  // a form of a table, in the dialog
  let to = crate::named("noun:राम", None);
  cx.update_window(w, |_, window, cx| {
    view.update(cx, |v, cx| v.follow(Pane::Main, to, window, cx))
  })
  .unwrap();
  // (the dialog slides in)
  cx.executor()
    .advance_clock(std::time::Duration::from_millis(400));
  settle(cx, w);
  let ix = at(cx, |b| matches!(b, Block::Table(_)), Pane::Dialog);
  // (the second row of eight, its first form)
  press(cx, Pane::Dialog, ix, 150., 80.);
  settle(cx, w);
  view.read_with(cx, |v, _| {
    let side = v.view(Pane::Side).unwrap();
    assert!(
      matches!(side.route, Route::Derive { .. }),
      "{:?}",
      side.route
    );
    assert_eq!(side.page.title, "रामम्");
    assert_eq!(v.dialog.len(), 1);
  });
}

/// The About and Support dialogs open, are drawn, and Esc closes them.
#[gpui_kit::test]
fn about_and_support(cx: &mut TestAppContext) {
  let Some((w, view)) = open(cx, "home") else {
    return;
  };
  type Open = fn(&mut AppView, &mut gpui_kit::Context<AppView>);
  let both: [(Open, Dialog); 2] = [
    (AppView::open_about, Dialog::About),
    (AppView::open_support, Dialog::Support),
  ];
  for (open, want) in both {
    cx.update_window(w, |_, _, cx| view.update(cx, open))
      .unwrap();
    settle(cx, w);
    view.read_with(cx, |v, _| assert_eq!(v.about, Some(want)));
    cx.update_window(w, |_, window, cx| window.press("escape", cx))
      .unwrap();
    settle(cx, w);
    view.read_with(cx, |v, _| assert_eq!(v.about, None));
  }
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
