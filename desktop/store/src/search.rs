//! Search, as the web API's `/api/search` and `/api/suggest` (`src/routes/search.rs`: keep the
//! two in step; the helpers they share are `sans_dict::translit` and `sans_dict::vidyut`).
//!
//! Sanskrit cascade: exact SLP1 key, also in the word's other spellings (संचार ↔ सञ्चार) →
//! inflected form (the inflection tables and vidyut's kosha, side by side), ending variants
//! (ज्ञानम् ↔ ज्ञान) and near spellings (तत्त्व ↔ तत्व) → loose key equality → prefix; when nothing
//! matched, trigram "did you mean" over the loose keys. English: FTS5 + `ts_rank_cd`.

use crate::english::{En, rank_cd, read_varint};
use crate::store::{Result, Store, arr_i, arr_s, entry_of};
use crate::types::*;
use rusqlite::Connection;
use sans_dict::translit::{
  canon_key, deva_key, ending_variants, form_spellings, is_archaic, loose_key, near_spellings,
  prefix_ranges, query_keys, root_variants, slp1_to_deva, spellings, visarga_stems,
};
use sans_dict::vidyut::kosha::{self, PadaInfo, PadaKind};
use sans_dict::vidyut::{prakriya, sandhi};
use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

const SOURCE_RANK: [&str; 4] = [
  "ashtadhyayi_shabda",
  "heritage_decl",
  "heritage_kridanta",
  "heritage_conj",
];
/// Most kosha analyses returned for one search.
const MAX_VIDYUT_FORMS: usize = 24;

static EN: LazyLock<En> = LazyLock::new(En::new);

/// How a Sanskrit search found an entry, best first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Match {
  Exact,
  Spelling,
  Form,
  Near,
  Loose,
  Prefix,
}

impl Match {
  fn label(self) -> &'static str {
    match self {
      Match::Exact | Match::Spelling => "exact",
      Match::Form => "form",
      Match::Near | Match::Loose => "fuzzy",
      Match::Prefix => "prefix",
    }
  }
}

struct KeyMatch {
  entry_id: i64,
  dictionary_id: i64,
  key: String,
}

/// Entry → its dictionary and best match.
#[derive(Default)]
struct Hits(HashMap<i64, (i64, Match)>);

impl Hits {
  fn add(&mut self, rows: Vec<KeyMatch>, kind: impl Fn(&str) -> Match) {
    for r in rows {
      let found = kind(&r.key);
      self
        .0
        .entry(r.entry_id)
        .and_modify(|(_, best)| *best = found.min(*best))
        .or_insert((r.dictionary_id, found));
    }
  }
}

/// The strings in order, each once.
fn unique(keys: impl IntoIterator<Item = String>) -> Vec<String> {
  let mut seen = HashSet::new();
  keys
    .into_iter()
    .filter(|k| !k.is_empty() && seen.insert(k.clone()))
    .collect()
}

fn dict_filter(dicts: &Option<Vec<i64>>) -> (&'static str, Vec<i64>) {
  match dicts {
    Some(d) => (" AND dictionary_id IN rarray(?2)", d.clone()),
    None => ("", vec![]),
  }
}

fn match_keys(
  c: &Connection,
  loose: bool,
  keys: &[String],
  dicts: &Option<Vec<i64>>,
) -> Result<Vec<KeyMatch>> {
  if keys.is_empty() {
    return Ok(vec![]);
  }
  let col = if loose { "key_loose" } else { "key_slp1" };
  let (filter, ids) = dict_filter(dicts);
  let sql = format!(
    "SELECT entry_id, dictionary_id, {col} FROM entry_keys WHERE {col} IN rarray(?1){filter} LIMIT 5000"
  );
  let mut st = c.prepare_cached(&sql)?;
  let map = |r: &rusqlite::Row| {
    Ok(KeyMatch {
      entry_id: r.get(0)?,
      dictionary_id: r.get(1)?,
      key: r.get(2)?,
    })
  };
  if dicts.is_some() {
    st.query_map((arr_s(keys), arr_i(&ids)), map)?.collect()
  } else {
    st.query_map([arr_s(keys)], map)?.collect()
  }
}

