//! Every kind of screen on the real data (skipped without it, see `data.rs`).

use dict_store::Store;
use dict_store::page::*;
use sans_dict::vidyut::prakriya::*;

fn store() -> Option<Store> {
  match Store::open_default() {
    Ok(s) => Some(s),
    Err(e) if std::env::var_os("REQUIRE_DATA").is_some() => panic!("{e}"),
    Err(_) => None,
  }
}

fn routes_of(b: &Block) -> Vec<Route> {
  match b {
    Block::Choices { items, .. } => items.iter().map(|c| c.to.clone()).collect(),
    Block::Links { items, .. } => items.iter().map(|c| c.1.clone()).collect(),
    Block::Table { rows, .. } => rows
      .iter()
      .flat_map(|r| &r.1)
      .filter_map(|c| c.to.clone())
      .collect(),
    Block::Step { to, .. } => to.iter().cloned().collect(),
    Block::Analysis { to, lookup, .. } => to.iter().cloned().chain([lookup.clone()]).collect(),
    Block::Reading { words, .. } => words.iter().map(|w| w.to.clone()).collect(),
    _ => vec![],
  }
}

fn ok(s: &Store, r: &Route) -> Page {
  let p = load(s, r, None);
  for b in &p.blocks {
    assert!(!matches!(b, Block::Error(_)), "{r:?}: {b:?}");
    if let Block::Jump(j) = b {
      for (name, _, ix) in j {
        assert!(
          matches!(p.blocks.get(*ix), Some(Block::Work { dict, .. }) if dict.short_name == *name),
          "{r:?}: {name}"
        );
      }
    }
  }
  p
}

/// Each screen loads, and so does everything it links to (a sample of long lists).
#[test]
fn every_screen_and_its_links() {
  let Some(s) = store() else { return };
  let bhu = s.dhatu_by_number("01.0001").unwrap().unwrap();
  let verb = |tab, sanadi: &[SanadiId], up: &[&str]| Route::Dhatu {
    id: bhu,
    tab,
    prayoga: PrayogaId::Kartari,
    sanadi: sanadi.to_vec(),
    upasargas: up.iter().map(|x| x.to_string()).collect(),
  };
  let start = [
    Route::search("धर्म"),
    Route::search("रामेण"),
    Route::Search {
      q: "fire".into(),
      english: true,
    },
    Route::Sutra("6.1.077".into()),
    verb(DhatuTab::Tinanta, &[], &[]),
    verb(DhatuTab::Tinanta, &[SanadiId::Nic], &["प्र", "आ"]),
    verb(DhatuTab::Krdanta, &[], &["सम्"]),
    verb(DhatuTab::Works, &[], &[]),
    Route::noun("राम", LingaId::Pum),
    Route::noun("नदी", LingaId::Stri),
    Route::Noun {
      stem: StemArgs::Basic {
        stem: "शिव".into()
      },
      linga: LingaId::Pum,
      taddhita: true,
    },
    Route::Split("रामश्चैव".into()),
    Route::Join("न इति".into()),
    Route::Cheda("धर्मक्षेत्रे कुरुक्षेत्रे समवेता युयुत्सवः ।\nमामकाः पाण्डवाश्चैव किमकुर्वत सञ्जय ॥ १ ॥".into()),
    Route::Chandas("वागर्थाविव सम्पृक्तौ वागर्थप्रतिपत्तये ।\nजगतः पितरौ वन्दे पार्वतीपरमेश्वरौ ॥".into()),
    Route::Meters,
  ];
  let mut links: Vec<Route> = Vec::new();
  for r in &start {
    let p = ok(&s, r);
    assert!(!p.blocks.is_empty(), "{r:?}");
    for b in &p.blocks {
      let rs = routes_of(b);
      links.extend(rs.iter().step_by(rs.len() / 12 + 1).cloned());
    }
  }
  let mut seen: Vec<Route> = Vec::new();
  for l in links {
    if !seen.contains(&l) {
      seen.push(l);
    }
  }
  assert!(seen.len() > 200, "{}", seen.len());
  // in parallel: they only read
  let next = std::sync::atomic::AtomicUsize::new(0);
  std::thread::scope(|t| {
    for _ in 0..8 {
      t.spawn(|| {
        while let Some(r) = seen.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
          ok(&s, r);
        }
      });
    }
  });
}

#[test]
fn contents() {
  let Some(s) = store() else { return };
  // (the debug format escapes vowel signs: it does in the word looked for, too)
  let has = |r: &Route, word: &str| {
    let word = format!("{word:?}");
    format!("{:?}", ok(&s, r).blocks).contains(word.trim_matches('"'))
  };
  assert!(has(&Route::noun("राम", LingaId::Pum), "रामेण"));
  assert!(has(
    &Route::dhatu(s.dhatu_by_number("01.0001").unwrap().unwrap()),
    "भवति"
  ));
  assert!(has(&Route::Join("न इति".into()), "नेति"));
  assert!(has(
    &Route::Chandas("धर्मक्षेत्रे कुरुक्षेत्रे समवेता युयुत्सवः".into()),
    "अनुष्टु"
  ));
  let passage = ok(&s, &Route::Cheda("रामश्चैव गच्छति ॥ १ ॥".into()));
  let Some(Block::Reading { words, .. }) = passage.blocks.get(1) else {
    panic!("{passage:?}")
  };
  assert_eq!(
    words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>(),
    ["रामः", "च", "एव", "गच्छति"]
  );
}

/// What people can type does not break a screen: it is an error message at worst.
#[test]
fn odd_input() {
  let Some(s) = store() else { return };
  for t in [
    "",
    " ",
    "abc",
    "॥",
    "१२३",
    "क्",
    "ः",
    "🙂",
    "\"",
    "%_",
    "'; --",
    "ऽऽऽ",
    "कखगघङ्ङ्ङ्",
  ] {
    for r in [
      Route::search(t),
      Route::Search {
        q: t.into(),
        english: true,
      },
      Route::noun(t, LingaId::Stri),
      Route::Split(t.into()),
      Route::Join(t.into()),
      Route::Cheda(t.into()),
      Route::Chandas(t.into()),
    ] {
      load(&s, &r, None);
    }
  }
}
