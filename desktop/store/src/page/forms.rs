//! Tables of forms: a root's conjugation and kṛdantas, a stem's declension, the stored tables,
//! and the derivation of one form.

use super::*;
use crate::labels;
use crate::terms;
use sans_dict::translit::deva_key;
use sans_dict::vidyut::prakriya;
use serde_json::Value;

fn forms(all: &[String], to: impl Fn(&str) -> Option<Route>) -> Vec<Form> {
  let form = |f: &String| Form {
    text: f.clone(),
    to: to(f),
  };
  all.iter().map(form).collect()
}

fn cell(all: &[String], mark: Option<&str>, to: impl Fn(&str) -> Option<Route>) -> Cell {
  Cell {
    marked: mark.is_some_and(|m| all.iter().any(|f| f == m)),
    forms: forms(all, to),
  }
}

/// The block that holds the marked form.
fn focus(blocks: &[Block]) -> Option<usize> {
  blocks.iter().position(|b| match b {
    Block::Table(t) => t.is_marked(),
    Block::Grid(g) => g.iter().any(Table::is_marked),
    _ => false,
  })
}

fn vacanas() -> Vec<String> {
  VacanaId::ALL
    .iter()
    .map(|v| labels::vacana(*v).into())
    .collect()
}

// ---- the stored tables ----

fn strings(v: Option<&Value>) -> Vec<String> {
  v.and_then(|c| c.as_array())
    .into_iter()
    .flatten()
    .filter_map(|x| x.as_str())
    .map(String::from)
    .collect()
}

fn text(v: &Value, k: &str) -> String {
  v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string()
}

/// How a table of a stem or root is told from its others.
fn table_name(p: &ParadigmSummary, mixed: bool) -> String {
  let label = match p.label.as_deref() {
    Some(l) if l.starts_with("गणः") => match terms::lookup(l) {
      Some(t) => format!("{l} · {}", t.sa),
      None => l.to_string(),
    },
    Some(l) => l.to_string(),
    None if p.source == "heritage_conj" => "सनाद्यन्तः".into(),
    None => String::new(),
  };
  match (mixed || label.is_empty(), label.is_empty()) {
    (true, true) => p.lemma.clone(),
    (true, false) => format!("{} · {label}", p.lemma),
    _ => label,
  }
}

fn table_choices(same: &[&ParadigmSummary], open: Option<i64>, mark: Option<&str>) -> Vec<Choice> {
  let mixed = same.windows(2).any(|w| w[0].lemma != w[1].lemma);
  same
    .iter()
    .map(|x| {
      let to = Route::Paradigm {
        id: x.id,
        mark: mark.map(String::from),
      };
      Choice::new(table_name(x, mixed), Some(x.id) == open, to)
    })
    .collect()
}

/// A note on a word: its meaning, the rules its forms follow, where it comes from.
fn note_blocks(s: &Store, n: &Value, before: &mut Vec<Block>, after: &mut Vec<Block>) {
  let meaning = ["artha", "artha_en", "artha_hi"]
    .iter()
    .map(|k| text(n, k))
    .filter(|t| !t.is_empty())
    .collect::<Vec<_>>();
  if !meaning.is_empty() {
    before.push(Block::Note(meaning.join("\n")));
  }
  let rules = strings(n.get("rules"));
  if !rules.is_empty() {
    // One that is a sūtra word for word leads to it; the rest are names of special declensions.
    let all = s.sutras().unwrap_or_default();
    let find = |r: &str| {
      let k = deva_key(r);
      all.iter().find(|x| deva_key(&x.text) == k)
    };
    let (known, names): (Vec<_>, Vec<_>) = rules
      .iter()
      .map(|r| (r, find(r)))
      .partition(|x| x.1.is_some());
    if !known.is_empty() {
      after.push(Block::Links {
        label: "Rules".into(),
        items: known
          .iter()
          .filter_map(|(r, x)| {
            let x = x.as_ref()?;
            let name = format!("{r} {}.{}.{}", x.adhyaya, x.pada, x.num);
            Some((name, Route::sutra(x.id.clone())))
          })
          .collect(),
      });
    }
    if !names.is_empty() {
      let names: Vec<&str> = names.iter().map(|x| x.0.as_str()).collect();
      after.push(Block::Note(names.join(" · ")));
    }
  }
  for (k, label) in [
    ("vyutpatti", "Etymology"),
    ("notes", "Notes"),
    ("info", "Stem class"),
  ] {
    let t = text(n, k);
    if !t.trim().is_empty() {
      after.push(Block::Text {
        label: label.into(),
        text: Rich::new(&t, true),
      });
    }
  }
}