// ---- inflected forms: the tables ----

struct FormRow {
  id: i64,
  source: String,
  lemma: String,
  lemma_slp1: String,
  root: Option<String>,
  root_slp1: Option<String>,
  label: Option<String>,
  form_slp1: String,
  cells: Vec<i16>,
  tables: serde_json::Value,
}

fn analyze_forms(c: &Connection, keys: &[String]) -> Result<Vec<FormAnalysis>> {
  let forms = unique(keys.iter().flat_map(|k| form_spellings(k)));
  if forms.is_empty() {
    return Ok(vec![]);
  }
  let rows = c
    .prepare_cached(
      "SELECT p.id, p.source, p.lemma, p.lemma_slp1, p.root, p.root_slp1, p.label, f.form_slp1, f.cells,
              coalesce(p.tables, l.layout)
       FROM paradigm_forms f JOIN paradigms p ON p.id = f.paradigm_id
       LEFT JOIN paradigm_layouts l ON l.id = p.layout_id
       WHERE f.form_slp1 IN rarray(?1)
       ORDER BY p.source <> 'ashtadhyayi_shabda', p.id LIMIT 120",
    )?
    .query_map([arr_s(&forms)], |r| {
      let cells: String = r.get(8)?;
      let tables: Option<String> = r.get(9)?;
      Ok(FormRow {
        id: r.get(0)?,
        source: r.get(1)?,
        lemma: r.get(2)?,
        lemma_slp1: r.get(3)?,
        root: r.get(4)?,
        root_slp1: r.get(5)?,
        label: r.get(6)?,
        form_slp1: r.get(7)?,
        cells: cells.split(',').filter_map(|x| x.parse().ok()).collect(),
        tables: tables.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default(),
      })
    })?
    .collect::<Result<Vec<_>>>()?;
  Ok(merge_forms(rows, keys))
}

/// One analysis per (lemma, root, source), however spelled, in [`SOURCE_RANK`] order. A form that
/// is its own stem is skipped; a Heritage stem that is also a kṛdanta of some root is shown once,
/// with the root.
fn merge_forms(rows: Vec<FormRow>, typed: &[String]) -> Vec<FormAnalysis> {
  let rows: Vec<(String, FormRow)> = rows
    .into_iter()
    .map(|r| (canon_key(&r.lemma_slp1), r))
    .filter(|(lemma, r)| *lemma != canon_key(&r.form_slp1))
    .collect();
  let kridanta_lemmas: HashSet<String> = rows
    .iter()
    .filter(|(_, r)| r.source == "heritage_kridanta")
    .map(|(lemma, _)| lemma.clone())
    .collect();
  let mut out: Vec<FormAnalysis> = Vec::new();
  for (lemma_key, r) in rows {
    if r.source == "heritage_decl" && kridanta_lemmas.contains(&lemma_key) {
      continue;
    }
    let root_key = r.root_slp1.as_deref().map(canon_key);
    let mut analysis = sans_dict::paradigm_layout::describe_cells(&r.tables, &r.cells);
    if let Some(l) = r
      .label
      .as_deref()
      .filter(|_| r.source == "heritage_decl" || r.source == "heritage_kridanta")
      && !analysis.starts_with(l)
    {
      analysis = format!("{l} · {analysis}");
    }
    if r.source == "heritage_conj"
      && let Some(l) = &r.label
    {
      analysis = format!("{l} · {analysis}");
    }
    match out
      .iter_mut()
      .find(|f| f.lemma_key == lemma_key && f.root_key == root_key && f.source == r.source)
    {
      Some(f) => {
        let parts = if r.source == "heritage_conj" {
          vec![analysis.as_str()]
        } else {
          analysis.split("; ").collect()
        };
        for part in parts {
          if f.analysis != part && !f.analysis.split("; ").any(|a| a == part) {
            f.analysis = format!("{}; {part}", f.analysis);
          }
        }
        if typed.iter().any(|t| t == &r.form_slp1) && !typed.iter().any(|t| *t == deva_key(&f.form))
        {
          f.form = slp1_to_deva(&r.form_slp1);
        }
        f.paradigm_ids.push(r.id);
        f.cells.push(r.cells.clone());
      }
      None => out.push(FormAnalysis {
        form: slp1_to_deva(&r.form_slp1),
        lemma: r.lemma,
        root: r.root,
        analysis,
        source: r.source,
        paradigm_ids: vec![r.id],
        cells: vec![r.cells.clone()],
        lemma_key,
        root_key,
      }),
    }
  }
  out.sort_by_key(|f| SOURCE_RANK.iter().position(|s| *s == f.source).unwrap_or(9));
  out
}

