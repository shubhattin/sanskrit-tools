//! `cargo run --release -p dict-store --features export --bin export -- [--url URL] [--out DIR]
//! [--version V]`: the web API's Postgres → the desktop data (`desktop/data` by default). The URL
//! defaults to `PG_DATABASE_URL` (read from the repo's `.env.local` too).

fn main() {
  let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
  let _ = dotenvy::from_path(repo.join(".env.local"));
  let _ = dotenvy::from_path(repo.join(".env"));
  let args: Vec<String> = std::env::args().collect();
  let arg = |name: &str| {
    args
      .iter()
      .position(|a| a == name)
      .and_then(|i| args.get(i + 1))
      .cloned()
  };
  let url = arg("--url")
    .or_else(|| std::env::var("PG_DATABASE_URL").ok())
    .unwrap_or_else(|| {
      eprintln!("no database: pass --url or set PG_DATABASE_URL");
      std::process::exit(2);
    });
  // postgres.js / sqlx style params the Rust client does not know (see src/db_url.rs)
  let url = url
    .replace("sslrootcert=system&", "")
    .replace("&sslrootcert=system", "")
    .replace("?sslrootcert=system", "");
  let out = arg("--out")
    .map(std::path::PathBuf::from)
    .unwrap_or_else(|| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../data"));
  let version = arg("--version").unwrap_or_else(|| "dev".into());
  if let Err(e) = dict_store::export::run(&url, &out, &version) {
    eprintln!("export failed: {e}");
    std::process::exit(1);
  }
}
