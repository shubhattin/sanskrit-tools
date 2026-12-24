# Stack

- Rust JSON API at the repo root (axum + SeaORM 2, entities in `src/entities/`); data importer in the same crate (bulk COPY via sqlx 0.9, the same sqlx SeaORM runs on).
- Drizzle schema (source of truth for the DB) in `schema/`; Postgres database `sans_dict`.
- TanStack Start (React 19, React Compiler, shadcn base-nova, Tailwind 4) SPA in `frontend/`.
- Raw data (git-ignored): `dict_data/v2/` (`cologne/`, `ashtadhyayi/`, `indic-dict/`, `iwn/`): pinned, sha256-verified upstream sources, archived by `bun run data:backup`. The older StarDict bundle in the rest of `dict_data/` is read only for the Heritage inflection tables. Which source owns what (primary and secondary layers): `docs/sources.md`; analysis of every source: `docs/data.md`.

# Structure

- `src/translit.rs` – SLP1 / loose search keys (vidyut-lipi, lipilekhika "Normal" input).
- `src/import/` – `sources.rs` (registry of the 42 works + indic-dict Babylon / CSV parsers), `cologne.rs` (Cologne csl-orig text: MW, Apte, Macdonell, BHSD, Vācaspatyam, the English→Sanskrit works …), `indowordnet.rs` (Sanskrit–Hindi–English synsets), `ashtadhyayi.rs` (ashtadhyayi.com sūtras, commentaries, vārttikas, kāvya prayogas, Dhātupāṭha, the curated declensions `ashtadhyayi_shabda`), `paradigms.rs` (Heritage inflection tables; layout / cell format of all tables), `markup.rs` (source text → sanitized HTML), `stardict.rs` (reader for the Heritage files), `mod.rs` (COPY loader). A new `data` field that `senses` already prints goes in `IN_SENSES` of `frontend/src/components/dict/entry-data.tsx`.
- `src/entities/` – SeaORM entities mirroring `schema/schema.ts` (drizzle stays the only migration system; update both together).
- `src/auth.rs` – Better Auth session-cookie gates (same pattern as `tsc-links`): forwards `Cookie` to `${VITE_BETTER_AUTH_URL}/api/auth/get-session` and blocks cross-site writes. `require_user` allows any signed-in user (`/api/vidyut/ai/*`); `require_admin` requires the admin role (`/api/agent/*`).
- `src/agent/` – dictionary agent (`/agent`): aisdk (git rev) tool loop over our OpenRouter Responses-API model (`openrouter.rs`: reasoning-item replay, top-level `cache_control` for Anthropic, cost), dictionary tools calling the API handlers (`tools.rs`), web search through OpenAI's native `web_search` tool (`web_search.rs`), AI SDK UI stream encoder (`ui_stream.rs`), storage (`store.rs`). Default chat model: Gemini 4 Helium (`src/agent/models.rs`; GPT-6 Luna and Claude Sonnet 5.5 as options). Routes in `src/routes/agent.rs` (outside OpenAPI, behind `require_admin`); contract `docs/agent.md` (keep in sync with `frontend/src/lib/agent/`).
- `src/vidyut/` – grammar tools on Ambuda's vidyut, through our fork `github.com/shubhattin/vidyut` (local checkout `../vidyut`; adds `Kosha::from_bytes` / `Model::from_bytes` / `Chedaka::from_parts`, sandhi/chandas/cheda/prakriya fixes; rev pinned in `Cargo.toml`, push fork changes before bumping it): `prakriya.rs` (word generation + stem-class resolver + step-by-step derivations), `chandas.rs` (meter + classical anuṣṭubh vipulās), `sandhi.rs` (rules, splits), `kosha.rs` (kosha form analyses + cheda segmentation); Devanagari in/out, SLP1 only inside. Data (`data/`: chandas, prakriya, sandhi TSV/CSV `include_str!`-embedded; kosha + cheda as zstd copies `include_bytes!`-embedded and decompressed lazily, rebuilt by `scripts/vidyut-data.sh`) is committed. `src/routes/vidyut.rs` is the thin web layer (`/api/vidyut/*`, public; 1:1 site-dhātu code matching and dictionary flags for splits, plus login-gated `/api/vidyut/ai/*`); `src/agent/vidyut_tools.rs` the agent's `vidyut_*` tools. `src/ai.rs`: Gemini Helium (`google/gemini-helium`, `reasoning: { effort: "low" }`, strict structured outputs, backed by Postgres `ai_cache`) reads whole verses in one call (`/api/vidyut/ai/cheda`: split choice or override, per-word analysis & gloss, anvaya, translation) and disambiguates ambiguous meters/joins (`/api/vidyut/ai/{meter,join}`). Kosha analyses also feed the Cheda page (`/vidyut/cheda`: a verse segmented and tagged; split logic shared with Sandhi's split tab in `components/vidyut/reading.tsx`), dictionary search (grammar card), the Dhātu / Nāma tools ("is a form of") and the agent (`vidyut_analyze`, `vidyut_derivation` by form). UI: `frontend/src/routes/vidyut.*.tsx`, `frontend/src/components/vidyut/`.
- `src/routes/` – API handlers (entity queries; Postgres-specific SQL as typed raw `Statement`s + `FromQueryResult`); contract in `docs/api.md` (keep it in sync with the frontend types in `frontend/src/lib/api/`).
- `frontend/src/routes/dict.index.tsx` – `/dict`, the Kośas (कोशाः) page: all works, and which of them search uses; `dict.$slug.tsx` browses one.
- `schema/schema.ts` – tables; migrations in `schema/migrations/` (snake_case columns).

# Commands

- `bun run db:generate` / `bun run db:migrate` – drizzle migrations (`schema/`). Prefix `DB_MODE=PROD` to target production (`PG_DATABASE_URL1`; see `schema/db-url.ts`).
- `bun run db:push` exists (installs pg_trgm first) but **use `migrate` for production**: drizzle-kit cannot introspect `text COLLATE "C"`, so every push re-issues `ALTER COLUMN … TYPE` on 7 columns and rebuilds the `paradigm_forms` primary key (table rewrites + locks on a populated DB).
- Production roles (PlanetScale): migrations / seeding / `pg_restore` need a role inheriting `postgres` (DDL, CREATE EXTENSION, `drizzle` schema); the API role needs `pg_read_all_data` plus `SELECT, INSERT, UPDATE, DELETE` on `agent_chats`, `agent_messages`, and `SELECT, INSERT, UPDATE` on `ai_cache`; `pg_dump` works with `pg_read_all_data`.
- `bun run import [-- --force] [slug ...]` – (re)import works; unchanged sources are skipped by hash (`ashtadhyayi_shabda` comes with `dhatupatha`; the Heritage tables are rebuilt only when empty or with `--refs` / `--forms`). Bump `IMPORTER_VERSION` in `src/import/mod.rs` when parsing changes.
- `bash scripts/fetch-cologne.sh`, `scripts/fetch-ashtadhyayi.sh`, `scripts/fetch-indic-dict.sh` – download the pinned sources into `dict_data/v2/` (verified files are skipped; `bun run seed` runs all three). IndoWordNet has no pinned download: `fetch-indic-dict.sh` copies it from `dict_data/iwn-en/`, else restore it from a backup.
- `bun run data:backup [output]` – fetch + verify, then archive `dict_data/v2/` to `db/dict_data_v2.tar.gz` (reproducible); restore with `tar -xzf db/dict_data_v2.tar.gz -C dict_data`.
- `bun run seed` – reproducible full seed of `PG_DATABASE_URL` (migrations + import + count check against `scripts/expected-counts.tsv`); `--url <db>` for another database, `--dump <file>` to restore a `bun run db:dump` file instead (no `dict_data` needed). After an intentional data change: `bash scripts/seed.sh --write-expected`.
- `bun run dev:api` (axum on :5780), `bun run dev` (Vite on :3010, proxies `/api`).
- `cargo test --lib`, `cargo fmt`, `bun run check`, `bun run lint`, `bun run format`.

# Deploy (Vercel, mirrors ../tsc-links)

- `vercel.json`: `bun run --cwd frontend build` → static SPA in `frontend/.output/public` (nitro preset pinned to `node-server`; only `public/` is deployed). `/api/*` → Rust function `api/vercel.rs` (`vercel_runtime`); every other path → `/_shell.html` (files win first).
- Set `PG_DATABASE_URL`, `OPENROUTER_API_KEY` and `OPENAI_API_KEY` (agent chat models + web search) in the Vercel project. When a release adds a schema/enum value (such as `lang = 'kn'`) alongside new data, always follow **migrate → deploy → seed** (`DB_MODE=PROD bun run db:migrate`, merge/deploy new API, then `bun run db:dump && DB_MODE=PROD bun run seed -- --dump db/sans_dict.dump --data-only`) so the previously deployed binary never sees an enum value it cannot decode. `--data-only` runs TRUNCATE + data in FK order + drizzle log + count check (preserving `agent_*` and `ai_cache`), using a role inheriting `postgres`. A plain `--dump` (with `--clean`) only suits an empty database whose extensions the role owns.
- Set `VITE_BETTER_AUTH_URL` (Better Auth server) in the Vercel project env too: it gates `/api/agent/*` to admin users, and the frontend auth client talks to it directly. Same value goes in `frontend/.env.local` for local dev.
- `sslrootcert=system` in connection strings (PlanetScale) is libpq-only: `schema/db-url.ts` and `src/db_url.rs` drop it for postgres.js / sqlx (still `sslmode=verify-full`); psql/pg_dump use the URL as is.
- Self-host instead: `bun run build && bun run start` (axum serves SPA + API on :5780).

# Conventions

- Package manager: bun (`bunx`, never npx).
- Search keys are always produced by `src/translit.rs`; never compare Devanagari strings in SQL for lookup.
- Entry HTML is built by escaping source text first and adding only the tags listed in `docs/api.md`; HTML sources go through `markup::sanitize_html`.
- Lipi Lekhika typing on inputs: default off, Alt+X / Alt+C toggles. Exceptions: the main search bar (typing follows the mode: on for Sanskrit, off for English; ↑/↓ with no suggestions open, or Alt+X / Alt+C, switch the mode) and the vidyut tools (Devanagari-only fields, typing always on, no hint).
- Never run git commit on your own.
