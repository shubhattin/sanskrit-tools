<div align="center">

<img src="frontend/public/favicon.svg" width="64" height="64" alt="Sanskrit Tools icon" />

# Sanskrit Tools

**Unified Sanskrit dictionary, Pāṇinian grammar engine, passage reader, and AI/MCP workbench — powered by Rust, Vidyut, and PostgreSQL.**

[![Live App](https://img.shields.io/badge/Live-tools.thesanskritchannel.org-4f46e5?style=for-the-badge)](https://tools.thesanskritchannel.org/)
[![Desktop App](https://img.shields.io/badge/Download-Desktop_App_(alpha)-f59e0b?style=for-the-badge)](https://github.com/shubhattin/sanskrit-tools/releases?q=desktop%40v&expanded=true)
[![Rust](https://img.shields.io/badge/Rust-Axum_%2B_Vidyut-000000?style=for-the-badge&logo=rust&logoColor=white)](#architecture)
[![Frontend](https://img.shields.io/badge/React_19-TanStack_Start-0ea5e9?style=for-the-badge&logo=react&logoColor=white)](#architecture)
[![MCP](https://img.shields.io/badge/MCP-Streamable_HTTP-10b981?style=for-the-badge)](#ai-agent--mcp-server)

</div>

---

## Highlights

<table>
  <tr>
    <td width="50%" valign="top">
      <strong>📚 42 Dictionaries &amp; Reference Works</strong><br/>
      Search across Cologne lexicons (Monier-Williams, Apte, Macdonell, BHSD, Vācaspatyam, Śabdakalpadruma), <code>ashtadhyayi.com</code> sūtras &amp; commentaries, Hindi/Kannada/Tamil lexicons, Amarakośa, and IndoWordNet synsets.
    </td>
    <td width="50%" valign="top">
      <strong>🔎 Forgiving Sanskrit &amp; Form Search</strong><br/>
      Built-in <a href="https://lipilekhika.in">Lipi Lekhika</a> typing, spelling-variant matching (<code>समं ↔ समम्</code>, <code>धर्म्म ↔ धर्म</code>), and reverse form lookup across both the embedded <code>vidyut-kosha</code> FST and 6.4M stored paradigm forms.
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <strong>⚙️ Vidyut Grammar &amp; Cheda Reader</strong><br/>
      Step-by-step Pāṇinian derivations (<em>prakriyā</em>), verb &amp; noun tables across all 2,229 Dhātupāṭha roots, sandhi joining/splitting, meter scanning (<em>chandas</em>), and passage-by-passage <strong>Cheda</strong> reading with translation and <em>khaṇḍānvaya</em> (खण्डान्वयः) outlines.
    </td>
    <td width="50%" valign="top">
      <strong>🤖 AI Agent &amp; Stateless MCP Server</strong><br/>
      Dictionary &amp; meter-verified poetry agent with inline quick-view previews, plus a read-only Streamable HTTP MCP endpoint (<code>/api/mcp</code>) exposing dictionary, grammar, and akṣara word-finder tools.
    </td>
  </tr>
</table>

---

## Desktop App (alpha)

The dictionaries and grammar tools, fully offline, for Linux, Windows and macOS: [`desktop/`](desktop/README.md).

[![Download the latest desktop release](https://img.shields.io/github/v/release/shubhattin/sanskrit-tools?include_prereleases&display_name=release&filter=Sanskrit%20Tools*&label=Download&style=for-the-badge&color=f59e0b)](https://github.com/shubhattin/sanskrit-tools/releases?q=desktop%40v&expanded=true)

---

## Data & Grammar Layers

| Area | Primary Source | Secondary / Companion |
|---|---|---|
| **Lexicons (42 works)** | Pinned, SHA-256 verified datasets (`dict_data/v2/`) | Cologne `csl-orig` (14), `ashtadhyayi.com` (11), `indic-dict` (16), IndoWordNet (1) |
| **Sūtras & Dhātupāṭha** | `ashtadhyayi.com` sūtras, commentaries, vārttikas, roots | Cross-linked 1:1 with `vidyut` numbers |
| **Verbs & Nouns** | `vidyut-prakriya` (live generation + sūtra-by-sūtra derivation) | Curated `ashtadhyayi_shabda` (9k declensions) + Heritage tables for reverse lookup |
| **Form Analysis** | Embedded `vidyut-kosha` FST + 6.4M Postgres `paradigm_forms` | Feeds search grammar cards, Dhātu/Nāma tools, Cheda, and MCP |
| **Meter, Sandhi, Cheda** | `vidyut-chandas`, `vidyut-sandhi`, `vidyut-cheda` | Optional AI disambiguation, translation, and *khaṇḍānvaya* (SSE streaming, cached) |

---

## AI Agent & MCP Server

- **Dictionary & Poetry Agent (`/agent`):** Admin-gated tool-calling workspace supporting general Sanskrit research and **Poetry & Chandas** mode (meter scanning, pattern-based word lookup, and server-verified verse composition).
- **MCP Server (`/api/mcp`):** Stateless Streamable HTTP (`rmcp`, JSON responses) gated by API key, exposing read-only dictionary lookup, Vidyut grammar analysis/derivation, dictionary listing, and `find_words_by_akshara`.

---

## Architecture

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
| `schema/` | Drizzle schema & PostgreSQL migrations (source of truth for DB structure) |
| `api/vercel.rs` | Vercel Rust runtime adapter for `/api/*` |
| `docs/` | Detailed contracts: [`sources.md`](docs/sources.md), [`data.md`](docs/data.md), [`api.md`](docs/api.md), [`agent.md`](docs/agent.md) |

---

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