pub(super) fn paradigm(s: &Store, id: i64, mark: Option<&str>) -> Result<Page, String> {
  let p = s.paradigm(id).map_err(db)?.ok_or("No such table")?;
  let mut tags: Vec<String> = p
    .label
    .iter()
    .map(|l| l.split(" · ").next().unwrap_or(l).to_string())
    .collect();
  tags.extend(p.root.iter().map(|r| format!("धातुः {r}")));
  let mut blocks = vec![Block::Title {
    text: p.lemma.clone(),
    sub: labels::source(&p.source).into(),
    tags,
  }];
  let same = s
    .paradigms_of(p.root.as_deref().unwrap_or(&p.lemma))
    .map_err(db)?;
  // of the same making: a declension beside the other genders, not beside the root's participles
  let same: Vec<&ParadigmSummary> = same
    .iter()
    .filter(|x| x.source == p.source && (p.source != "heritage_kridanta" || x.lemma == p.lemma))
    .take(24)
    .collect();
  if same.len() > 1 {
    blocks.push(Block::Choices {
      label: String::new(),
      style: if same.len() > 4 {
        Style::Chips
      } else {
        Style::Segment
      },
      items: table_choices(&same, Some(id), mark),
    });
  }
  let word = |f: &str| Some(Route::read(f, None));
  let (mut before, mut after, mut body) = (vec![], vec![], vec![]);
  let mut group = String::new();
  let mut grid: Vec<Table> = Vec::new();
  let close = |grid: &mut Vec<Table>, body: &mut Vec<Block>| {
    if !grid.is_empty() {
      body.push(Block::Grid(std::mem::take(grid)));
    }
  };
  for tab in p.tables.as_array().into_iter().flatten() {
    let g = text(tab, "group");
    if !g.is_empty() && g != group {
      close(&mut grid, &mut body);
      body.push(heading(g.clone(), ""));
      group = g;
    }
    if let Some(list) = tab.get("list").and_then(|l| l.as_array()) {
      close(&mut grid, &mut body);
      let rows = list
        .iter()
        .map(|it| {
          let f = strings(it.get("forms"));
          (text(it, "label"), vec![cell(&f, mark, word)])
        })
        .collect();
      body.push(Block::Table(Table {
        title: text(tab, "title"),
        rows,
        ..Default::default()
      }));
      continue;
    }
    let rows = tab
      .get("rows")
      .and_then(|r| r.as_array())
      .into_iter()
      .flatten()
      .map(|r| {
        let cells = r.get("cells").and_then(|c| c.as_array());
        let cells = cells
          .into_iter()
          .flatten()
          .map(|c| cell(&strings(Some(c)), mark, word));
        (text(r, "label"), cells.collect())
      })
      .collect();
    let (mut title, mut hint) = (text(tab, "title"), text(tab, "label"));
    if title.is_empty() {
      // (a declension's label is its gender: the tag says it)
      title = std::mem::take(&mut hint);
      if p.source != "heritage_conj" {
        title.clear();
      }
    }
    grid.push(Table {
      title,
      hint,
      cols: strings(tab.get("cols")),
      rows,
    });
    if let Some(n) = tab.get("note").filter(|n| n.is_object()) {
      note_blocks(s, n, &mut before, &mut after);
    }
  }
  close(&mut grid, &mut body);
  blocks.extend(before);
  blocks.extend(body);
  blocks.extend(after);
  Ok(Page {
    focus: focus(&blocks),
    ..Page::new(p.lemma, blocks)
  })
}

