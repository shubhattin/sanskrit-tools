//! The data file, opened read-only, and the lookups that are not search (`crate::search`).

use crate::schema::SCHEMA_VERSION;
use crate::types::*;
use rusqlite::types::Value;
use rusqlite::{Connection, OpenFlags, OptionalExtension, Row};
use sans_dict::translit::{deva_key, loose_key, query_keys, root_variants, spellings};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Mutex, OnceLock};

#[derive(Debug)]
pub enum OpenError {
  /// No `dict.db` in any of these folders
  NotFound(Vec<PathBuf>),
  /// The file is of another layout (`found`, expected [`SCHEMA_VERSION`])
  Version {
    path: PathBuf,
    found: i64,
  },
  Sqlite(PathBuf, rusqlite::Error),
}

impl std::fmt::Display for OpenError {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    match self {
      OpenError::NotFound(dirs) => {
        write!(
          f,
          "The dictionary data (data/dict.db) was not found. Looked in:"
        )?;
        for d in dirs {
          write!(f, "\n  {}", d.display())?;
        }
        write!(
          f,
          "\nSet {} to the data folder to use another one.",
          crate::paths::ENV
        )
      }
      OpenError::Version { path, found } => write!(
        f,
        "{} is data version {found}, this app reads version {SCHEMA_VERSION}. Download the data of this release.",
        path.display()
      ),
      OpenError::Sqlite(path, e) => write!(f, "Could not open {}: {e}", path.display()),
    }
  }
}

impl std::error::Error for OpenError {}

pub type Result<T> = std::result::Result<T, rusqlite::Error>;

pub struct Store {
  path: PathBuf,
  dir: PathBuf,
  pool: Mutex<Vec<Connection>>,
  dictionaries: Vec<Dictionary>,
  pub(crate) trigrams: OnceLock<crate::trgm::Index>,
  data_version: String,
}

pub(crate) fn arr_s(v: &[String]) -> Rc<Vec<Value>> {
  Rc::new(v.iter().map(|s| Value::Text(s.clone())).collect())
}
pub(crate) fn arr_i(v: &[i64]) -> Rc<Vec<Value>> {
  Rc::new(v.iter().map(|i| Value::Integer(*i)).collect())
}

fn connect(path: &Path) -> Result<Connection> {
  let c = Connection::open_with_flags(
    crate::paths::sqlite_uri(path),
    OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI | OpenFlags::SQLITE_OPEN_NO_MUTEX,
  )?;
  rusqlite::vtab::array::load_module(&c)?;
  c.execute_batch("PRAGMA cache_size = -32768; PRAGMA mmap_size = 268435456;")?;
  c.set_prepared_statement_cache_capacity(64);
  Ok(c)
}

const ENTRY_COLS: &str = "id, dictionary_id, seq, headword, senses, data, sutra_id, dhatu_id";

pub(crate) fn entry_of(r: &Row) -> Result<Entry> {
  let senses: String = r.get(4)?;
  let data: Option<String> = r.get(5)?;
  Ok(Entry {
    id: r.get(0)?,
    dictionary_id: r.get(1)?,
    seq: r.get(2)?,
    headword: r.get(3)?,
    senses: serde_json::from_str(&senses).unwrap_or_default(),
    data: data.and_then(|d| serde_json::from_str(&d).ok()),
    sutra_id: r.get(6)?,
    dhatu_id: r.get(7)?,
  })
}

fn sutra_of(r: &Row) -> Result<Sutra> {
  Ok(Sutra {
    id: r.get(0)?,
    adhyaya: r.get(1)?,
    pada: r.get(2)?,
    num: r.get(3)?,
    text: r.get(4)?,
  })
}

fn dhatu_of(r: &Row) -> Result<Dhatu> {
  Ok(Dhatu {
    id: r.get(0)?,
    number: r.get(1)?,
    upadesha: r.get(2)?,
    root: r.get(3)?,
    artha: r.get(4)?,
    gana: r.get(5)?,
    pada: r.get(6)?,
    it: r.get(7)?,
    extra: r.get(8)?,
  })
}

impl Store {
  /// Opens the data folder found by [`crate::paths::data_dir`].
  pub fn open_default() -> std::result::Result<Store, OpenError> {
    let dir = crate::paths::data_dir().map_err(OpenError::NotFound)?;
    Store::open(&dir)
  }

