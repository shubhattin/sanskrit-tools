//! The lookups on the real data file (`desktop/data`, or `SANSKRIT_TOOLS_DATA`). Without it (CI's
//! checks) they pass without testing anything; the release workflow runs them with the data
//! (`REQUIRE_DATA=1` makes a missing file fail).

use dict_store::{Store, markup};
use std::sync::LazyLock;

static STORE: LazyLock<Option<Store>> = LazyLock::new(|| match Store::open_default() {
  Ok(s) => Some(s),
  Err(e) if std::env::var_os("REQUIRE_DATA").is_some() => panic!("{e}"),
  Err(e) => {
    eprintln!("skipped: {e}");
    None
  }
});

macro_rules! store {
  () => {
    match &*STORE {
      Some(s) => s,
      None => return,
    }
  };
}

#[test]
fn works() {
  let s = store!();
  assert_eq!(s.dictionaries().len(), 42);
  let mw = s.dictionary_by_slug("mw").unwrap();
  let first = s.browse(mw.id, 0, 100).unwrap();
  assert_eq!(first.len(), 100);
  let at = s.browse_jump(mw.id, "धर्म").unwrap().unwrap();
  assert_eq!(s.browse(mw.id, at, at + 1).unwrap()[0].headword, "धर्म");
}

#[test]
fn sanskrit_search() {
  let s = store!();
  // every script gives the same word
  for q in ["धर्म", "dharma", "Darma"] {
    let r = s.search(q, false, None, 20).unwrap();
    let mw = r
      .groups
      .iter()
      .find(|g| g.dictionary.slug == "mw")
      .unwrap_or_else(|| panic!("{q}"));
    assert_eq!(mw.entries[0].entry.headword, "धर्म", "{q}");
  }
  // an inflected form leads to its stem
  let r = s.search("रामेण", false, None, 20).unwrap();
  assert!(
    r.forms
      .iter()
      .any(|f| f.lemma == "राम" && f.analysis.contains("तृतीया"))
  );
  assert!(!r.vidyut_forms.is_empty());
  assert!(
    r.groups
      .iter()
      .any(|g| g.entries.iter().any(|e| e.entry.headword == "राम"))
  );
  // only the chosen works
  let mw = s.dictionary_by_slug("mw").unwrap().id;
  let r = s.search("अग्नि", false, Some(vec![mw]), 20).unwrap();
  assert!(r.groups.iter().all(|g| g.dictionary.id == mw) && !r.groups.is_empty());
  // nothing at all
  assert!(s.search("  ", false, None, 20).unwrap().groups.is_empty());
}

#[test]
fn did_you_mean() {
  let s = store!();
  // the web API's list for a misspelling has the word that was meant
  let r = s.similar("yudhisthiraka");
  assert!(r.iter().any(|k| k.starts_with("yuDizWira")), "{r:?}");
  assert!(r.len() <= 8);
}

#[test]
fn suggestions() {
  let s = store!();
  let r = s.suggest("धर्म", 12).unwrap();
  assert_eq!(r[0].headword, "धर्म");
  assert!(r.len() > 5 && r.iter().all(|x| x.count > 0));
}

#[test]
fn english_search() {
  let s = store!();
  let r = s.search("fire", true, None, 20).unwrap();
  // the English→Sanskrit works first, their own headword on top
  assert_eq!(r.groups[0].dictionary.src_lang, "en");
  assert!(
    r.groups[0].entries[0]
      .entry
      .headword
      .eq_ignore_ascii_case("fire")
  );
  let hit = &r
    .groups
    .iter()
    .find(|g| g.dictionary.slug == "mw")
    .unwrap()
    .entries[0];
  assert!(hit.snippet.as_deref().unwrap().contains('\u{1}'));
  // words in curly quotes are found (issue #28: the web API misses them)
  let n: i64 = s
    .search("enemy", true, None, 1)
    .unwrap()
    .groups
    .iter()
    .map(|g| g.total)
    .sum();
  assert!(n > 1400, "{n}");
  // stop words alone, and unknown words
  assert!(
    s.search("the of", true, None, 20)
      .unwrap()
      .groups
      .is_empty()
  );
  assert!(
    s.search("zzzqqq", true, None, 20)
      .unwrap()
      .groups
      .is_empty()
  );
}

#[test]
fn sutras_dhatus_paradigms() {
  let s = store!();
  assert_eq!(s.sutras().unwrap().len(), 3983);
  let d = s.sutra("1.1.001").unwrap().unwrap();
  assert!(d.prev.is_none() && d.next.is_some() && !d.works.is_empty());
  assert_eq!(s.dhatus().unwrap().len(), 2259);
  let bhu = s.dhatu_by_number("01.0001").unwrap().unwrap();
  let d = s.dhatu(bhu).unwrap().unwrap();
  assert_eq!(d.dhatu.root, "भू");
  assert!(!d.works.is_empty());
  let p = s.paradigms_of("राम").unwrap();
  let t = s.paradigm(p[0].id).unwrap().unwrap();
  assert!(t.tables.to_string().contains("रामेण"));
}

#[test]
fn grammar_tools() {
  let s = store!();
  let r = s.sandhi_split("रामश्चैव").unwrap();
  let parts: Vec<&str> = r[0].readings[0]
    .parts
    .iter()
    .map(|p| p.text.as_str())
    .collect();
  assert_eq!(parts, ["रामः", "च", "एव"]);
  assert!(s.word("रामेण").unwrap().word.known);
  assert!(s.sandhi_split("abc").is_err());
}

/// Every entry's markup reads into text without leftover tags (a sample of each work).
#[test]
fn markup_of_every_work() {
  let s = store!();
  for d in s.dictionaries() {
    let ids: Vec<i64> = s
      .browse(d.id, 0, 300)
      .unwrap()
      .iter()
      .map(|b| b.id)
      .collect();
    for e in s.entries_by_ids(&ids).unwrap() {
      for sense in &e.senses {
        let t = markup::plain(sense);
        for tag in ["<b>", "</b>", "<span", "<a ", "<br", "</i>"] {
          assert!(!t.contains(tag), "{} {}: {t}", d.slug, e.headword);
        }
      }
    }
  }
}
