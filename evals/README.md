# Sanskrit AI Evaluations

Reproducible multi-model benchmark suite for the Sanskrit AI tasks in this repository (Cheda reading, Khaṇḍānvaya outlines & misprint detection, multi-language translation, live-DB Dictionary Agent, candidate pruning, and streaming TTFT).

Tracking issue: [#20](https://github.com/shubhattin/sanskrit-tools/issues/20)

## Dated Benchmark Runs

| Date | Dataset | Models | Calls | Total Spend | Headline Summary | Report |
| :--- | :--- | ---: | ---: | ---: | :--- | :--- |
| **2026-12-25** | `v1` | 9 configs (7 models) | 951 | $9.36 | `gpt-6.2-sol (low)` matches `gemini-helium (minimal)` real cost (~$1/100p) at 3.2× faster TTFT (1.22s vs 3.88s) with 100% splits; `gpt-6.1-sol (low)` leads Outlines (4.61/5) & KN translation (4.83/5); `gpt-6-luna (low)` scores 8/8 on the Dictionary Agent at $0.0005/query (45× cheaper than Helium). | [REPORT.md](results/2026-12-25/REPORT.md) · [summary.json](results/2026-12-25/summary.json) · [charts/](results/2026-12-25/charts/) |

### Latest Recommended Per-Task Routing (2026-12-25)

| Task | Recommended Model | Quality | Real Cost | Why |
| :--- | :--- | :--- | :--- | :--- |
| **Cheda Reading** | `gpt-6.2-sol (low)` (or `gpt-6.1-sol (low)`) | 100% split · 99.1–99.5% contested tags · 100% cpd | $1.01–$1.04 / 100p | Matches `gemini-helium (minimal)` ($0.95/100p, 457 avg hidden reas tok) with **3.2× faster TTFT** (1.22s vs 3.88s). Pair with `MIN_LIKELIHOOD = 0.10` (−12.6% cost, −0.5 pp tags). |
| **Khaṇḍānvaya Outline** | `gemini-helium (minimal)` or `gpt-6.1-sol (low)` | 100% usable · 4/4 misprints · 4.28–4.61/5 judge | $0.30–$0.53 / 100p | `gemini-helium (minimal)` is cheapest with 4/4 misprints & 0 FP; `gpt-6.1-sol (low)` leads overall tree quality (4.61/5). |
| **Translation (EN/HI/KN)** | `gpt-6-luna (low)` (budget) / `gpt-6.1-sol (low)` (high-quality) | 4.10/5 (`luna`) · 4.44/5 & KN 4.83/5 (`6.1-sol`) | $0.01 / 100p (`luna`) · $0.11 / 100p (`6.1-sol`) | 100% script-clean across all 3 scripts; `claude-opus-5.5` tops at 4.54/5 ($0.38/100p). |
| **Dictionary Agent** | `gpt-6-luna (low)` | 8/8 (100% exact · 100% tool-grounded) | $0.0005 / query (4.5s) | **45× cheaper** than `gemini-helium (low)` ($0.023/q) and **244× cheaper** than `claude-opus-5.5` ($0.122/q) on tool-grounded lookups. |

## Architecture

The harness splits cleanly along the boundary between **LLM orchestration** and **Sanskrit domain logic**:

- **TypeScript + Bun (`evals/src/`):** Multi-provider streaming clients (Vercel AI Gateway, OpenAI Direct Chat + Responses API, OpenRouter), per-provider concurrency & hard USD budget caps, raw response disk cache, 3-layer scorers, blinded dual-family LLM judge, and Markdown/JSON report generation.
- **Persistent Rust stdio bridge (`src/bin/eval_bridge.rs`):** Loads `vidyut` kosha + Postgres once and calls the exact production prompt builders, line parsers, outline validator, and live Dictionary Agent tools (`src/ai/*`, `src/vidyut/*`, `src/agent/*`). Zero prompt or parser drift between evals and production.

```text
evals/
├── README.md                     # This index & run guide
├── datasets/
│   ├── v1/                       # Frozen, Opus-5.6-audited public benchmark (CC BY 4.0 / self-authored)
│   │   ├── passages.jsonl        # 50 Cheda reading passages (488 chunks, 589 whole words)
│   │   ├── outlines.jsonl        # 20 frozen-reading Khaṇḍānvaya tasks (16 clean + 4 planted misprints)
│   │   ├── translations.jsonl    # 24 multi-language translation tasks (12 EN, 6 HI, 6 KN)
│   │   └── agent_tasks.jsonl     # 8 deterministic live-DB + vidyut tool-calling tasks
│   └── private/                  # Git-ignored private holdout vault (optional)
├── results/
│   └── <YYYY-MM-DD>/
│       ├── REPORT.md             # Dated Markdown report with embedded charts & Pareto tables
│       ├── summary.json          # Structured per-model / per-stratum / per-task metrics
│       ├── scores.jsonl          # Compact per-item scores for cross-date regression diffs
│       └── charts/               # Standalone PNG charts referenced by REPORT.md
├── src/
│   ├── bridge.ts                 # Persistent JSONL client for `target/debug/eval-bridge`
│   ├── build-dataset.ts          # Initial dataset generator (from local DCS + manual specs)
│   ├── rebuild-derived-v1.ts     # Derives outlines/translations/agent tasks from passages.jsonl
│   ├── providers.ts              # Gateway / OpenAI (Chat + Responses) / OpenRouter + BudgetGuard
│   ├── scoring.ts                # 3-layer Cheda, Outline, Translation & Agent scorers
│   ├── judge.ts                  # Blinded, position-shuffled dual-family LLM judge
│   ├── run.ts                    # Resumable, cross-provider parallel eval runner
│   └── report.ts                 # Generates summary.json, scores.jsonl, and REPORT.md
└── .cache/                       # Git-ignored raw completions & resumable run checkpoints
```

## Dataset v1 & Anti-Contamination Design

`evals/datasets/v1/passages.jsonl` contains **50 passages** across four strata, audited line-by-line by Claude Opus 5.6 and verified to **100.00% oracle pass** (`488/488` chunks, `589/589` words) through the production parser and `scoring.ts`:

1. **Obscure attested works (25 passages):** Hand-corrected excerpts from 7 less-known CC BY 4.0 DCS texts (*Kokilasaṃdeśa*, *Śyainikaśāstra*, *Narmamālā*, *Bṛhatkathāślokasaṃgraha*, *Suśrutasaṃhitā*, *Carakasaṃhitā*, *Āyurvedadīpikā*).
2. **Counterfactual mutations (10 passages):** Familiar verses with mutated case, gender, number, person, lakāra, or proper names so rote memorization gives the *wrong* answer.
3. **Fresh prose (9 passages):** Newly written classical Sanskrit prose across diverse domains.
4. **Famous epic gauge (6 passages):** Well-known Gītā/Rāmāyaṇa/kāvya verses retained strictly to measure the `Famous − Obscure` and `Famous − Counterfactual` contamination delta.

## Scoring Methodology

- **3-Layer Cheda Reading:** Separately tracks **L1 raw format hygiene** (valid line shape, no malformed picks), **parsed picks** (strict vs. compound-tolerant splits, contested morph-tag accuracy, lift over `vidyut` top-1 `A/0` baseline, compound retention), and **server output** (`silent_masking` flags any passage where the server patched over malformed or missing fields yet still marked the response complete).
- **Khaṇḍānvaya Outlines:** Structural production parser validity (`usable`, word coverage, `sounds_join` hyphenation validity, depth clamps) + planted misprint precision/recall/F1 + blind LLM judge.
- **Multi-Language Translations:** Parse completeness + Devanagari/Kannada/Latin script cleanliness + blind LLM judge across `en`, `hi`, and `kn`.
- **Dictionary Agent:** Live Postgres + `vidyut` multi-turn tool loop verified against deterministic fact regex groups and required tool-grounding checks.

## Running a New Dated Eval

### Prerequisites

- Local Postgres database `sans_dict` seeded (`PG_DATABASE_URL` in `.env`) for live Dictionary Agent tasks and dictionary-presence flags.
- Provider keys in `.env` (or environment): `AI_GATEWAY_API_KEY`, `OPENAI_API_KEY`, and optionally `OPENROUTER_API_KEY`.

### Commands

```bash
# 1. Build the Rust eval bridge (once, or after Rust changes)
bun run eval:bridge

# 2. Dry-run to verify bridge, dataset, and planned calls ($0 spend)
bun run eval:run -- --dry-run

# 3. Execute a dated sweep with hard per-provider USD circuit breakers
bun run eval:run -- \
  --date 2026-12-25 \
  --concurrency 4 \
  --max-gateway 3.95 \
  --max-openai 4.90 \
  --max-openrouter 0.98

# Optional: run a subset of phases (reading,outline,translate,agent,pruning,ttft,judge)
bun run eval:run -- --date 2026-12-25 --only reading,outline

# 4. Regenerate dated committable artifacts under evals/results/<date>/
bun run eval:report -- --date 2026-12-25

# Type-check the TypeScript harness
bun run --cwd evals check
```

Every raw completion is cached under `evals/.cache/raw/` (git-ignored), so interrupted runs resume cleanly and re-scoring / re-reporting costs `$0`.