  pub fn open(dir: &Path) -> std::result::Result<Store, OpenError> {
    let path = dir.join("dict.db");
    if !path.is_file() {
      return Err(OpenError::NotFound(vec![dir.to_path_buf()]));
    }
    let err = |e| OpenError::Sqlite(path.clone(), e);
    let c = connect(&path).map_err(err)?;
    let found: i64 = c
      .query_row("PRAGMA user_version", [], |r| r.get(0))
      .map_err(err)?;
    if found != SCHEMA_VERSION {
      return Err(OpenError::Version { path, found });
    }
    let dictionaries = c
      .prepare(
        "SELECT id, slug, name, short_name, kind, src_lang, tgt_lang, description, attribution,
                sort_order, entry_count FROM dictionaries ORDER BY sort_order, id",
      )
      .and_then(|mut st| {
        st.query_map([], |r| {
          Ok(Dictionary {
            id: r.get(0)?,
            slug: r.get(1)?,
            name: r.get(2)?,
            short_name: r.get(3)?,
            kind: r.get(4)?,
            src_lang: r.get(5)?,
            tgt_lang: r.get(6)?,
            description: r.get(7)?,
            attribution: r.get(8)?,
            sort_order: r.get(9)?,
            entry_count: r.get(10)?,
          })
        })?
        .collect::<Result<Vec<_>>>()
      })
      .map_err(err)?;
    let data_version = c
      .query_row(
        "SELECT value FROM meta WHERE key = 'data_version'",
        [],
        |r| r.get(0),
      )
      .unwrap_or_else(|_| "?".to_string());
    Ok(Store {
      path,
      dir: dir.to_path_buf(),
      pool: Mutex::new(vec![c]),
      dictionaries,
      trigrams: OnceLock::new(),
      data_version,
    })
  }

  pub fn dir(&self) -> &Path {
    &self.dir
  }

  pub fn data_version(&self) -> &str {
    &self.data_version
  }

  /// Runs `f` on a connection of the pool (a new one when all are in use).
  pub fn with<T>(&self, f: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
    let c = self.pool.lock().unwrap().pop();
    let c = match c {
      Some(c) => c,
      None => connect(&self.path)?,
    };
    let out = f(&c);
    let mut pool = self.pool.lock().unwrap();
    if pool.len() < 8 {
      pool.push(c);
    }
    out
  }

  /// All works, in their display order.
  pub fn dictionaries(&self) -> &[Dictionary] {
    &self.dictionaries
  }

  pub fn dictionary(&self, id: i64) -> Option<&Dictionary> {
    self.dictionaries.iter().find(|d| d.id == id)
  }

  pub fn dictionary_by_slug(&self, slug: &str) -> Option<&Dictionary> {
    self.dictionaries.iter().find(|d| d.slug == slug)
  }

  pub fn entry(&self, id: i64) -> Result<Option<Entry>> {
    self.with(|c| {
      c.prepare_cached(&format!("SELECT {ENTRY_COLS} FROM entries WHERE id = ?1"))?
        .query_row([id], entry_of)
        .optional()
    })
  }

  pub fn entries_by_ids(&self, ids: &[i64]) -> Result<Vec<Entry>> {
    if ids.is_empty() {
      return Ok(vec![]);
    }
    self.with(|c| {
      c.prepare_cached(&format!(
        "SELECT {ENTRY_COLS} FROM entries WHERE id IN rarray(?1)"
      ))?
      .query_map([arr_i(ids)], entry_of)?
      .collect()
    })
  }

  /// Headwords of a work with `lo ≤ seq < hi`, in book order.
  pub fn browse(&self, dictionary_id: i64, lo: i64, hi: i64) -> Result<Vec<BrowseItem>> {
    self.with(|c| {
      c.prepare_cached(
        "SELECT id, seq, headword FROM entries WHERE dictionary_id = ?1 AND seq >= ?2 AND seq < ?3 ORDER BY seq",
      )?
      .query_map((dictionary_id, lo, hi), |r| {
        Ok(BrowseItem { id: r.get(0)?, seq: r.get(1)?, headword: r.get(2)? })
      })?
      .collect()
    })
  }

