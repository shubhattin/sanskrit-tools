//! Where the data folder is. In order:
//! 1. `SANSKRIT_TOOLS_DATA` (a folder with `dict.db` and `manifest.json`), for tests and other setups;
//! 2. `data/` next to the executable (the release archives), on macOS also the app bundle's
//!    `Contents/Resources/data`;
//! 3. in debug builds, the crate's own `desktop/data/` (`cargo run` in the repo).

use std::path::{Path, PathBuf};

pub const ENV: &str = "SANSKRIT_TOOLS_DATA";

fn has_data(dir: &Path) -> bool {
  dir.join("dict.db").is_file()
}

/// The folders looked in, in order (the first with a `dict.db` wins).
pub fn candidates() -> Vec<PathBuf> {
  let mut out = Vec::new();
  if let Some(d) = std::env::var_os(ENV).filter(|d| !d.is_empty()) {
    out.push(PathBuf::from(d));
  }
  if let Some(exe_dir) = std::env::current_exe()
    .ok()
    .and_then(|e| e.canonicalize().ok().or(Some(e)))
    .and_then(|e| e.parent().map(Path::to_path_buf))
  {
    out.push(exe_dir.join("data"));
    if cfg!(target_os = "macos") {
      out.push(exe_dir.join("../Resources/data"));
    }
  }
  if cfg!(debug_assertions) {
    out.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("../data"));
  }
  out
}

/// The data folder, or the folders that were looked in.
pub fn data_dir() -> Result<PathBuf, Vec<PathBuf>> {
  let c = candidates();
  c.iter().find(|d| has_data(d)).cloned().ok_or(c)
}

/// A read-only, immutable `file:` URI for SQLite (no locks, no journal: the file never changes
/// while the app runs).
pub fn sqlite_uri(path: &Path) -> String {
  let p = path.to_string_lossy().replace('\\', "/");
  // Windows' long form of a path (`\\?\C:\…`, `\\?\UNC\server\share\…`), which `canonicalize` and
  // some launchers give: a URI takes the usual one.
  let p = match p.strip_prefix("//?/") {
    Some(rest) => match rest.strip_prefix("UNC/") {
      Some(share) => format!("//{share}"),
      None => rest.to_string(),
    },
    None => p,
  };
  let mut out = String::from("file:");
  if p.as_bytes().get(1) == Some(&b':') {
    // `C:/…` needs a leading slash in a URI
    out.push('/');
  } else if p.starts_with("//") {
    // `//server/share`: after an empty authority, or `server` would be read as one
    out.push_str("//");
  }
  for b in p.bytes() {
    match b {
      b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b':' | b'.' | b'-' | b'_' | b'~' => {
        out.push(b as char)
      }
      _ => out.push_str(&format!("%{b:02X}")),
    }
  }
  out.push_str("?mode=ro&immutable=1");
  out
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn uris() {
    assert_eq!(
      sqlite_uri(Path::new("/home/a b/data/dict.db")),
      "file:/home/a%20b/data/dict.db?mode=ro&immutable=1"
    );
    assert_eq!(
      sqlite_uri(Path::new(r"C:\Program Files\x\dict.db")),
      "file:/C:/Program%20Files/x/dict.db?mode=ro&immutable=1"
    );
    assert_eq!(
      sqlite_uri(Path::new(r"\\?\D:\a b\data\dict.db")),
      "file:/D:/a%20b/data/dict.db?mode=ro&immutable=1"
    );
    for share in [r"\\nas\apps\dict.db", r"\\?\UNC\nas\apps\dict.db"] {
      assert_eq!(
        sqlite_uri(Path::new(share)),
        "file:////nas/apps/dict.db?mode=ro&immutable=1"
      );
    }
  }
}
