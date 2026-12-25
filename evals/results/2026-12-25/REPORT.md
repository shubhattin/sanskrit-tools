# Sanskrit AI Eval Report — 2026-12-25

Dataset: `evals/datasets/v1/` (50 Opus-5.6-audited Reading passages across 4 anti-contamination strata · 20 Khaṇḍānvaya Outlines incl. 4 planted misprints · 24 Multi-lang Translations [en/hi/kn] · 8 Live-DB Dictionary Agent tasks · Candidate Pruning sweep · Streaming TTFT).

> **Run totals:** 951 live API calls across 3 providers · **$9.36** total spend · Structured data: [summary.json](summary.json) · Per-item scores: [scores.jsonl](scores.jsonl)

## Executive Summary & Recommended Per-Task Routing

| Task | Recommended Model | Measured Quality | Real Cost | Takeaway |
| :--- | :--- | :--- | :--- | :--- |
| **Cheda Reading** | `gpt-6.2-sol (low)` / `gpt-6.1-sol (low)` | 99.6–100% splits · 99.1–99.5% contested tags · 99–100% cpd | $1.01–$1.04 / 100p | Matches `gemini-helium (minimal)` ($0.95/100p) while delivering **3.2× faster p50 TTFT** (1.22s vs 3.88s) and zero hidden reasoning bill. |
| **Khaṇḍānvaya Outline** | `gemini-helium (minimal)` or `gpt-6.1-sol (low)` | 100% usable · 4/4 misprints · 4.28–4.61/5 judge | $0.30–$0.53 / 100p | `gemini-helium (minimal)` is cheapest with 4/4 misprints & 0 FP; `gpt-6.1-sol (low)` is #1 on judge quality (4.61/5). |
| **Translation (EN/HI/KN)** | `gpt-6-luna (low)` (budget) / `gpt-6.1-sol (low)` (high-quality) | 4.10/5 (`luna`) · 4.44/5 & KN 4.83/5 (`6.1-sol`) | $0.01 / 100p (`luna`) · $0.11 / 100p (`6.1-sol`) | 100% parsed & script-clean across all scripts; `claude-opus-5.5` tops quality at 4.54/5 ($0.38/100p). |
| **Dictionary Agent** | `gpt-6-luna (low)` | 8/8 (100% exact · 100% tool-grounded) | $0.0005 / query (4.5s) | **45× cheaper** than `gemini-helium (low)` ($0.023/q) and **244× cheaper** than `claude-opus-5.5` ($0.122/q). |
| **Candidate Pruning** | `MIN_LIKELIHOOD = 0.10` (`MAX_READINGS = 4`) | 99.39% splits (−0.61 pp) · 99.5% tags (−0.50 pp) | −12.6% cost (−16.1% in tok) | Immediate free savings across all reading models with near-zero accuracy loss. |

![Per-Task Quality and Cost Profile](charts/02_cross_task_profile.png)

## 1. Total Eval Spend by Provider

| Provider | Calls | Spent (USD) | Cap (USD) |
| :--- | ---: | ---: | ---: |
| gateway | 300 | $3.9930 | $3.95 |
| openai | 616 | $4.4145 | $4.90 |
| openrouter | 35 | $0.9554 | $0.98 |

## 2. Cheda Reading (50 Passages · 3-Layer Scoring)

![Cheda Reading Pareto Frontier — Contested Morph Tags vs. Real Measured Cost](charts/01_reading_pareto.png)