// ---- inflected forms: the kosha ----

#[derive(Default)]
struct KoshaForms {
  forms: Vec<PadaInfo>,
  keys: Vec<String>,
}

fn kosha_forms(q: &str, keys: &[String]) -> KoshaForms {
  let words = q
    .split_whitespace()
    .filter(|w| w.chars().any(char::is_alphabetic))
    .count();
  if words != 1 {
    return KoshaForms::default();
  }
  let mut forms = analyze_words(keys.iter().flat_map(|k| pausal_words(k)));
  if forms.is_empty()
    && q.is_ascii()
    && let Some(k) = keys.first()
  {
    forms = analyze_words(
      pausal_words(k)
        .iter()
        .flat_map(|w| kosha::spellings(w))
        .collect::<Vec<_>>(),
    );
  }
  let mut keys = Vec::new();
  for k in forms.iter().flat_map(lemma_keys) {
    if !keys.contains(&k) {
      keys.push(k);
    }
  }
  KoshaForms { forms, keys }
}

fn pausal_words(key: &str) -> Vec<String> {
  let word = sandhi::pada_final(key);
  let mut out = sandhi::final_variants(key);
  out.retain(|v| canon_key(v) != canon_key(&word));
  out.insert(0, word);
  out
}

fn analyze_words(words: impl IntoIterator<Item = String>) -> Vec<PadaInfo> {
  let mut out: Vec<PadaInfo> = Vec::new();
  for w in words {
    for i in kosha::analyses(&w) {
      if out.len() == MAX_VIDYUT_FORMS {
        return out;
      }
      if !out.iter().any(|o| o.key == i.key) {
        out.push(i);
      }
    }
  }
  out
}

fn lemma_keys(i: &PadaInfo) -> Vec<String> {
  let mut out = Vec::new();
  if i.kind == PadaKind::Tinanta {
    out.extend(dhatu_keys(&i.lemma));
  } else {
    let k = deva_key(&i.lemma);
    out.extend(root_variants(&k, &k));
  }
  if let Some(d) = &i.dhatu {
    out.extend(dhatu_keys(d));
  }
  out
}

fn dhatu_keys(label: &str) -> Vec<String> {
  let parts: Vec<String> = label
    .split(" + ")
    .filter(|p| !matches!(*p, "णिच्" | "सन्" | "यङ्" | "यङ्लुक्"))
    .map(|p| if p == "आङ्" { "आ" } else { p }.to_string())
    .collect();
  let Some(root) = parts.last().map(|r| deva_key(r)) else {
    return vec![];
  };
  let mut out = root_variants(&root, &root);
  if parts.len() > 1 {
    let joined = prakriya::join_root(&parts).unwrap_or_default();
    out.extend(joined.iter().map(|j| deva_key(j)));
  }
  out
}