// ---- roots ----

/// A root's `extra` line taken apart: `to grow · बढना · अकर्मकः · SK 2232 · LSK 506` → its meanings,
/// and the glossary terms in it.
fn dhatu_note(extra: &str) -> (Vec<String>, Vec<String>) {
  let (mut notes, mut named) = (Vec::new(), Vec::new());
  for p in extra.split(" · ").map(str::trim).filter(|p| !p.is_empty()) {
    if terms::lookup(p).is_some() {
      named.push(p.to_string());
    } else {
      notes.push(p.to_string());
    }
  }
  (notes, named)
}

pub(super) fn dhatu(s: &Store, route: &Route) -> Result<Page, String> {
  let Route::Dhatu {
    id,
    tab,
    prayoga,
    sanadi,
    upasargas,
    work,
    mark,
  } = route
  else {
    return Err("No such root".into());
  };
  let (id, tab, prayoga, mark) = (*id, *tab, *prayoga, mark.as_deref());
  let d = s.dhatu(id).map_err(db)?.ok_or("No such root")?;
  let x = &d.dhatu;
  let to = |tab, prayoga, sanadi: Vec<SanadiId>, upasargas: Vec<String>| Route::Dhatu {
    id,
    tab,
    prayoga,
    sanadi,
    upasargas,
    work: *work,
    mark: mark.map(String::from),
  };
  let (notes, named) = dhatu_note(&crate::markup::plain(x.extra.as_deref().unwrap_or("")));
  let mut facts = vec![("गणः".to_string(), labels::gana(x.gana).to_string())];
  let pada = x.pada.as_deref().map_or("", labels::root_pada);
  facts.push(("पदम्".into(), pada.into()));
  facts.push(("इट्".into(), x.it.clone().unwrap_or_default()));
  facts.extend(named.into_iter().map(|t| {
    let what = if t == "गणसूत्रम्" {
      "प्रकारः"
    } else {
      "कर्म"
    };
    (what.to_string(), t)
  }));
  facts.retain(|f| !f.1.is_empty());
  let mut blocks = vec![Block::Hero(Box::new(Hero {
    number: x.number.clone(),
    title: x.upadesha.clone(),
    sub: if x.root == x.upadesha {
      x.artha.clone()
    } else {
      format!("{} · {}", x.root, x.artha)
    },
    facts,
    notes: if notes.is_empty() {
      vec![]
    } else {
      vec![notes.join(" · ")]
    },
    prev: None,
    next: None,
  }))];
  let title = x.root.clone();
  let info = prakriya::root(&x.number);
  let tables: Vec<ParadigmSummary> = s
    .paradigms_of(&x.root)
    .map_err(db)?
    .into_iter()
    .filter(|p| p.source != "ashtadhyayi_shabda")
    .collect();
  let tabs = [
    (DhatuTab::Tinanta, "तिङन्तम्", "Conjugation", info.is_some()),
    (DhatuTab::Krdanta, "कृदन्तम्", "Participles …", info.is_some()),
    (
      DhatuTab::Works,
      "धातुवृत्तयः",
      "Commentaries",
      !d.works.is_empty(),
    ),
    (DhatuTab::Tables, "Heritage", "", !tables.is_empty()),
  ];
  // the gaṇasūtras are no roots: vidyut has nothing on them
  let tab = if tabs.iter().any(|t| t.0 == tab && t.3) {
    tab
  } else {
    tabs.iter().find(|t| t.3).map_or(DhatuTab::Works, |t| t.0)
  };
  blocks.push(Block::Choices {
    label: String::new(),
    style: Style::Tabs,
    items: tabs
      .into_iter()
      .filter(|t| t.3)
      .map(|(t, l, h, _)| {
        Choice::new(
          l,
          t == tab,
          to(t, prayoga, sanadi.clone(), upasargas.clone()),
        )
        .hint(h)
      })
      .collect(),
  });
  match tab {
    DhatuTab::Works => {
      let to = |w| Route::Dhatu {
        id,
        tab,
        prayoga,
        sanadi: sanadi.clone(),
        upasargas: upasargas.clone(),
        work: Some(w),
        mark: None,
      };
      entry::works(s, d.works, *work, &x.upadesha, to, &mut blocks);
      return Ok(Page::new(title, blocks));
    }
    DhatuTab::Tables => {
      for (source, name) in [
        ("heritage_conj", "Conjugation"),
        ("heritage_decl", "Declension"),
        ("heritage_kridanta", "Kṛdanta stems"),
      ] {
        let of: Vec<&ParadigmSummary> = tables.iter().filter(|p| p.source == source).collect();
        if of.is_empty() {
          continue;
        }
        let links = table_choices(&of, None, None)
          .into_iter()
          .map(|c| (c.label, c.to));
        blocks.push(Block::Links {
          label: name.into(),
          items: links.collect(),
        });
      }
      return Ok(Page::new(title, blocks));
    }
    _ => {}
  }

  fn toggled<T: Clone + PartialEq>(list: &[T], v: T) -> Vec<T> {
    if list.contains(&v) {
      list.iter().filter(|x| **x != v).cloned().collect()
    } else {
      [list, &[v]].concat()
    }
  }
  if tab == DhatuTab::Tinanta {
    blocks.push(Block::Choices {
      label: "प्रयोगः".into(),
      style: Style::Segment,
      items: PrayogaId::ALL
        .iter()
        .map(|p| {
          Choice::new(
            labels::prayoga(*p),
            *p == prayoga,
            to(tab, *p, sanadi.clone(), upasargas.clone()),
          )
          .hint(labels::prayoga_hint(*p))
        })
        .collect(),
    });
  }
  let chosen: Vec<&str> = upasargas
    .iter()
    .map(String::as_str)
    .chain(sanadi.iter().map(|v| labels::sanadi(*v)))
    .collect();
  blocks.push(Block::Fold {
    label: "With an upasarga, a sanādi suffix".into(),
    chosen: chosen.join(" + "),
    groups: vec![
      (
        "सनादिः".into(),
        SanadiId::ALL
          .iter()
          .map(|v| {
            let next = to(tab, prayoga, toggled(sanadi, *v), upasargas.clone());
            Choice::new(labels::sanadi(*v), sanadi.contains(v), next).hint(labels::sanadi_hint(*v))
          })
          .collect(),
      ),
      (
        "उपसर्गः".into(),
        UPASARGAS
          .iter()
          .map(|u| {
            let next = to(
              tab,
              prayoga,
              sanadi.clone(),
              toggled(upasargas, u.to_string()),
            );
            Choice::new(*u, upasargas.iter().any(|x| x == u), next)
          })
          .collect(),
      ),
    ],
  });

  let args = DhatuArgs {
    code: x.number.clone(),
    sanadi: sanadi.to_vec(),
    upasargas: upasargas.to_vec(),
  };
  if tab == DhatuTab::Krdanta {
    match prakriya::krdantas(&args) {
      Ok(groups) => blocks.extend(groups.into_iter().map(|g| krt_list(&args, g))),
      // The choices above stay, to take one back.
      Err(e) => blocks.push(Block::Note(e.to_string())),
    }
    return Ok(Page::new(title, blocks));
  }
  let c = match prakriya::conjugate(&args, prayoga) {
    Ok(c) => c,
    Err(e) => {
      blocks.push(Block::Note(e.to_string()));
      return Ok(Page::new(title, blocks));
    }
  };
  if c.tables.is_empty() {
    blocks.push(Block::Note("No forms in this prayoga.".into()));
  }
  if !chosen.is_empty() && !c.stems.is_empty() {
    let spec = WordSpec::Dhatu {
      dhatu: args.clone(),
    };
    blocks.push(Block::Links {
      label: "New root".into(),
      items: c
        .stems
        .iter()
        .map(|t| (t.clone(), Route::derive(spec.clone(), Some(t))))
        .collect(),
    });
  }
  for p in &c.tables {
    blocks.push(heading(labels::pada(p.pada), ""));
    let table = |l: &LakaraTable| {
      let rows = PurushaId::ALL.iter().zip(&l.forms).map(|(pu, row)| {
        let cells = VacanaId::ALL.iter().zip(row).map(|(va, f)| {
          let spec = WordSpec::Tinanta {
            dhatu: args.clone(),
            prayoga,
            lakara: l.lakara,
            purusha: *pu,
            vacana: *va,
            pada: Some(p.pada),
          };
          cell(f, mark, |f| Some(Route::derive(spec.clone(), Some(f))))
        });
        (labels::purusha(*pu).to_string(), cells.collect())
      });
      Table {
        title: labels::lakara(l.lakara).into(),
        hint: labels::lakara_hint(l.lakara).into(),
        // (the full names would not fit beside each other)
        cols: vacanas().iter().map(|v| v.replace("वचनम्", "")).collect(),
        rows: rows.collect(),
      }
    };
    // a few to a block: the list shows, and scrolls to, one block at a time
    for part in p.lakaras.chunks(6) {
      blocks.push(Block::Grid(part.iter().map(table).collect()));
    }
  }
  Ok(Page {
    focus: focus(&blocks),
    ..Page::new(title, blocks)
  })
}