| Model | Passages | L1 Clean | Masked | Split (Strict) | Split (Tol.) | Tag (Contested) | Lift vs A/0 | Cpd Whole | Gloss Judge | Avg In / Vis / Reas | $/100p |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| gemini-helium:minimal | 50 | 100% | 0% | 99.39% | 99.59% | 99.11% | +45.47 pp | 100% | 3.758 | 3144 / 180 / 457 | $0.95 |
| gemini-helium:low | 30 | 100% | 0% | 99.67% | 100% | 99.72% | +50 pp | 98.65% | 3.82 | 3291 / 195 / 700 | $1.17 |
| gemini-4-neon:low | 40 | 100% | 0% | 99.75% | 100% | 99.78% | +48.37 pp | 100% | 4.018 | 3179 / 188 / 814 | $2.46 |
| gpt-6-luna:none | 50 | 58% | 50% | 86.48% | 93.85% | 74.78% | +21.14 pp | 51.52% | 2.167 | 3258 / 178 / 0 | $0.05 |
| gpt-6-luna:low | 50 | 60% | 32% | 87.91% | 92.42% | 80.28% | +26.64 pp | 59.6% | 2.35 | 3258 / 188 / 413 | $0.07 |
| gpt-6.1-sol:low | 50 | 100% | 0% | 99.59% | 99.8% | 99.47% | +45.83 pp | 98.99% | 4.067 | 3258 / 196 / 32 | $1.04 |
| gpt-6.2-sol:low | 50 | 100% | 4% | 100% | 100% | 99.11% | +45.47 pp | 100% | 3.958 | 3258 / 194 / 0 | $1.01 |
| gpt-6.3-astra:low | 40 | 100% | 0% | 99.25% | 99.75% | 99.57% | +48.16 pp | 98.84% | 4.273 | 3297 / 201 / 0 | $4.10 |
| claude-opus-5.5:low | 35 | 100% | 2.86% | 94.86% | 98% | 94.84% | +44.96 pp | 81.48% | 3.355 | 4473 / 288 / 182 | $2.73 |

### Contamination Delta (Famous vs. Obscure & Counterfactual — Contested Tag %)

| Model | Obscure (25) | Counterfactual (10) | Fresh Prose (9) | Famous Gauge (6) | Famous − Obscure | Famous − CF |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: |
| gemini-helium:minimal | 98.97% | 98.26% | 100% | 100% | 1.03 pp | 1.74 pp |
| gemini-helium:low | 100% | 98.67% | 100% | 100% | 0 pp | 1.33 pp |
| gemini-4-neon:low | 99.58% | 100% | 100% | 100% | 0.42 pp | 0 pp |
| gpt-6-luna:none | 75.17% | 75.65% | 69.89% | 78.46% | 3.29 pp | 2.81 pp |
| gpt-6-luna:low | 81.03% | 81.74% | 77.42% | 78.46% | -2.57 pp | -3.28 pp |
| gpt-6.1-sol:low | 99.31% | 99.13% | 100% | 100% | 0.69 pp | 0.87 pp |
| gpt-6.2-sol:low | 99.31% | 99.13% | 97.85% | 100% | 0.69 pp | 0.87 pp |
| gpt-6.3-astra:low | 99.17% | 100% | 100% | 100% | 0.83 pp | 0 pp |
| claude-opus-5.5:low | 95.35% | 94.79% | 91.49% | 95.92% | 0.57 pp | 1.13 pp |

## 3. Khaṇḍānvaya Outline & Misprint Detection (20 Passages)

| Model | Usable | Coverage | Hyphen Valid | Misprint P / R / F1 (TP/FP/FN) | Judge (1–5) | Avg Reas Tok | $/100p |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| gemini-helium:minimal | 100% | 100% | 98.46% | 100% / 100% / 100% (4/0/0) | 4.275 | 49 | $0.30 |
| gemini-helium:low | 100% | 100% | 98.41% | 80% / 100% / 88.9% (4/1/0) | 4.317 | 523 | $0.66 |
| gemini-4-neon:low | 100% | 100% | 100% | 100% / 100% / 100% (4/0/0) | 4.392 | 718 | $1.61 |
| gpt-6-luna:none | 100% | 99.13% | 100% | 75% / 75% / 75% (3/1/1) | 2.458 | 0 | $0.02 |
| gpt-6-luna:low | 100% | 99.17% | 100% | 80% / 100% / 88.9% (4/1/0) | 3.583 | 466 | $0.04 |
| gpt-6.1-sol:low | 100% | 100% | 95.71% | 80% / 100% / 88.9% (4/1/0) | 4.608 | 102 | $0.53 |
| gpt-6.2-sol:low | 100% | 100% | 94.81% | 80% / 100% / 88.9% (4/1/0) | 4.35 | 0 | $0.42 |
| gpt-6.3-astra:low | 100% | 100% | 97.4% | 100% / 100% / 100% (4/0/0) | 4.525 | 2 | $1.71 |
| claude-opus-5.5:low | 100% | 100% | 95.35% | 80% / 100% / 88.9% (4/1/0) | 4.25 | 279 | $1.59 |