fn form_keys(
  keys: &[String],
  forms: &[FormAnalysis],
  kosha: Vec<String>,
  fallback_visarga: bool,
) -> Vec<String> {
  let tables = forms
    .iter()
    .flat_map(|f| std::iter::once(&f.lemma_key).chain(&f.root_key))
    .flat_map(|k| root_variants(k, k));
  let endings = keys.iter().flat_map(|k| {
    ending_variants(k).into_iter().chain(
      fallback_visarga
        .then(|| visarga_stems(k))
        .into_iter()
        .flatten(),
    )
  });
  let mut seen: HashSet<String> = keys.iter().map(|k| canon_key(k)).collect();
  tables
    .chain(kosha)
    .chain(endings)
    .filter(|k| seen.insert(canon_key(k)))
    .flat_map(|k| spellings(&k))
    .collect()
}

impl Store {
  /// Search in Sanskrit (`english = false`) or English. `limit`: entries per work.
  pub fn search(
    &self,
    q: &str,
    english: bool,
    dicts: Option<Vec<i64>>,
    limit: usize,
  ) -> Result<SearchResponse> {
    let q = q.trim();
    if q.is_empty() {
      return Ok(SearchResponse {
        mode: if english { "en" } else { "sa" },
        ..Default::default()
      });
    }
    if english {
      return self.english(q, &dicts, limit);
    }
    let keys = query_keys(q);
    let mut hits = Hits::default();
    let word_keys = unique(
      keys
        .iter()
        .cloned()
        .chain(keys.iter().flat_map(|k| spellings(k))),
    );

    // The kosha on another thread while the tables are read (its first use decompresses it).
    let (kq, kk) = (q.to_string(), keys.clone());
    let kosha_job = std::thread::spawn(move || kosha_forms(&kq, &kk));

    let (exact_rows, forms) = self.with(|c| {
      Ok((
        match_keys(c, false, &word_keys, &dicts)?,
        analyze_forms(c, &keys)?,
      ))
    })?;
    let vidyut = kosha_job.join().unwrap_or_default();
    hits.add(exact_rows, |k| {
      if keys.iter().any(|t| t == k) {
        Match::Exact
      } else {
        Match::Spelling
      }
    });
    let exact_hits = hits.0.len();

    let fallback_visarga = forms.is_empty() && vidyut.forms.is_empty();
    let fkeys = form_keys(&keys, &forms, vidyut.keys, fallback_visarga);
    let near = keys.iter().flat_map(|k| near_spellings(k));
    let looked_up: HashSet<String> = word_keys.into_iter().collect();
    let more: Vec<String> = unique(fkeys.iter().cloned().chain(near))
      .into_iter()
      .filter(|k| !looked_up.contains(k))
      .collect();
    let fkeys: HashSet<String> = fkeys.into_iter().collect();
    let more_rows = self.with(|c| match_keys(c, false, &more, &dicts))?;
    hits.add(more_rows, |k| {
      if fkeys.contains(k) {
        Match::Form
      } else {
        Match::Near
      }
    });

    let loose = unique(keys.iter().map(|k| loose_key(k)).filter(|k| k.len() >= 2));
    if hits.0.len() < 5 || (forms.is_empty() && exact_hits < 5) {
      let rows = self.with(|c| match_keys(c, true, &loose, &dicts))?;
      hits.add(rows, |_| Match::Loose);
    }

    if hits.0.is_empty()
      && let Some(k) = keys.first().filter(|k| k.len() >= 3)
    {
      let rows = self.with(|c| {
        let (filter, ids) = dict_filter(&dicts);
        let filter = filter.replace("?2", "?3");
        let mut st = c.prepare_cached(&format!(
          "SELECT entry_id, dictionary_id, key_slp1 FROM entry_keys WHERE key_slp1 >= ?1 AND key_slp1 < ?2{filter}
           ORDER BY key_slp1 LIMIT 200"
        ))?;
        let mut out = Vec::new();
        for (lo, hi) in prefix_ranges(k) {
          let map = |r: &rusqlite::Row| Ok(KeyMatch { entry_id: r.get(0)?, dictionary_id: r.get(1)?, key: r.get(2)? });
          let rows: Vec<KeyMatch> = if dicts.is_some() {
            st.query_map((lo, hi, arr_i(&ids)), map)?.collect::<Result<_>>()?
          } else {
            st.query_map((lo, hi), map)?.collect::<Result<_>>()?
          };
          out.extend(rows);
          if out.len() >= 200 {
            out.truncate(200);
            break;
          }
        }
        Ok(out)
      })?;
      hits.add(rows, |_| Match::Prefix);
    }

    let mut did_you_mean = Vec::new();
    if hits.0.is_empty()
      && let Some(l) = loose.first()
    {
      did_you_mean = self
        .similar(l)
        .into_iter()
        .map(|k| slp1_to_deva(&k))
        .collect();
    }

    let groups = self.load_groups(hits, limit)?;
    Ok(SearchResponse {
      query: q.to_string(),
      slp1: keys,
      mode: "sa",
      groups,
      forms,
      vidyut_forms: vidyut.forms,
      did_you_mean,
    })
  }

