//! The exporter: the web API's Postgres (`sans_dict`, filled by `bun run seed`) → `data/dict.db`
//! and `data/manifest.json`. Rows are streamed (the form index alone is 6.4M rows); the file is
//! written next to the target and renamed into place when complete.

use crate::english::{En, varint};
use crate::schema::{INDEXES, SCHEMA_VERSION, TABLES};
use postgres::fallible_iterator::FallibleIterator;
use postgres::types::ToSql;
use postgres::{Client, NoTls};
use rusqlite::{Connection, params};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::Read;
use std::path::Path;
use std::time::Instant;

pub type Res<T = ()> = Result<T, Box<dyn std::error::Error>>;

const NONE: [&(dyn ToSql + Sync); 0] = [];

/// Copies a query's rows into `insert`, one transaction; `map` turns a Postgres row into
/// SQLite parameters.
fn copy(
  pg: &mut Client,
  db: &mut Connection,
  what: &str,
  select: &str,
  insert: &str,
  map: impl Fn(&postgres::Row) -> Vec<rusqlite::types::Value>,
) -> Res<u64> {
  let t = Instant::now();
  let tx = db.transaction()?;
  let mut n = 0u64;
  {
    let mut st = tx.prepare(insert)?;
    let mut rows = pg.query_raw(select, NONE)?;
    while let Some(r) = rows.next()? {
      st.execute(rusqlite::params_from_iter(map(&r)))?;
      n += 1;
    }
  }
  tx.commit()?;
  eprintln!(
    "  {what:<18} {n:>9} rows  {:.1}s",
    t.elapsed().as_secs_f64()
  );
  Ok(n)
}

use rusqlite::types::Value as V;
fn s(r: &postgres::Row, i: usize) -> V {
  r.get::<_, Option<String>>(i)
    .map(V::Text)
    .unwrap_or(V::Null)
}
fn i32v(r: &postgres::Row, i: usize) -> V {
  r.get::<_, Option<i32>>(i)
    .map(|x| V::Integer(x as i64))
    .unwrap_or(V::Null)
}
fn i16v(r: &postgres::Row, i: usize) -> V {
  r.get::<_, Option<i16>>(i)
    .map(|x| V::Integer(x as i64))
    .unwrap_or(V::Null)
}

fn sha256(path: &Path) -> Res<String> {
  let mut f = std::fs::File::open(path)?;
  let mut h = Sha256::new();
  let mut buf = vec![0u8; 1 << 20];
  loop {
    let n = f.read(&mut buf)?;
    if n == 0 {
      break;
    }
    h.update(&buf[..n]);
  }
  Ok(format!("{:x}", h.finalize()))
}