## 4. Multi-Language Translation (24 Tasks: 12 EN · 6 HI · 6 KN)

| Model | Parsed | Script OK | Judge Mean | EN | HI | KN | $/100p |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| gemini-helium:minimal | 100% | 100% | 4.229 | 4.417 | 4 | 4.083 | $0.06 |
| gemini-4-neon:low | 100% | 100% | 4.388 | 4.4 | 4.25 | 4.5 | $0.90 |
| gpt-6-luna:none | 100% | 100% | 3.671 | 3.675 | 3.583 | 3.75 | $0.00 |
| gpt-6-luna:low | 100% | 100% | 4.096 | 4.192 | 4.25 | 3.75 | $0.01 |
| gpt-6.1-sol:low | 100% | 100% | 4.438 | 4.417 | 4.083 | 4.833 | $0.11 |
| gpt-6.2-sol:low | 100% | 100% | 4.117 | 4.025 | 4 | 4.417 | $0.07 |
| gpt-6.3-astra:low | 100% | 100% | 4.417 | 4.375 | 4 | 4.917 | $0.30 |
| claude-opus-5.5:low | 100% | 100% | 4.542 | 4.5 | 4.5 | 4.667 | $0.38 |

## 5. Dictionary Agent (8 Deterministic Live-DB + Vidyut Tool Tasks)

| Model | Exact Pass | Fact Recall | Tool Grounded | Avg Tools | Avg In / Out / Reas | $/Query | p50 Latency |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| gemini-helium:low | 100% (8/8) | 100% | 100% | 2 | 18570 / 766 / 240 | $0.0232 | 7.9s |
| gemini-4-neon:low | 100% (8/8) | 100% | 100% | 1.88 | 17906 / 885 / 402 | $0.0463 | 17.1s |
| gpt-6-luna:low | 100% (8/8) | 100% | 100% | 1.75 | 16939 / 205 / 0 | $0.0005 | 4.5s |
| gpt-6.1-sol:low | 100% (8/8) | 100% | 100% | 1.75 | 16422 / 312 / 1 | $0.0108 | 7.6s |
| gpt-6.2-sol:low | 100% (8/8) | 100% | 100% | 1.63 | 16290 / 279 / 0 | $0.0104 | 5.0s |
| gpt-6.3-astra:low | 100% (8/8) | 100% | 100% | 1.75 | 13981 / 594 / 0 | $0.0512 | 9.9s |
| claude-opus-5.5:low | 100% (5/5 (3 cap-skipped)) | 100% | 100% | 1.4 | 25709 / 949 / 16 | $0.1218 | 9.7s |

## 6. Streaming Latency & Token Overhead (Cheda Reading, 30–50 Passages per Model)

![Token Anatomy & Candidate Pruning Efficiency](charts/03_tokens_and_pruning.png)