  fn load_groups(&self, Hits(hits): Hits, limit: usize) -> Result<Vec<DictionaryHits>> {
    let mut per_dict: HashMap<i64, Vec<(Match, i64)>> = HashMap::new();
    for (e, (d, found)) in hits {
      per_dict.entry(d).or_default().push((found, e));
    }
    let mut wanted = Vec::new();
    for v in per_dict.values_mut() {
      v.sort();
      wanted.extend(v.iter().take(limit).map(|x| x.1));
    }
    let mut by_id: HashMap<i64, Entry> = self
      .entries_by_ids(&wanted)?
      .into_iter()
      .map(|e| (e.id, e))
      .collect();
    let mut groups = Vec::new();
    for d in self.dictionaries() {
      let Some(v) = per_dict.get(&d.id) else {
        continue;
      };
      let mut items: Vec<(Match, i64, EntryHit)> = Vec::new();
      for (found, id) in v.iter().take(limit) {
        if let Some(entry) = by_id.remove(id) {
          let seq = entry.seq;
          items.push((
            *found,
            seq,
            EntryHit {
              entry,
              match_kind: found.label(),
              snippet: None,
            },
          ));
        }
      }
      items.sort_by_key(|x| (x.0, x.1));
      groups.push(DictionaryHits {
        total: v.len() as i64,
        dictionary: d.clone(),
        entries: items.into_iter().map(|x| x.2).collect(),
      });
    }
    Ok(groups)
  }