fn krt_list(args: &DhatuArgs, g: KrtGroup) -> Block {
  let items = g.items.into_iter().map(|k| {
    let stem = StemArgs::Krdanta {
      dhatu: args.clone(),
      krt: k.krt.clone(),
      lakara: k.lakara,
      prayoga: k.prayoga,
    };
    let extra: Vec<&str> = [
      (k.lakara == Some(LakaraId::Lrt)).then_some("लृट्"),
      (k.prayoga == Some(PrayogaId::Karmani)).then_some("कर्मणि"),
    ]
    .into_iter()
    .flatten()
    .collect();
    Derived {
      label: if extra.is_empty() {
        k.label
      } else {
        format!("{} ({})", k.label, extra.join(", "))
      },
      gloss: k.gloss.unwrap_or_default(),
      forms: forms(&k.forms, |f| {
        Some(Route::derive(
          WordSpec::Stem { stem: stem.clone() },
          Some(f),
        ))
      }),
      decline: k.lingas.first().map(|l| Route::stem(stem.clone(), *l)),
    }
  });
  Block::List {
    title: g.label,
    items: items.collect(),
  }
}

// ---- stems ----

pub(super) fn noun(
  s: &Store,
  stem: &StemArgs,
  linga: LingaId,
  tab: NounTab,
  mark: Option<&str>,
) -> Result<Page, String> {
  let typed = match stem {
    StemArgs::Basic { stem } => Some(stem.trim().to_string()),
    _ => None,
  };
  if typed.as_deref() == Some("") {
    return Ok(Page::default());
  }
  let at = |stem: &StemArgs, linga, tab| Route::Noun {
    stem: stem.clone(),
    linga,
    tab,
    mark: mark.map(String::from),
  };
  let d = prakriya::decline(stem, linga);
  let title = match &d {
    Ok(d) if !d.stems.is_empty() => d.stems.join(" / "),
    _ => typed.clone().unwrap_or_default(),
  };
  let mut blocks = vec![Block::Title {
    text: title.clone(),
    sub: match stem {
      StemArgs::Basic { .. } => String::new(),
      StemArgs::Krdanta { .. } => "a kṛdanta stem".into(),
      StemArgs::Taddhitanta { stem, .. } => format!("from {stem}, with a taddhita suffix"),
      StemArgs::Samasa { padas, .. } => padas
        .iter()
        .map(|p| p.stem.as_str())
        .collect::<Vec<_>>()
        .join(" + "),
    },
    tags: vec![],
  }];
  // a typed word that is itself a form: गच्छता is of गच्छत्
  if let Some(t) = &typed
    && mark.is_none()
    && let Ok(w) = s.word(t)
  {
    let mut items: Vec<(String, Route)> = Vec::new();
    for a in w.word.analyses.iter().filter(|a| a.lemma != *t) {
      if let Some(WordSpec::Subanta { stem, linga, .. }) = &a.word {
        let name = format!("{} · {}", a.lemma, labels::tags(a).join(" "));
        if items.len() < 4 && !items.iter().any(|i| i.0 == name) {
          let to = Route::Noun {
            stem: stem.clone(),
            linga: *linga,
            tab: NounTab::Forms,
            mark: Some(w.word.text.clone()),
          };
          items.push((name, to));
        }
      }
    }
    if !items.is_empty() {
      blocks.push(Block::Links {
        label: format!("{t} is also a form of"),
        items,
      });
    }
  }
  if let StemArgs::Samasa { padas, samasa_type } = stem {
    let kind = |k: SamasaKind| {
      let (l, h) = labels::samasa(k);
      let stem = StemArgs::Samasa {
        padas: padas.clone(),
        samasa_type: k,
      };
      Choice::new(l, k == *samasa_type, at(&stem, linga, tab)).hint(h)
    };
    blocks.push(Block::Choices {
      label: "समासः".into(),
      style: Style::Chips,
      items: SamasaKind::ALL.iter().map(|k| kind(*k)).collect(),
    });
    if *samasa_type == SamasaKind::Tatpurusha {
      for (i, p) in padas.iter().enumerate().take(padas.len() - 1) {
        let case = |v: VibhaktiId| {
          let mut padas = padas.clone();
          padas[i].vibhakti = v;
          let stem = StemArgs::Samasa {
            padas,
            samasa_type: *samasa_type,
          };
          Choice::new(labels::vibhakti(v), p.vibhakti == v, at(&stem, linga, tab))
        };
        blocks.push(Block::Choices {
          label: p.stem.clone(),
          style: Style::Segment,
          items: VibhaktiId::ALL[..7].iter().map(|v| case(*v)).collect(),
        });
      }
    }
  }
  if typed.is_some() {
    let tabs = [
      (NounTab::Forms, "सुबन्तम्", "Declension"),
      (NounTab::Feminine, "स्त्रीप्रत्ययः", "Feminine"),
      (NounTab::Taddhita, "तद्धितः", "Derived nouns"),
    ];
    blocks.push(Block::Choices {
      label: String::new(),
      style: Style::Tabs,
      items: tabs
        .iter()
        .map(|(t, l, h)| Choice::new(*l, *t == tab, at(stem, linga, *t)).hint(*h))
        .collect(),
    });
  }
  match tab {
    NounTab::Feminine => {
      let all = prakriya::stryantas(stem).map_err(|e| e.to_string())?;
      if all.is_empty() {
        blocks.push(Block::Note(
          "The grammar makes no feminine stem from this one.".into(),
        ));
      } else {
        let spec = WordSpec::Stryanta { stem: stem.clone() };
        blocks.push(Block::List {
          title: String::new(),
          items: all
            .iter()
            .map(|f| Derived {
              label: "स्त्रीलिङ्गम्".into(),
              gloss: "feminine".into(),
              forms: vec![Form {
                text: f.clone(),
                to: Some(Route::derive(spec.clone(), Some(f))),
              }],
              decline: Some(Route::noun(f, LingaId::Stri)),
            })
            .collect(),
        });
      }
      return Ok(Page::new(title, blocks));
    }
    NounTab::Taddhita => {
      let base = typed.clone().unwrap_or_else(|| title.clone());
      let all = prakriya::taddhitas(&base).map_err(|e| e.to_string())?;
      let item = |f: TaddhitaForm| {
        let stem = StemArgs::Taddhitanta {
          stem: base.clone(),
          taddhita: f.taddhita,
        };
        Derived {
          label: f.label,
          gloss: f.gloss.unwrap_or_default(),
          forms: forms(&f.forms, |x| {
            Some(Route::derive(
              WordSpec::Stem { stem: stem.clone() },
              Some(x),
            ))
          }),
          decline: Some(Route::stem(stem.clone(), f.linga)),
        }
      };
      let (common, rest): (Vec<_>, Vec<_>) = all.into_iter().partition(|f| f.gloss.is_some());
      for (title, part) in [("Common suffixes", common), ("Others that apply", rest)] {
        if !part.is_empty() {
          blocks.push(Block::List {
            title: title.into(),
            items: part.into_iter().map(item).collect(),
          });
        }
      }
      return Ok(Page::new(title, blocks));
    }
    NounTab::Forms => {}
  }

  blocks.push(Block::Choices {
    label: String::new(),
    style: Style::Segment,
    items: LingaId::ALL
      .iter()
      .map(|l| Choice::new(labels::linga(*l), *l == linga, at(stem, *l, tab)))
      .collect(),
  });
  let d = match d {
    Ok(d) => d,
    Err(e) => {
      blocks.push(Block::Note(e.to_string()));
      return Ok(Page::new(title, blocks));
    }
  };
  let rows = VibhaktiId::ALL.iter().zip(&d.forms).map(|(vi, row)| {
    let cells = VacanaId::ALL.iter().zip(row).map(|(va, f)| {
      let spec = WordSpec::Subanta {
        stem: stem.clone(),
        linga,
        vibhakti: *vi,
        vacana: *va,
      };
      cell(f, mark, |f| Some(Route::derive(spec.clone(), Some(f))))
    });
    (labels::vibhakti(*vi).to_string(), cells.collect())
  });
  blocks.push(Block::Table(Table {
    cols: vacanas(),
    rows: rows.collect(),
    ..Default::default()
  }));
  let look = typed.unwrap_or_else(|| d.stems.first().cloned().unwrap_or_default());
  let tables = s.paradigms_of(&look).unwrap_or_default();
  let links = |of: &dyn Fn(&ParadigmSummary) -> bool| {
    let of: Vec<&ParadigmSummary> = tables
      .iter()
      .filter(|p| p.lemma == look && of(p))
      .take(8)
      .collect();
    let links = table_choices(&of, None, mark)
      .into_iter()
      .map(|c| (c.label, c.to));
    links.collect::<Vec<_>>()
  };
  for (label, items) in [
    (
      "As ashtadhyayi.com has it",
      links(&|p| p.source == "ashtadhyayi_shabda"),
    ),
    (
      "As Heritage has it",
      links(&|p| p.source == "heritage_decl"),
    ),
  ] {
    if !items.is_empty() {
      blocks.push(Block::Links {
        label: label.into(),
        items,
      });
    }
  }
  blocks.push(Block::Actions(vec![(
    Act::Open,
    format!("{look} in the dictionaries"),
    Route::word(look.clone()),
  )]));
  Ok(Page::new(title, blocks))
}

