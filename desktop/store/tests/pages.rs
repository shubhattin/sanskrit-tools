//! Every kind of screen on the real data (skipped without it, see `data.rs`).

use dict_store::Store;
use dict_store::cards::Source;
use dict_store::markup::Go;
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
  let table = |t: &Table| -> Vec<Route> {
    let cells = t.rows.iter().flat_map(|r| &r.1);
    let forms = cells.flat_map(|c| &c.forms);
    forms.filter_map(|f| f.to.clone()).collect()
  };
  let to = |c: &Choice| c.to.clone();
  match b {
    Block::Choices { items, .. } => items.iter().map(to).collect(),
    Block::Fold { groups, .. } => groups.iter().flat_map(|g| &g.1).map(to).collect(),
    Block::Links { items, .. } => items.iter().map(|c| c.1.clone()).collect(),
    Block::Actions(a) => a.iter().map(|c| c.2.clone()).collect(),
    Block::Table(t) => table(t),
    Block::Grid(g) => g.iter().flat_map(table).collect(),
    Block::List { items, .. } => items
      .iter()
      .flat_map(|d| {
        let forms = d.forms.iter().filter_map(|f| f.to.clone());
        forms.chain(d.decline.clone()).collect::<Vec<_>>()
      })
      .collect(),
    Block::Hero(h) => h.prev.iter().chain(&h.next).map(|x| x.1.clone()).collect(),
    Block::Step { to, .. } => to.iter().cloned().collect(),
    Block::Optional(o) => o.iter().filter_map(|x| x.1.clone()).collect(),
    Block::Pratyaharas(p) => p.iter().filter_map(|x| x.to.clone()).collect(),
    Block::Reading { words, .. } => words.iter().map(|w| w.to.clone()).collect(),
    Block::Grammar(c) => {
      let sources = c
        .words
        .iter()
        .flat_map(|w| &w.lines)
        .flat_map(|l| &l.sources);
      sources
        .flat_map(|s| match s {
          Source::Vidyut { derive, forms } => {
            let derive = derive.iter().map(|d| d.1.clone());
            derive.chain(forms.clone()).collect::<Vec<_>>()
          }
          Source::Table { to, .. } => to.iter().cloned().collect(),
        })
        .collect()
    }
    Block::Entry(e) => {
      let rich = e.senses.iter().chain(e.extra.iter().map(|x| &x.1));
      let spots = rich.flat_map(|r| &r.spots).filter_map(|s| match &s.go {
        Go::Word(w) => Some(Route::word(w.clone())),
        Go::Sutra(id) => Some(Route::sutra(id.clone())),
        Go::Url(_) => None,
      });
      let refs = e.sutra.clone().map(Route::sutra).into_iter();
      refs.chain(e.dhatu.map(Route::dhatu)).chain(spots).collect()
    }
    _ => vec![],
  }
}

fn ok(s: &Store, r: &Route) -> Page {
  let p = load(s, r, None);
  for b in &p.blocks {
    assert!(!matches!(b, Block::Error(_)), "{r:?}: {b:?}");
  }
  for x in &p.places {
    let at = p.blocks.get(x.at);
    assert!(
      matches!(at, Some(Block::Work { dict, .. }) if dict.short_name == x.name),
      "{r:?}: {}",
      x.name
    );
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
    work: None,
    mark: None,
  };
  let start = [
    Route::search("धर्म"),
    Route::search("रामेण"),
    Route::Search {
      q: "fire".into(),
      english: true,
    },
    Route::sutra("6.1.077"),
    Route::Shivasutras,
    Route::Pratyaharas,
    Route::word("धर्म"),
    Route::word("रामेण"),
    Route::word("अनुगच्छति"),
    Route::word("तथैव"),
    verb(DhatuTab::Tinanta, &[], &[]),
    verb(DhatuTab::Tinanta, &[SanadiId::Nic], &["प्र", "आङ्"]),
    verb(DhatuTab::Krdanta, &[], &["सम्"]),
    verb(DhatuTab::Works, &[], &[]),
    verb(DhatuTab::Tables, &[], &[]),
    Route::noun("राम", LingaId::Pum),
    Route::noun("नदी", LingaId::Stri),
    Route::Noun {
      stem: StemArgs::Basic {
        stem: "शिव".into()
      },
      linga: LingaId::Pum,
      tab: NounTab::Taddhita,
      mark: None,
    },
    Route::noun("राजन् + पुरुष", LingaId::Pum),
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

/// A form is pointed out wherever it is opened from: in its card, its panel, its tables.
#[test]
fn a_form_and_its_tables() {
  let Some(s) = store() else { return };
  let marked = |p: &Page| -> Vec<String> {
    let tables = p.blocks.iter().flat_map(|b| match b {
      Block::Table(t) => vec![t.clone()],
      Block::Grid(g) => g.clone(),
      _ => vec![],
    });
    let rows = tables.flat_map(|t| t.rows).flat_map(|r| r.1);
    let cells = rows.filter(|c| c.marked).flat_map(|c| c.forms);
    cells.map(|f| f.text).collect()
  };
  for (q, lemma) in [("रामेण", "राम"), ("गच्छति", "गम्")] {
    let p = ok(&s, &Route::search(q));
    let Some(Block::Grammar(c)) = p.blocks.first() else {
      panic!("{q}: {:?}", p.blocks.first())
    };
    assert_eq!(
      (c.words[0].lemma.as_str(), c.form.as_deref()),
      (lemma, Some(q))
    );
    assert!(c.likely <= c.words.len());
    let mut tables = 0;
    for r in routes_of(&p.blocks[0]) {
      if matches!(
        r,
        Route::Noun { .. } | Route::Dhatu { .. } | Route::Paradigm { .. }
      ) {
        let t = ok(&s, &r);
        assert!(marked(&t).iter().any(|f| f == q), "{r:?}: {:?}", marked(&t));
        // the page opens where the form is
        assert!(
          t.focus.is_some() || matches!(r, Route::Noun { .. }),
          "{r:?}"
        );
        tables += 1;
      }
    }
    assert!(tables >= 3, "{q}: {tables}");
    // the panel on the word: the features of the form, and the entries of its stem
    let w = ok(&s, &Route::word(q));
    assert!(
      w.blocks
        .iter()
        .any(|b| matches!(b, Block::Features(f) if f.len() == 3))
    );
    assert!(
      w.blocks.iter().any(
        |b| matches!(b, Block::Entry(e) if e.headword.starts_with(lemma.trim_end_matches('्')))
      ),
      "{w:?}"
    );
  }
  // a word of a passage opens as it was read there, not as its letters' likeliest form
  let p = ok(&s, &Route::Cheda("धर्मक्षेत्रे कुरुक्षेत्रे समवेता युयुत्सवः".into()));
  let words = p.blocks.iter().find_map(|b| match b {
    Block::Reading { words, .. } => Some(words),
    _ => None,
  });
  for w in words.unwrap() {
    let panel = ok(&s, &w.to);
    let Some(Block::Title { sub, .. }) = panel.blocks.first() else {
      panic!("{panel:?}")
    };
    assert!(
      sub.contains(&w.lemma) || w.lemma == w.text,
      "{}: {sub}",
      w.text
    );
  }
  // one derivation of several is the one clicked
  let p = ok(&s, &Route::search("गच्छति"));
  let derive = routes_of(&p.blocks[0]);
  let derive = derive.iter().find(|r| matches!(r, Route::Derive { .. }));
  assert_eq!(ok(&s, derive.unwrap()).title, "गच्छति");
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