  /// English mode (the web API's ranking: exact English headword or IndoWordNet term first, then
  /// headword prefix × 3 × cover density × 5 when the words are in the first 40 chars of the
  /// gloss, ties → shorter gloss, book order).
  fn english(&self, q: &str, dicts: &Option<Vec<i64>>, limit: usize) -> Result<SearchResponse> {
    let en = &*EN;
    let ql = en.query(q);
    let empty = SearchResponse {
      query: q.to_string(),
      mode: "en",
      ..Default::default()
    };
    if ql.is_empty() {
      return Ok(empty);
    }
    let iwn = self
      .dictionary_by_slug("indowordnet")
      .map(|d| d.id)
      .unwrap_or(-1);
    let lq = q.to_lowercase();
    struct Cand {
      id: i64,
      dict: i64,
      key: (i32, f64, i64, i64),
    }
    let cands = self.with(|c| {
      let mut ids = Vec::new();
      let mut lex = c.prepare_cached("SELECT id FROM lexicon WHERE lexeme = ?1")?;
      for l in &ql {
        match lex.query_row([l], |r| r.get::<_, i64>(0)) {
          Ok(i) => ids.push(i as u64),
          Err(rusqlite::Error::QueryReturnedNoRows) => return Ok(vec![]),
          Err(e) => return Err(e),
        }
      }
      let m = ql
        .iter()
        .map(|l| format!("\"{}\"", l.replace('"', "")))
        .collect::<Vec<_>>()
        .join(" ");
      let mut st = c.prepare_cached(
        "SELECT e.id, e.dictionary_id, e.seq, e.headword, g.nchars, g.lex,
                CASE WHEN e.dictionary_id = ?2 THEN e.gloss_en END
         FROM entries_fts JOIN entries e ON e.id = entries_fts.rowid JOIN gloss_lex g ON g.id = e.id
         WHERE entries_fts MATCH ?1",
      )?;
      let mut rows = st.query((&m, iwn))?;
      let mut out = Vec::new();
      let mut items = Vec::new();
      while let Some(r) = rows.next()? {
        let (id, dict, seq): (i64, i64, i64) = (r.get(0)?, r.get(1)?, r.get(2)?);
        if let Some(d) = dicts
          && !d.contains(&dict)
        {
          continue;
        }
        let hw = r.get::<_, String>(3)?.to_lowercase();
        let gloss: Option<String> = r.get(6)?;
        let (mut first_eq, mut in_first) = (false, false);
        if let Some(g) = &gloss {
          let first = g.split(" — ").next().unwrap_or("").to_lowercase();
          first_eq = first.split(", ").next().unwrap_or("") == lq;
          in_first = first.split(", ").any(|t| t == lq);
        }
        let tier = if hw == lq || first_eq {
          2
        } else if in_first {
          1
        } else {
          0
        };
        let pref = if hw.starts_with(&lq) { 3.0 } else { 1.0 };
        let b = r.get_ref(5)?.as_blob()?;
        let mut i = 0;
        let doclen = read_varint(b, &mut i) as usize;
        let nh = read_varint(b, &mut i) as usize;
        let mut head = 0u64;
        for _ in 0..nh {
          let x = read_varint(b, &mut i);
          if let Some(k) = ids.iter().position(|y| *y == x) {
            head |= 1 << k.min(63);
          }
        }
        items.clear();
        let mut pos = 0u32;
        for _ in 0..doclen {
          pos += read_varint(b, &mut i) as u32;
          let x = read_varint(b, &mut i);
          if let Some(k) = ids.iter().position(|y| *y == x) {
            items.push((pos, k));
          }
        }
        let f40 = if head.count_ones() as usize == ids.len().min(64) {
          5.0
        } else {
          1.0
        };
        let score = pref * rank_cd(&items, ids.len(), doclen) * f40;
        out.push(Cand {
          id,
          dict,
          key: (tier, score, r.get(4)?, seq),
        });
      }
      Ok(out)
    })?;
    if cands.is_empty() {
      return Ok(empty);
    }
    let mut by: HashMap<i64, Vec<Cand>> = HashMap::new();
    for c in cands {
      by.entry(c.dict).or_default().push(c);
    }
    let mut wanted = Vec::new();
    let mut totals = HashMap::new();
    for (d, v) in by.iter_mut() {
      totals.insert(*d, v.len() as i64);
      v.sort_by(|a, b| {
        b.key
          .0
          .cmp(&a.key.0)
          .then(b.key.1.total_cmp(&a.key.1))
          .then(a.key.2.cmp(&b.key.2))
          .then(a.key.3.cmp(&b.key.3))
      });
      wanted.extend(v.iter().take(limit).map(|c| c.id));
    }
    let (entries, glosses) = self.with(|c| {
      let es: Vec<Entry> = c
        .prepare_cached(
          "SELECT id, dictionary_id, seq, headword, senses, data, sutra_id, dhatu_id FROM entries WHERE id IN rarray(?1)",
        )?
        .query_map([arr_i(&wanted)], entry_of)?
        .collect::<Result<_>>()?;
      let gs: HashMap<i64, String> = c
        .prepare_cached("SELECT id, gloss_en FROM entries WHERE id IN rarray(?1)")?
        .query_map([arr_i(&wanted)], |r| Ok((r.get(0)?, r.get::<_, Option<String>>(1)?.unwrap_or_default())))?
        .collect::<Result<_>>()?;
      Ok((es, gs))
    })?;
    let mut by_id: HashMap<i64, Entry> = entries.into_iter().map(|e| (e.id, e)).collect();
    // English→Sanskrit works first, then the rest by their usual order.
    let mut order: Vec<&Dictionary> = self.dictionaries().iter().collect();
    order.sort_by_key(|d| (d.src_lang != "en", d.sort_order));
    let mut groups = Vec::new();
    for d in order {
      let Some(v) = by.get(&d.id) else { continue };
      let hits: Vec<EntryHit> = v
        .iter()
        .take(limit)
        .filter_map(|c| {
          let entry = by_id.remove(&c.id)?;
          let snippet = glosses.get(&c.id).map(|g| en.snippet(g, &ql));
          Some(EntryHit {
            entry,
            match_kind: "fulltext",
            snippet,
          })
        })
        .collect();
      groups.push(DictionaryHits {
        dictionary: d.clone(),
        entries: hits,
        total: totals[&d.id],
      });
    }
    Ok(SearchResponse {
      query: q.to_string(),
      mode: "en",
      groups,
      ..Default::default()
    })
  }