// ---- derivations ----

/// What is derived: `राम · पुंलिङ्गम् · तृतीया एकवचनम्`.
fn context(spec: &WordSpec) -> String {
  let root = |d: &DhatuArgs| {
    let bare = prakriya::root(&d.code).and_then(|r| r.roots.into_iter().next());
    let parts = d
      .upasargas
      .iter()
      .cloned()
      .chain(bare)
      .chain(d.sanadi.iter().map(|s| labels::sanadi(*s).to_string()));
    parts.collect::<Vec<_>>().join(" + ")
  };
  let name = |s: &StemArgs| match s {
    StemArgs::Krdanta { dhatu, krt, .. } => {
      format!(
        "{} + {}",
        root(dhatu),
        sans_dict::vidyut::to_deva(krt.trim_end_matches('~'))
      )
    }
    StemArgs::Taddhitanta { stem, taddhita } => {
      format!(
        "{stem} + {}",
        sans_dict::vidyut::to_deva(taddhita.trim_end_matches('~'))
      )
    }
    s => stem_text(s).unwrap_or_default(),
  };
  match spec {
    WordSpec::Tinanta {
      dhatu,
      prayoga,
      lakara,
      purusha,
      vacana,
      ..
    } => format!(
      "{} · {} · {} {} · {}",
      root(dhatu),
      labels::lakara(*lakara),
      labels::purusha_full(*purusha),
      labels::vacana(*vacana),
      labels::prayoga(*prayoga)
    ),
    WordSpec::Subanta {
      stem,
      linga,
      vibhakti,
      vacana,
    } => format!(
      "{} · {} · {} {}",
      name(stem),
      labels::linga(*linga),
      labels::vibhakti(*vibhakti),
      labels::vacana(*vacana)
    ),
    WordSpec::Stem { stem } => name(stem),
    WordSpec::Stryanta { stem } => format!("{} · स्त्रीप्रत्ययः", name(stem)),
    WordSpec::Dhatu { dhatu } => root(dhatu),
    WordSpec::Vakya { words } => words.join(" + "),
  }
}

