//! The data file (`data/dict.db`): a read-only SQLite copy of the web API's Postgres tables (the
//! ones the dictionary and the grammar tools read), built by the exporter (`src/bin/export.rs`).
//!
//! Plain rows (nothing compressed inside): the release archives compress the file. Search keys
//! are byte-ordered (SQLite's default `BINARY` collation is Postgres' `COLLATE "C"`), so prefix
//! ranges work as in the API. English search is an FTS5 index of snowball lexemes plus their
//! positions (`gloss_lex`) for ranking ([`crate::english`]).

/// Bumped when the file's layout changes; the app refuses a file of another version
/// (`PRAGMA user_version`, and `schema_version` in `manifest.json`).
pub const SCHEMA_VERSION: i64 = 1;

pub const TABLES: &str = "
CREATE TABLE meta(key TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID;
CREATE TABLE dictionaries(id INTEGER PRIMARY KEY, slug TEXT NOT NULL UNIQUE, name TEXT NOT NULL,
  short_name TEXT NOT NULL, kind TEXT NOT NULL, src_lang TEXT NOT NULL, tgt_lang TEXT NOT NULL,
  description TEXT, attribution TEXT, sort_order INT NOT NULL, entry_count INT NOT NULL);
CREATE TABLE sutras(id TEXT PRIMARY KEY, adhyaya INT NOT NULL, pada INT NOT NULL, num INT NOT NULL,
  text TEXT NOT NULL, text_slp1 TEXT NOT NULL) WITHOUT ROWID;
CREATE TABLE dhatus(id INTEGER PRIMARY KEY, number TEXT NOT NULL, upadesha TEXT NOT NULL,
  root TEXT NOT NULL, root_slp1 TEXT NOT NULL, artha TEXT NOT NULL, gana INT NOT NULL, pada TEXT,
  it TEXT, extra TEXT, seq INT NOT NULL);
CREATE TABLE entries(id INTEGER PRIMARY KEY, dictionary_id INT NOT NULL, seq INT NOT NULL,
  headword TEXT NOT NULL,
  -- JSON array of sanitized HTML fragments
  senses TEXT NOT NULL,
  -- JSON
  data TEXT,
  sutra_id TEXT, dhatu_id INT, gloss_en TEXT);
CREATE TABLE entry_keys(entry_id INT NOT NULL, dictionary_id INT NOT NULL, key_slp1 TEXT NOT NULL,
  key_loose TEXT NOT NULL, kind TEXT NOT NULL, PRIMARY KEY(entry_id, key_slp1)) WITHOUT ROWID;
CREATE TABLE paradigm_layouts(id INTEGER PRIMARY KEY, key TEXT NOT NULL, layout TEXT NOT NULL);
CREATE TABLE paradigms(id INTEGER PRIMARY KEY, source TEXT NOT NULL, seq INT NOT NULL,
  lemma TEXT NOT NULL, lemma_slp1 TEXT NOT NULL, root TEXT, root_slp1 TEXT, label TEXT,
  -- JSON (when not layout-based)
  tables TEXT,
  layout_id INT, forms TEXT);
-- cells: the cell numbers, comma-separated
CREATE TABLE paradigm_forms(form_slp1 TEXT NOT NULL, paradigm_id INT NOT NULL, cells TEXT NOT NULL,
  PRIMARY KEY(form_slp1, paradigm_id)) WITHOUT ROWID;
CREATE TABLE lexicon(lexeme TEXT PRIMARY KEY, id INT NOT NULL) WITHOUT ROWID;
-- per gloss: varint lexeme count, count of lexemes in its first 40 chars + their ids, then
-- (position delta, lexeme id) for every lexeme
CREATE TABLE gloss_lex(id INTEGER PRIMARY KEY, nchars INT NOT NULL, lex BLOB NOT NULL);
CREATE VIRTUAL TABLE entries_fts USING fts5(lex, content='', detail=full,
  tokenize='unicode61 remove_diacritics 0');
";

pub const INDEXES: &str = "
CREATE UNIQUE INDEX entries_dict_seq ON entries(dictionary_id, seq);
CREATE INDEX entries_sutra ON entries(sutra_id) WHERE sutra_id IS NOT NULL;
CREATE INDEX entries_dhatu ON entries(dhatu_id) WHERE dhatu_id IS NOT NULL;
CREATE INDEX entry_keys_slp1 ON entry_keys(key_slp1, dictionary_id);
CREATE INDEX entry_keys_loose ON entry_keys(key_loose);
CREATE INDEX dhatus_number ON dhatus(number);
CREATE INDEX dhatus_gana ON dhatus(gana, seq);
CREATE UNIQUE INDEX paradigms_source_seq ON paradigms(source, seq);
CREATE INDEX paradigms_lemma ON paradigms(lemma_slp1);
CREATE INDEX paradigms_root ON paradigms(root_slp1);
";