/// Exports `url`'s database into `out_dir` (`dict.db`, `manifest.json`).
pub fn run(url: &str, out_dir: &Path, data_version: &str) -> Res {
  let t0 = Instant::now();
  std::fs::create_dir_all(out_dir)?;
  let target = out_dir.join("dict.db");
  let tmp = out_dir.join("dict.db.part");
  let _ = std::fs::remove_file(&tmp);
  let mut pg = Client::connect(url, NoTls)?;
  let mut db = Connection::open(&tmp)?;
  db.execute_batch("PRAGMA page_size=4096; PRAGMA journal_mode=OFF; PRAGMA synchronous=OFF;")?;
  db.execute_batch(TABLES)?;
  eprintln!("exporting into {}", tmp.display());

  copy(
    &mut pg,
    &mut db,
    "dictionaries",
    "select id, slug, name, short_name, kind::text, src_lang::text, tgt_lang::text, description,
            attribution, sort_order, entry_count from dictionaries order by id",
    "INSERT INTO dictionaries VALUES (?,?,?,?,?,?,?,?,?,?,?)",
    |r| {
      vec![
        i32v(r, 0),
        s(r, 1),
        s(r, 2),
        s(r, 3),
        s(r, 4),
        s(r, 5),
        s(r, 6),
        s(r, 7),
        s(r, 8),
        i32v(r, 9),
        i32v(r, 10),
      ]
    },
  )?;
  copy(
    &mut pg,
    &mut db,
    "sutras",
    "select id, adhyaya, pada, num, text, text_slp1 from sutras order by id",
    "INSERT INTO sutras VALUES (?,?,?,?,?,?)",
    |r| {
      vec![
        s(r, 0),
        i16v(r, 1),
        i16v(r, 2),
        i16v(r, 3),
        s(r, 4),
        s(r, 5),
      ]
    },
  )?;
  copy(
    &mut pg,
    &mut db,
    "dhatus",
    "select id, number, upadesha, root, root_slp1, artha, gana, pada, it, extra, seq from dhatus order by id",
    "INSERT INTO dhatus VALUES (?,?,?,?,?,?,?,?,?,?,?)",
    |r| {
      vec![
        i32v(r, 0),
        s(r, 1),
        s(r, 2),
        s(r, 3),
        s(r, 4),
        s(r, 5),
        i16v(r, 6),
        s(r, 7),
        s(r, 8),
        s(r, 9),
        i32v(r, 10),
      ]
    },
  )?;
  copy(
    &mut pg,
    &mut db,
    "entries",
    "select id, dictionary_id, seq, headword, array_to_json(senses)::text, data::text, sutra_id,
            dhatu_id, gloss_en from entries order by id",
    "INSERT INTO entries VALUES (?,?,?,?,?,?,?,?,?)",
    |r| {
      vec![
        i32v(r, 0),
        i32v(r, 1),
        i32v(r, 2),
        s(r, 3),
        s(r, 4),
        s(r, 5),
        s(r, 6),
        i32v(r, 7),
        s(r, 8),
      ]
    },
  )?;
  copy(
    &mut pg,
    &mut db,
    "entry_keys",
    "select entry_id, dictionary_id, key_slp1, key_loose, kind::text from entry_keys
     order by entry_id, key_slp1",
    "INSERT INTO entry_keys VALUES (?,?,?,?,?)",
    |r| vec![i32v(r, 0), i32v(r, 1), s(r, 2), s(r, 3), s(r, 4)],
  )?;
  copy(
    &mut pg,
    &mut db,
    "paradigm_layouts",
    "select id, key, layout::text from paradigm_layouts order by id",
    "INSERT INTO paradigm_layouts VALUES (?,?,?)",
    |r| vec![i32v(r, 0), s(r, 1), s(r, 2)],
  )?;
  copy(
    &mut pg,
    &mut db,
    "paradigms",
    "select id, source, seq, lemma, lemma_slp1, root, root_slp1, label, tables::text, layout_id, forms
     from paradigms order by id",
    "INSERT INTO paradigms VALUES (?,?,?,?,?,?,?,?,?,?,?)",
    |r| {
      vec![i32v(r, 0), s(r, 1), i32v(r, 2), s(r, 3), s(r, 4), s(r, 5), s(r, 6), s(r, 7), s(r, 8), i32v(r, 9), s(r, 10)]
    },
  )?;
  copy(
    &mut pg,
    &mut db,
    "paradigm_forms",
    "select form_slp1 collate \"C\", paradigm_id, array_to_string(cells, ',') from paradigm_forms
     order by form_slp1 collate \"C\", paradigm_id",
    "INSERT INTO paradigm_forms VALUES (?,?,?)",
    |r| vec![s(r, 0), i32v(r, 1), s(r, 2)],
  )?;

  // English: lexemes for the FTS index and, with positions, for ranking.
  let t = Instant::now();
  let en = En::new();
  let mut lexicon: HashMap<String, u64> = HashMap::new();
  let mut docs = 0u64;
  {
    let tx = db.transaction()?;
    {
      let mut read = tx.prepare("SELECT id, gloss_en FROM entries WHERE gloss_en IS NOT NULL")?;
      let mut fts = tx.prepare("INSERT INTO entries_fts(rowid, lex) VALUES (?, ?)")?;
      let mut gl = tx.prepare("INSERT INTO gloss_lex VALUES (?, ?, ?)")?;
      let mut rows = read.query([])?;
      while let Some(r) = rows.next()? {
        let id: i64 = r.get(0)?;
        let g: String = r.get(1)?;
        let doc = en.lexemes(&g);
        let head: String = g.chars().take(40).collect();
        let hl = en.lexemes(&head);
        let mut idof = |l: &str| -> u64 {
          let n = lexicon.len() as u64;
          *lexicon.entry(l.to_string()).or_insert(n)
        };
        let mut b = Vec::with_capacity(doc.len() * 3 + 8);
        varint(doc.len() as u64, &mut b);
        varint(hl.len() as u64, &mut b);
        for (_, l) in &hl {
          let i = idof(l);
          varint(i, &mut b);
        }
        let mut prev = 0;
        for (p, l) in &doc {
          varint((p - prev) as u64, &mut b);
          prev = *p;
          let i = idof(l);
          varint(i, &mut b);
        }
        let lex: Vec<&str> = doc.iter().map(|(_, l)| l.as_str()).collect();
        fts.execute(params![id, lex.join(" ")])?;
        gl.execute(params![id, g.chars().count() as i64, b])?;
        docs += 1;
      }
    }
    {
      let mut ins = tx.prepare("INSERT INTO lexicon VALUES (?, ?)")?;
      for (l, i) in &lexicon {
        ins.execute(params![l, *i as i64])?;
      }
    }
    tx.commit()?;
  }
  db.execute_batch("INSERT INTO entries_fts(entries_fts) VALUES ('optimize');")?;
  eprintln!(
    "  English index      {docs:>9} glosses, {} lexemes  {:.1}s",
    lexicon.len(),
    t.elapsed().as_secs_f64()
  );

  // Whose works these are, for everyone who gets the file.
  let credits: Vec<(String, Option<String>)> = db
    .prepare("SELECT name, attribution FROM dictionaries ORDER BY sort_order, id")?
    .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
    .collect::<Result<_, _>>()?;
  let mut text = String::from("The works in dict.db, and where they come from\n");
  for (name, by) in credits {
    let by = by.map(|b| crate::markup::plain(&b)).unwrap_or_default();
    text.push_str(&format!(
      "\n{name}\n  {}\n",
      by.trim().replace('\n', "\n  ")
    ));
  }
  std::fs::write(out_dir.join("ATTRIBUTION.txt"), text)?;

  let t = Instant::now();
  db.execute_batch(INDEXES)?;
  let built = std::time::SystemTime::now()
    .duration_since(std::time::UNIX_EPOCH)?
    .as_secs();
  for (k, v) in [
    ("schema_version", SCHEMA_VERSION.to_string()),
    ("data_version", data_version.to_string()),
    ("exported_at", built.to_string()),
  ] {
    db.execute("INSERT INTO meta VALUES (?, ?)", params![k, v])?;
  }
  db.execute_batch(&format!(
    "PRAGMA user_version = {SCHEMA_VERSION}; ANALYZE; VACUUM;"
  ))?;
  drop(db);
  eprintln!("  indexes + vacuum   {:.1}s", t.elapsed().as_secs_f64());

  std::fs::rename(&tmp, &target)?;
  let size = std::fs::metadata(&target)?.len();
  let manifest = serde_json::json!({
    "schema_version": SCHEMA_VERSION,
    "data_version": data_version,
    "exported_at": built,
    "files": { "dict.db": { "size": size, "sha256": sha256(&target)? } },
  });
  std::fs::write(
    out_dir.join("manifest.json"),
    serde_json::to_string_pretty(&manifest)? + "\n",
  )?;
  eprintln!(
    "wrote {} ({:.0} MB) in {:.0}s",
    target.display(),
    size as f64 / 1e6,
    t0.elapsed().as_secs_f64()
  );
  Ok(())
}
