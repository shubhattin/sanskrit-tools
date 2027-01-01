//! The dictionary data of the desktop app (Sanskrit Tools, offline): the read-only SQLite file
//! exported from the web API's Postgres, and the lookups on it — the same search, browsing,
//! sūtra, dhātu and paradigm answers as the web API (`docs/api.md`), in process.

pub mod cards;
pub mod english;
#[cfg(feature = "export")]
pub mod export;
pub mod grammar;
pub mod labels;
pub mod markup;
pub mod page;
pub mod paths;
pub mod schema;
mod search;
mod store;
pub mod terms;
mod trgm;
pub mod types;

pub use store::{OpenError, Store};