  /// The first entry (its seq) of a work with the headword: as typed, else in another spelling,
  /// else loosely equal or starting with it (the web API's browse jump).
  pub fn browse_jump(&self, dictionary_id: i64, q: &str) -> Result<Option<i64>> {
    let keys = query_keys(q);
    let Some(prefix) = keys.first().cloned() else {
      return Ok(None);
    };
    let loose: Vec<String> = keys.iter().map(|k| loose_key(k)).collect();
    let spelled: Vec<String> = keys.iter().flat_map(|k| spellings(k)).collect();
    let above = format!("{prefix}~");
    self.with(|c| {
      const BASE: &str = "SELECT min(e.seq) FROM entry_keys k JOIN entries e ON e.id = k.entry_id WHERE k.dictionary_id = ?1";
      let mut by_keys = c.prepare_cached(&format!("{BASE} AND k.key_slp1 IN rarray(?2)"))?;
      for ks in [&keys, &spelled] {
        let s: Option<i64> = by_keys.query_row((dictionary_id, arr_s(ks)), |r| r.get(0))?;
        if s.is_some() {
          return Ok(s);
        }
      }
      c.prepare_cached(&format!(
        "{BASE} AND (k.key_loose IN rarray(?2) OR (k.key_slp1 >= ?3 AND k.key_slp1 < ?4))"
      ))?
      .query_row((dictionary_id, arr_s(&loose), &prefix, &above), |r| r.get(0))
    })
  }

  pub fn sutras(&self) -> Result<Vec<Sutra>> {
    self.with(|c| {
      c.prepare_cached("SELECT id, adhyaya, pada, num, text FROM sutras ORDER BY id")?
        .query_map([], sutra_of)?
        .collect()
    })
  }

  fn group(&self, entries: Vec<Entry>) -> Vec<WorkEntries> {
    let mut out = Vec::new();
    for d in &self.dictionaries {
      let es: Vec<Entry> = entries
        .iter()
        .filter(|e| e.dictionary_id == d.id)
        .cloned()
        .collect();
      if !es.is_empty() {
        out.push(WorkEntries {
          dictionary: d.clone(),
          entries: es,
        });
      }
    }
    out
  }

  pub fn sutra(&self, id: &str) -> Result<Option<SutraDetail>> {
    let found = self.with(|c| {
      let Some(sutra) = c
        .prepare_cached("SELECT id, adhyaya, pada, num, text FROM sutras WHERE id = ?1")?
        .query_row([id], sutra_of)
        .optional()?
      else {
        return Ok(None);
      };
      let prev = c
        .prepare_cached(
          "SELECT id, adhyaya, pada, num, text FROM sutras WHERE id < ?1 ORDER BY id DESC LIMIT 1",
        )?
        .query_row([id], sutra_of)
        .optional()?;
      let next = c
        .prepare_cached(
          "SELECT id, adhyaya, pada, num, text FROM sutras WHERE id > ?1 ORDER BY id LIMIT 1",
        )?
        .query_row([id], sutra_of)
        .optional()?;
      let entries: Vec<Entry> = c
        .prepare_cached(&format!(
          "SELECT {ENTRY_COLS} FROM entries WHERE sutra_id = ?1 ORDER BY dictionary_id, seq"
        ))?
        .query_map([id], entry_of)?
        .collect::<Result<_>>()?;
      Ok(Some((sutra, prev, next, entries)))
    })?;
    Ok(found.map(|(sutra, prev, next, entries)| SutraDetail {
      sutra,
      prev,
      next,
      works: self.group(entries),
    }))
  }

  /// All roots, by gaṇa and number.
  pub fn dhatus(&self) -> Result<Vec<Dhatu>> {
    self.with(|c| {
      c.prepare_cached(
        "SELECT id, number, upadesha, root, artha, gana, pada, it, extra FROM dhatus
         ORDER BY gana, CAST(substr(number, instr(number, '.') + 1) AS INT), seq",
      )?
      .query_map([], dhatu_of)?
      .collect()
    })
  }

  pub fn dhatu(&self, id: i64) -> Result<Option<DhatuDetail>> {
    let found = self.with(|c| {
      let Some((dhatu, root_slp1)) = c
        .prepare_cached(
          "SELECT id, number, upadesha, root, artha, gana, pada, it, extra, root_slp1 FROM dhatus WHERE id = ?1",
        )?
        .query_row([id], |r| Ok((dhatu_of(r)?, r.get::<_, String>(9)?)))
        .optional()?
      else {
        return Ok(None);
      };
      // Entries linked to this root, plus unlinked dhātu-work entries whose key matches the
      // root (ambiguous roots are not linked at import time).
      let keys = root_variants(&root_slp1, &deva_key(&dhatu.upadesha));
      let entries: Vec<Entry> = c
        .prepare_cached(
          "SELECT e.id, e.dictionary_id, e.seq, e.headword, e.senses, e.data, e.sutra_id, e.dhatu_id
           FROM entries e JOIN dictionaries d ON d.id = e.dictionary_id
           WHERE d.kind = 'dhatu_work' AND d.slug <> 'dhatupatha' AND (
             e.dhatu_id = ?1 OR (e.dhatu_id IS NULL AND EXISTS (
               SELECT 1 FROM entry_keys k WHERE k.entry_id = e.id AND k.key_slp1 IN rarray(?2))))
           ORDER BY d.sort_order, e.seq LIMIT 200",
        )?
        .query_map((id, arr_s(&keys)), entry_of)?
        .collect::<Result<_>>()?;
      Ok(Some((dhatu, entries)))
    })?;
    Ok(found.map(|(dhatu, entries)| DhatuDetail {
      dhatu,
      works: self.group(entries),
    }))
  }