| Model | Provider | N | TTFT p50 | TTFT p90 | Total p50 | Avg In | Avg Vis Out | Avg Reas Tok | Avg Cache-Write |
| :--- | :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| gemini-helium:minimal | gateway | 50 | 3.88s | 5.52s | 4.60s | 3144 | 180 | 457 | 0 |
| gemini-helium:low | gateway | 30 | 4.64s | 6.00s | 5.59s | 3291 | 195 | 700 | 0 |
| gemini-4-neon:low | gateway | 40 | 8.80s | 12.02s | 10.32s | 3179 | 188 | 814 | 0 |
| gpt-6-luna:none | openai | 50 | 0.92s | 1.63s | 2.04s | 3258 | 178 | 0 | 3255 |
| gpt-6-luna:low | openai | 50 | 4.66s | 8.39s | 5.72s | 3258 | 188 | 413 | 3255 |
| gpt-6.1-sol:low | openai | 50 | 1.46s | 4.28s | 4.26s | 3258 | 196 | 32 | 3255 |
| gpt-6.2-sol:low | openai | 50 | 1.22s | 1.41s | 3.22s | 3258 | 194 | 0 | 3255 |
| gpt-6.3-astra:low | openai | 40 | 1.43s | 1.66s | 3.28s | 3297 | 201 | 0 | 3294 |
| claude-opus-5.5:low | openrouter | 35 | 5.32s | 9.00s | 6.54s | 4473 | 288 | 182 | 0 |

## 7. Candidate Pruning Sweep (15 Diverse Passages)

| Model | Config | Avg Input Tok (Δ) | Cost/p (Δ) | Split Strict (Δ) | Tag All (Δ) |
| :--- | :--- | ---: | ---: | ---: | ---: |
| gpt-6.2-sol:low | baseline_0_04_top4 | 3583 | 1.126¢ | 100% | 100% |
| gpt-6.2-sol:low | moderate_0.10_top4 | 3007 (-16.1%) | 0.984¢ (-12.6%) | 99.39% (-0.61 pp) | 99.5% (-0.5 pp) |
| gpt-6.2-sol:low | aggressive_0.15_top3 | 2428 (-32.2%) | 0.841¢ (-25.3%) | 98.16% (-1.84 pp) | 98.5% (-1.5 pp) |

## 8. Blind LLM Judge Notes

- Graded blinded & position-shuffled across **48 items** (24 translations, 12 khaṇḍānvaya outlines, 12 word-gloss sets) by **Judge A (`gpt-6.2-sol:low`)**; Judge B (`gemini-helium:low`) was cap-skipped once Vercel AI Gateway reached its $3.95–$4.00 ceiling.

## 9. Notable Empirical Findings

- **Helium `minimal` hidden reasoning overhead:** Across 50 real passages, `google/gemini-helium` at `effort: minimal` still emitted non-zero reasoning tokens on 40/50 passages (avg 457, max 830), pushing real cost to **$0.95/100p**—virtually tied with `gpt-6.2-sol (low)` (**$1.01/100p**, 0 reasoning tokens, 3.2× faster p50 TTFT at 1.22s vs 3.88s) and `gpt-6.1-sol (low)` (**$1.04/100p**, 1.43s TTFT).
- **Per-task model decoupling pays huge dividends:** `gpt-6-luna (low)` failed Cheda Reading (80.3% contested tags, 32% silent masking, and hallucinated Gītā 2.11's `अशोच्यान्` on our feminine counterfactual!), yet scored **8/8 (100%) on the tool-grounded Dictionary Agent at $0.0005/query** (45× cheaper than Helium, 240× cheaper than Opus 5.5) and **4.10/5 on Translation at $0.01/100p**.
- **Anthropic Devanagari tokenizer tax & compound-splitting:** `claude-opus-5.5` averaged **4,473 input tokens** (1.42× Helium/OpenAI) and **288 visible output tokens** (1.55×), split 19% of compounds despite prompt instructions (81.5% whole vs 99–100% for Gemini/Sol), and cost **$0.122/query** on the Agent—yet led **Multi-Language Translation quality (4.54/5)**.
- **Real DCS typo caught by models:** On `out_obs_kokila_02`, 4 models (`helium:low`, `6.1-sol`, `6.2-sol`, `opus-5.5`) flagged `चूताङ्कूरास्वदनरसिकं → चूताङ्कुरास्वादनरसिकं` (`आस्वदन` is a real missing-length typo in DCS for `आस्वादन`), counted as 1 FP against our clean label.