  /// Headword suggestions for what is typed so far (the web API's `/api/suggest`).
  pub fn suggest(&self, q: &str, limit: usize) -> Result<Vec<Suggestion>> {
    let keys = query_keys(q);
    let Some(typed) = keys.first() else {
      return Ok(vec![]);
    };
    let conc: Vec<i64> = self
      .dictionaries()
      .iter()
      .filter(|d| d.kind == "concordance")
      .map(|d| d.id)
      .collect();
    let rows = self.with(|c| {
      let mut st = c.prepare_cached(
        "SELECT key_slp1, count(*) FROM (SELECT key_slp1 FROM entry_keys
           WHERE key_slp1 >= ?1 AND key_slp1 < ?2 AND dictionary_id NOT IN rarray(?3)
           ORDER BY key_slp1 LIMIT ?4) GROUP BY key_slp1",
      )?;
      let mut out: Vec<(String, i64)> = Vec::new();
      for (i, (lo, hi)) in prefix_ranges(typed).into_iter().enumerate() {
        let n = if i == 0 { 600 } else { 200 };
        let rows = st.query_map((lo, hi, arr_i(&conc), n), |r| Ok((r.get(0)?, r.get(1)?)))?;
        for r in rows {
          out.push(r?);
        }
      }
      Ok(out)
    })?;
    Ok(group_suggestions(rows, typed, limit))
  }

  /// Keys whose loose form is like `loose` (pg_trgm `similarity` ≥ 0.3), best first, at most 8.
  pub fn similar(&self, loose: &str) -> Vec<String> {
    let ix = self
      .trigrams
      .get_or_init(|| self.with(crate::trgm::Index::build).unwrap_or_default());
    ix.similar(loose)
  }

  /// Builds the "did you mean" index now (it is built on first use otherwise).
  pub fn warm_up(&self) {
    let _ = self.similar("a");
    sans_dict::vidyut::kosha::load();
  }
}

fn group_suggestions(rows: Vec<(String, i64)>, typed: &str, limit: usize) -> Vec<Suggestion> {
  let mut counts: HashMap<String, i64> = HashMap::new();
  for (k, n) in rows {
    let c = counts.entry(k).or_default();
    *c = n.max(*c);
  }
  let mut words: HashMap<String, Vec<(&str, i64)>> = HashMap::new();
  for (key, &count) in &counts {
    words.entry(canon_key(key)).or_default().push((key, count));
  }
  let archaic = is_archaic(typed);
  let mut out: Vec<((bool, usize, &str), i64)> = words
    .values()
    .filter_map(|spelled| {
      let as_typed = spelled.iter().any(|(k, _)| k.starts_with(typed));
      let count = spelled.iter().map(|(_, n)| n).sum();
      let (shown, _) = spelled.iter().min_by_key(|(k, n)| {
        let unusual = is_archaic(k) && !archaic;
        (unusual, !k.starts_with(typed), Reverse(*n), *k)
      })?;
      Some(((!as_typed, shown.len(), *shown), count))
    })
    .collect();
  out.sort();
  out.truncate(limit);
  out
    .into_iter()
    .map(|((_, _, key), count)| Suggestion {
      headword: slp1_to_deva(key),
      slp1: key.to_string(),
      count,
    })
    .collect()
}