/// Where a rule is from, when it is no sūtra.
fn rule_source(s: &RuleSource) -> &'static str {
  match s {
    RuleSource::Varttika => "वार्तिकम्",
    RuleSource::Dhatupatha => "धातुपाठः",
    RuleSource::Unadipatha => "उणादिपाठः",
    RuleSource::Linganushasana => "लिङ्गानुशासनम्",
    RuleSource::Phit => "फिट्सूत्रम्",
    RuleSource::Kashika => "काशिका",
    RuleSource::Kaumudi => "सिद्धान्तकौमुदी",
    RuleSource::Ashtadhyayi | RuleSource::Other => "",
  }
}

pub(super) fn derive(spec: &WordSpec, form: Option<&str>) -> Result<Page, String> {
  let all = prakriya::derive(spec).map_err(|e| e.to_string())?;
  let at = all
    .iter()
    .position(|d| Some(d.text.as_str()) == form)
    .unwrap_or(0);
  let several = all.len() > 1;
  let results: Vec<Choice> = all
    .iter()
    .enumerate()
    .map(|(i, d)| {
      Choice::new(
        d.text.clone(),
        i == at,
        Route::derive(spec.clone(), Some(&d.text)),
      )
    })
    .collect();
  let Some(d) = all.into_iter().nth(at) else {
    return Ok(Page::new(
      "प्रक्रिया",
      vec![Block::Note("The grammar gives no such form.".into())],
    ));
  };
  let sutra = |r: &RuleRef| {
    let own = !matches!(r.source, RuleSource::Kaumudi);
    r.sutra_id.clone().filter(|_| own).map(Route::sutra)
  };
  let mut blocks = vec![Block::Title {
    text: d.text.clone(),
    sub: context(spec),
    tags: vec![],
  }];
  if several {
    blocks.push(Block::Choices {
      label: String::new(),
      style: Style::Segment,
      items: results,
    });
  }
  if !d.optional_rules.is_empty() {
    let rule = |o: &OptionalRule| (o.rule.code.clone(), sutra(&o.rule), o.applied);
    blocks.push(Block::Optional(d.optional_rules.iter().map(rule).collect()));
  }
  // (a step that repeats the one before exactly says nothing)
  let mut before = String::new();
  let mut steps: Vec<Block> = Vec::new();
  for st in d.steps {
    let terms: Vec<(String, bool)> = st.terms.into_iter().map(|t| (t.text, t.changed)).collect();
    let text: Vec<&str> = terms.iter().map(|t| t.0.as_str()).collect();
    let key = format!("{}|{}", st.rule.code, text.join("+"));
    if key == before {
      continue;
    }
    before = key;
    let source = rule_source(&st.rule.source);
    steps.push(Block::Step {
      to: sutra(&st.rule),
      code: st.rule.code,
      rule: [source, st.rule.text.as_deref().unwrap_or("")]
        .iter()
        .filter(|t| !t.is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join(" · "),
      terms,
      last: false,
    });
  }
  if let Some(Block::Step { last, .. }) = steps.last_mut() {
    *last = true;
  }
  blocks.extend(steps);
  Ok(Page::new(d.text, blocks))
}