  /// The dhātu with this Dhātupāṭha code (`01.0001`).
  pub fn dhatu_by_number(&self, number: &str) -> Result<Option<i64>> {
    self.with(|c| {
      c.query_row(
        "SELECT id FROM dhatus WHERE number = ?1 ORDER BY seq LIMIT 1",
        [number],
        |r| r.get(0),
      )
      .optional()
    })
  }

  /// The stored inflection tables of a stem or root (the web API's `/api/paradigms?q=`).
  pub fn paradigms_of(&self, q: &str) -> Result<Vec<ParadigmSummary>> {
    let keys = query_keys(q);
    if keys.is_empty() {
      return Ok(vec![]);
    }
    let spelled = |keys: Vec<String>| -> Vec<String> {
      let mut out: Vec<String> = keys.iter().flat_map(|k| spellings(k)).collect();
      out.sort();
      out.dedup();
      out
    };
    let root_keys = spelled(keys.iter().flat_map(|k| root_variants(k, k)).collect());
    let keys = spelled(keys);
    self.with(|c| {
      c.prepare_cached(
        "SELECT id, source, lemma, root, label FROM paradigms
         WHERE lemma_slp1 IN rarray(?1)
            OR (source = 'heritage_kridanta' AND root_slp1 IN rarray(?2))
            OR (source = 'heritage_conj' AND lemma_slp1 IN rarray(?2))
         ORDER BY CASE source WHEN 'ashtadhyayi_shabda' THEN 0 WHEN 'heritage_decl' THEN 1
                  WHEN 'heritage_conj' THEN 2 ELSE 3 END, lemma_slp1, seq
         LIMIT 300",
      )?
      .query_map((arr_s(&keys), arr_s(&root_keys)), |r| {
        Ok(ParadigmSummary {
          id: r.get(0)?,
          source: r.get(1)?,
          lemma: r.get(2)?,
          root: r.get(3)?,
          label: r.get(4)?,
        })
      })?
      .collect()
    })
  }

  pub fn paradigm(&self, id: i64) -> Result<Option<Paradigm>> {
    self.with(|c| {
      c.prepare_cached(
        "SELECT p.id, p.source, p.lemma, p.root, p.label, p.tables, l.layout, p.forms
         FROM paradigms p LEFT JOIN paradigm_layouts l ON l.id = p.layout_id WHERE p.id = ?1",
      )?
      .query_row([id], |r| {
        let tables: Option<String> = r.get(5)?;
        let layout: Option<String> = r.get(6)?;
        let forms: Option<String> = r.get(7)?;
        let tables = match (tables, layout, forms) {
          (Some(t), _, _) => serde_json::from_str(&t).unwrap_or_default(),
          (None, Some(l), Some(f)) => {
            let l: serde_json::Value = serde_json::from_str(&l).unwrap_or_default();
            sans_dict::paradigm_layout::expand_layout(&l, &f)
          }
          _ => serde_json::Value::Array(vec![]),
        };
        Ok(Paradigm {
          id: r.get(0)?,
          source: r.get(1)?,
          lemma: r.get(2)?,
          root: r.get(3)?,
          label: r.get(4)?,
          tables,
        })
      })
      .optional()
    })
  }

  /// Which of these SLP1 keys are words: a dictionary headword or a stored inflected form.
  pub fn known(&self, keys: &[String]) -> Result<std::collections::HashSet<String>> {
    if keys.is_empty() {
      return Ok(Default::default());
    }
    self.with(|c| {
      c.prepare_cached(
        "SELECT value FROM rarray(?1) WHERE EXISTS (SELECT 1 FROM entry_keys WHERE key_slp1 = value)
           OR EXISTS (SELECT 1 FROM paradigm_forms WHERE form_slp1 = value)",
      )?
      .query_map([arr_s(keys)], |r| r.get(0))?
      .collect()
    })
  }
}
