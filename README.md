<div align="center">

<img src="frontend/public/favicon.svg" width="56" height="56" alt="Sanskrit Tools" />

# Sanskrit Tools

Sanskrit dictionary, Pāṇinian grammar tools, and passage reader — on the web and offline on desktop.

<p>
  <a href="https://tools.thesanskritchannel.org/"><img src="docs/assets/btn-web.svg" height="38" alt="Try Web App" /></a>&nbsp;&nbsp;<a href="https://github.com/shubhattin/sanskrit-tools/releases?q=Sanskrit+Tools&expanded=true"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/assets/btn-download-dark.svg" /><source media="(prefers-color-scheme: light)" srcset="docs/assets/btn-download-light.svg" /><img src="docs/assets/btn-download-light.svg" height="38" alt="Download Desktop" /></picture></a>
</p>

<sub><a href="https://tools.thesanskritchannel.org/">tools.thesanskritchannel.org</a> &nbsp;·&nbsp; Offline app for Linux, Windows &amp; macOS</sub>

</div>

## Features

- **42 dictionaries and reference works** — Search across Monier-Williams, Apte, Macdonell, BHSD, Vācaspatyam, Śabdakalpadruma, Amarakośa, Hindi/Kannada/Tamil lexicons, IndoWordNet synsets, and Aṣṭādhyāyī sūtras with commentaries.
- **Sanskrit search and typing** — Built-in [Lipi Lekhika](https://lipilekhika.in) typing, automatic spelling variants (`समं` ↔ `समम्`, `धर्म्म` ↔ `धर्म`), and reverse lookup from inflected forms to their stems and roots.
- **Pāṇinian grammar tools** — Step-by-step derivations (*prakriyā*), verb conjugations and noun declensions across all 2,229 Dhātupāṭha roots, sandhi joining and splitting, and meter scanning (*chandas*).
- **Cheda passage reader** *(web)* — Read passages of any length with word splits, grammar analysis, translation, and *khaṇḍānvaya* (खण्डान्वयः) outlines.
- **Dictionary and poetry assistant** *(web)* — Look up words and compose meter-verified verses with inline dictionary and grammar previews.

## Desktop App (Alpha)

All 42 dictionaries and grammar tools bundled for offline use — no account or internet connection required. (AI features such as Cheda translation and the poetry assistant remain web-only.)

- **Linux (x86-64):** AppImage
- **Windows (x64):** Portable `.zip`
- **macOS (12+):** `.zip` for Apple silicon and Intel

**[Download the latest desktop release →](https://github.com/shubhattin/sanskrit-tools/releases?q=Sanskrit+Tools&expanded=true)** · See [`desktop/README.md`](desktop/README.md) for usage, keyboard shortcuts, and build instructions.

> *Note: The desktop app is currently experimental and may trail updates on the website.*

---

## Technical Overview

The web application pairs a **Rust** API (Axum, SeaORM, embedded Vidyut fork) backed by **PostgreSQL** with a **TanStack Start** (React 19, Tailwind CSS v4) single-page app. The offline desktop app is a separate Rust workspace built with **GPUI** and **SQLite**.

### Architecture

```mermaid
flowchart LR
    UI["TanStack Start SPA<br/>(React 19 · Tailwind v4 · Lipi Lekhika)"] --> API["Rust API (Axum + SeaORM)<br/>Vercel Function or Self-Hosted"]
    API --> PG[("PostgreSQL<br/>42 works · 6.4M forms · Drizzle")]
    API --> V["Embedded Vidyut Fork<br/>Prakriyā · Chandas · Sandhi · Kosha · Cheda"]
    API --> AI["Vercel AI Gateway / OpenAI<br/>Cheda AI · Agent · Web Search"]
    MCP["External Agents<br/>(MCP Clients)"] --> API
```

| Path | Role |
|---|---|
| `src/` | Axum REST/SSE API, SeaORM entities, bulk `COPY` data importer, Vidyut wrappers, AI agent, and `/api/mcp` |
| `frontend/` | TanStack Start (React 19 + React Compiler, shadcn/ui, Tailwind v4) single-page app |
| `desktop/` | Experimental offline desktop app (GPUI + SQLite); see [`desktop/README.md`](desktop/README.md) |
| `schema/` | Drizzle schema & PostgreSQL migrations (source of truth for DB structure) |
| `api/vercel.rs` | Vercel Rust runtime adapter for `/api/*` |
| `docs/` | Detailed contracts: [`sources.md`](docs/sources.md), [`data.md`](docs/data.md), [`api.md`](docs/api.md), [`agent.md`](docs/agent.md) |

### Data & Grammar Layers

| Area | Primary Source | Secondary / Companion |
|---|---|---|
| **Lexicons (42 works)** | Pinned, SHA-256 verified datasets (`dict_data/v2/`) | Cologne `csl-orig` (14), `ashtadhyayi.com` (11), `indic-dict` (16), IndoWordNet (1) |
| **Sūtras & Dhātupāṭha** | `ashtadhyayi.com` sūtras, commentaries, vārttikas, roots | Cross-linked 1:1 with `vidyut` numbers |
| **Verbs & Nouns** | `vidyut-prakriya` (live generation + sūtra-by-sūtra derivation) | Curated `ashtadhyayi_shabda` (9k declensions) + Heritage tables for reverse lookup |
| **Form Analysis** | Embedded `vidyut-kosha` FST + 6.4M Postgres `paradigm_forms` | Feeds search grammar cards, Dhātu/Nāma tools, Cheda, and MCP |
| **Meter, Sandhi, Cheda** | `vidyut-chandas`, `vidyut-sandhi`, `vidyut-cheda` | Optional AI disambiguation, translation, and *khaṇḍānvaya* (SSE streaming, cached) |

### AI Agent & MCP Server

- **Dictionary & Poetry Agent (`/agent`):** Admin-gated tool-calling workspace supporting general Sanskrit research and **Poetry & Chandas** mode (meter scanning, pattern-based word lookup, and server-verified verse composition).
- **MCP Server (`/api/mcp`):** Stateless Streamable HTTP (`rmcp`, JSON responses) gated by API key, exposing read-only dictionary lookup, Vidyut grammar analysis/derivation, dictionary listing, and `find_words_by_akshara`.

<details>
<summary><strong>Local Development &amp; Seeding</strong></summary>

Requires **Rust**, **Bun**, and **PostgreSQL** (`pg_trgm`).

Create the database with a UTF-8 locale. Under `LC_CTYPE=C`, English full-text search misses words next to curly quotes and dashes, and `Śiva` stops matching `śiva`. `bun run seed` refuses such a database.

```sql
create database sans_dict template template0 encoding 'UTF8' locale_provider builtin locale 'C.UTF-8';
```

```sh
cp .env.example .env.local     # set PG_DATABASE_URL (and optional AI / auth keys)
bun install
bun run seed                   # runs Drizzle migrations, fetches/imports sources, verifies counts
```

Run the API and frontend in two terminals:

```sh
bun run dev:api                # Axum API on http://localhost:5780
bun run dev                    # Vite SPA on http://localhost:3010 (proxies /api)
```

Common checks:

```sh
cargo test --lib               # Rust unit tests
bun run check                  # TypeScript check
bun run lint                   # frontend lint
bun run build && bun run start # self-hosted release build (SPA + API on :5780)
```

</details>
