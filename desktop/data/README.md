The dictionary data of the desktop app, not in git (1.4 GB):

- `dict.db`: SQLite, exported from the web API's Postgres (`store/src/schema.rs`)
- `manifest.json`: its version, size and sha256
- `ATTRIBUTION.txt`: where each work comes from

Get it with `bun run desktop:data` (exports the local Postgres, see `bun run seed`), or without a
database with `bun run desktop:fetch` (downloads the release pinned in `../data-release.env`).
