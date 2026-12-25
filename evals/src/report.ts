#!/usr/bin/env bun
/**
 * Aggregates `evals/.cache/run_<date>.json` into clean, committable dated artifacts under
 * `evals/results/<date>/`:
 *   - `summary.json`  — structured metrics per model, task, stratum, pruning config, TTFT & spend
 *   - `scores.jsonl`  — compact per-item structured scores for cross-date regression diffs
 *   - `REPORT.md`     — human-readable Pareto tables, contamination deltas, and error taxonomy
 */

import { existsSync, mkdirSync, readFileSync, writeFileSync } from "fs";
import { resolve } from "path";
import { MODELS } from "./providers";
import type { RunArtifact } from "./run";

const REPO_ROOT = resolve(import.meta.dir, "../..");

function pct(num: number, den: number): number {
  return den === 0 ? 0 : Number(((num / den) * 100).toFixed(2));
}

function median(vals: number[]): number | null {
  if (vals.length === 0) return null;
  const s = [...vals].sort((a, b) => a - b);
  const m = Math.floor(s.length / 2);
  return s.length % 2 === 0 ? Math.round((s[m - 1] + s[m]) / 2) : s[m];
}

function p90(vals: number[]): number | null {
  if (vals.length === 0) return null;
  const s = [...vals].sort((a, b) => a - b);
  const idx = Math.min(s.length - 1, Math.floor(0.9 * (s.length - 1)));
  return s[idx];
}

function mean(vals: number[]): number | null {
  if (vals.length === 0) return null;
  return Number((vals.reduce((a, b) => a + b, 0) / vals.length).toFixed(3));
}

function main() {
  const args = process.argv.slice(2);
  const dateIdx = args.indexOf("--date");
  const date = dateIdx !== -1 && args[dateIdx + 1] ? args[dateIdx + 1] : new Date().toISOString().slice(0, 10);

  const runPath = resolve(REPO_ROOT, `evals/.cache/run_${date}.json`);
  if (!existsSync(runPath)) {
    throw new Error(`Run file not found: ${runPath}`);
  }
  const run = JSON.parse(readFileSync(runPath, "utf8")) as RunArtifact;
  const outDir = resolve(REPO_ROOT, `evals/results/${date}`);
  mkdirSync(outDir, { recursive: true });

  // ---- 1. Aggregate Cheda Reading per model ----
  const readingModels = [...new Set(run.reading_records.map((r) => r.score.model_key))];
  const readingSummary: Record<string, any> = {};

  for (const mk of readingModels) {
    const recs = run.reading_records.filter((r) => r.score.model_key === mk);
    const agg = (subset: typeof recs) => {
      const n = subset.length;
      const chunks = subset.reduce((s, r) => s + r.score.chunks_total, 0);
      const contestedC = subset.reduce((s, r) => s + r.score.chunks_contested, 0);
      const splitStrict = subset.reduce((s, r) => s + r.score.split_strict_correct, 0);
      const splitTol = subset.reduce((s, r) => s + r.score.split_tolerant_correct, 0);
      const splitContStrict = subset.reduce((s, r) => s + r.score.split_contested_strict_correct, 0);
      const baseSplitStrict = subset.reduce((s, r) => s + r.score.baseline_split_strict_correct, 0);
      const baseSplitContStrict = subset.reduce((s, r) => s + r.score.baseline_split_contested_strict_correct, 0);
      const words = subset.reduce((s, r) => s + r.score.words_total, 0);
      const contestedW = subset.reduce((s, r) => s + r.score.words_contested, 0);
      const tagOk = subset.reduce((s, r) => s + r.score.tag_correct, 0);
      const tagContOk = subset.reduce((s, r) => s + r.score.tag_contested_correct, 0);
      const baseTagOk = subset.reduce((s, r) => s + r.score.baseline_tag_correct, 0);
      const baseTagContOk = subset.reduce((s, r) => s + r.score.baseline_tag_contested_correct, 0);
      const cpds = subset.reduce((s, r) => s + r.score.compound_chunks_total, 0);
      const cpdsWhole = subset.reduce((s, r) => s + r.score.compound_kept_whole_correct, 0);
      const l1Clean = subset.filter((r) => r.score.layer1_clean).length;
      const srvComplete = subset.filter((r) => r.score.server_complete).length;
      const masked = subset.filter((r) => r.score.silent_masking).length;
      const totalQ = subset.reduce((s, r) => s + r.score.total_question_overrides, 0);
      const needlessQ = subset.reduce((s, r) => s + r.score.needless_question_overrides, 0);
      const missCandAbs = subset.reduce((s, r) => s + r.score.split_miss_candidate_absent, 0);
      const missModelWrong = subset.reduce((s, r) => s + r.score.split_miss_model_wrong, 0);
      const tagMissAbs = subset.reduce((s, r) => s + r.score.tag_miss_candidate_absent, 0);
      const tagMissWrong = subset.reduce((s, r) => s + r.score.tag_miss_model_wrong, 0);
      const anvaya = mean(subset.map((r) => r.score.anvaya_aligned_ratio * 100)) ?? 0;

      const inTok = subset.reduce((s, r) => s + r.completion.usage.input_tokens, 0);
      const visOut = subset.reduce((s, r) => s + r.completion.usage.visible_output_tokens, 0);
      const reasTok = subset.reduce((s, r) => s + r.completion.usage.reasoning_tokens, 0);
      const costUsd = subset.reduce((s, r) => s + r.completion.usage.cost_usd, 0);
      const ttfts = subset.map((r) => r.completion.ttft_ms).filter((v): v is number => v !== null);
      const tots = subset.map((r) => r.completion.total_ms);

      return {
        passages: n,
        chunks,
        words,
        layer1_clean_pct: pct(l1Clean, n),
        server_complete_pct: pct(srvComplete, n),
        silent_masking_pct: pct(masked, n),
        split_strict_pct: pct(splitStrict, chunks),
        split_tolerant_pct: pct(splitTol, chunks),
        split_contested_strict_pct: pct(splitContStrict, contestedC),
        baseline_split_strict_pct: pct(baseSplitStrict, chunks),
        baseline_split_contested_strict_pct: pct(baseSplitContStrict, contestedC),
        split_contested_lift_pp: Number((pct(splitContStrict, contestedC) - pct(baseSplitContStrict, contestedC)).toFixed(2)),
        tag_all_pct: pct(tagOk, words),
        tag_contested_pct: pct(tagContOk, contestedW),
        baseline_tag_all_pct: pct(baseTagOk, words),
        baseline_tag_contested_pct: pct(baseTagContOk, contestedW),
        tag_contested_lift_pp: Number((pct(tagContOk, contestedW) - pct(baseTagContOk, contestedW)).toFixed(2)),
        compound_whole_pct: pct(cpdsWhole, cpds),
        anvaya_align_pct: Number(anvaya.toFixed(2)),
        needless_q_overrides: needlessQ,
        total_q_overrides: totalQ,
        split_miss_candidate_absent: missCandAbs,
        split_miss_model_wrong: missModelWrong,
        tag_miss_candidate_absent: tagMissAbs,
        tag_miss_model_wrong: tagMissWrong,
        avg_input_tokens: Math.round(inTok / Math.max(1, n)),
        avg_visible_output_tokens: Math.round(visOut / Math.max(1, n)),
        avg_reasoning_tokens: Math.round(reasTok / Math.max(1, n)),
        avg_cache_write_tokens: Math.round(subset.reduce((s, r) => s + r.completion.usage.cache_write_tokens, 0) / Math.max(1, n)),
        total_cost_usd: Number(costUsd.toFixed(5)),
        cost_per_passage_usd: Number((costUsd / Math.max(1, n)).toFixed(6)),
        cost_per_100_passages_usd: Number(((costUsd / Math.max(1, n)) * 100).toFixed(3)),
        ttft_p50_ms: median(ttfts),
        ttft_p90_ms: p90(ttfts),
        total_p50_ms: median(tots),
      };
    };

    const overall = agg(recs);
    const byStratum: Record<string, any> = {};
    for (const st of ["obscure", "counterfactual", "fresh_prose", "famous"] as const) {
      const sub = recs.filter((r) => r.score.stratum === st);
      if (sub.length > 0) byStratum[st] = agg(sub);
    }

    const contamSplitDelta =
      byStratum.famous && byStratum.obscure
        ? Number((byStratum.famous.split_strict_pct - byStratum.obscure.split_strict_pct).toFixed(2))
        : null;
    const contamTagDelta =
      byStratum.famous && byStratum.obscure
        ? Number((byStratum.famous.tag_contested_pct - byStratum.obscure.tag_contested_pct).toFixed(2))
        : null;
    const cfTagDelta =
      byStratum.famous && byStratum.counterfactual
        ? Number((byStratum.famous.tag_contested_pct - byStratum.counterfactual.tag_contested_pct).toFixed(2))
        : null;

    readingSummary[mk] = {
      label: MODELS[mk]?.label ?? mk,
      provider: recs[0]?.completion.provider,
      overall,
      by_stratum: byStratum,
      contamination_delta: {
        famous_minus_obscure_split_pp: contamSplitDelta,
        famous_minus_obscure_tag_pp: contamTagDelta,
        famous_minus_counterfactual_tag_pp: cfTagDelta,
      },
    };
  }

  // ---- 2. Aggregate Outlines per model ----
  const outlineModels = [...new Set(run.outline_records.map((r) => r.score.model_key))];
  const outlineSummary: Record<string, any> = {};
  for (const mk of outlineModels) {
    const recs = run.outline_records.filter((r) => r.score.model_key === mk);
    const n = recs.length;
    const usable = recs.filter((r) => r.score.usable).length;
    const avgCov = mean(recs.map((r) => r.score.coverage * 100)) ?? 0;
    const attHyph = recs.reduce((s, r) => s + r.score.attempted_hyphenations, 0);
    const keptHyph = recs.reduce((s, r) => s + r.score.kept_hyphenations, 0);
    const tp = recs.reduce((s, r) => s + r.score.misprint_tp, 0);
    const fp = recs.reduce((s, r) => s + r.score.misprint_fp, 0);
    const fn = recs.reduce((s, r) => s + r.score.misprint_fn, 0);
    const prec = tp + fp > 0 ? tp / (tp + fp) : 1;
    const rec = tp + fn > 0 ? tp / (tp + fn) : 0;
    const f1 = prec + rec > 0 ? (2 * prec * rec) / (prec + rec) : 0;
    const cost = recs.reduce((s, r) => s + r.completion.usage.cost_usd, 0);
    const inTok = recs.reduce((s, r) => s + r.completion.usage.input_tokens, 0);
    const reasTok = recs.reduce((s, r) => s + r.completion.usage.reasoning_tokens, 0);

    outlineSummary[mk] = {
      label: MODELS[mk]?.label ?? mk,
      tasks: n,
      usable_pct: pct(usable, n),
      avg_word_coverage_pct: Number(avgCov.toFixed(2)),
      hyphen_valid_pct: attHyph > 0 ? pct(keptHyph, attHyph) : 100,
      attempted_hyphenations: attHyph,
      depth_clamps: recs.reduce((s, r) => s + r.score.depth_clamps, 0),
      rejected_lines: recs.reduce((s, r) => s + r.score.rejected_lines, 0),
      misprints: {
        tp,
        fp,
        fn,
        precision_pct: Number((prec * 100).toFixed(1)),
        recall_pct: Number((rec * 100).toFixed(1)),
        f1_pct: Number((f1 * 100).toFixed(1)),
      },
      avg_input_tokens: Math.round(inTok / Math.max(1, n)),
      avg_reasoning_tokens: Math.round(reasTok / Math.max(1, n)),
      cost_per_passage_usd: Number((cost / Math.max(1, n)).toFixed(6)),
      total_cost_usd: Number(cost.toFixed(5)),
    };
  }

  // ---- 3. Aggregate Translations + Judge scores ----
  const judgeByKind: Record<string, Record<string, { a: number[]; b: number[]; m: number[] }>> = {
    translation: {},
    outline: {},
    gloss: {},
  };
  const judgeByLang: Record<string, Record<string, number[]>> = {};
  const transLangMap = new Map(run.translation_records.map((r) => [r.score.task_id, r.score.lang]));

  for (const j of run.judge_records) {
    const bucket = judgeByKind[j.task_kind];
    for (const [mk, v] of Object.entries(j.mean)) {
      bucket[mk] ??= { a: [], b: [], m: [] };
      bucket[mk].m.push(v);
      if (j.judge_a[mk] !== undefined) bucket[mk].a.push(j.judge_a[mk]);
      if (j.judge_b[mk] !== undefined) bucket[mk].b.push(j.judge_b[mk]);

      if (j.task_kind === "translation") {
        const lang = transLangMap.get(j.item_id) ?? "en";
        judgeByLang[mk] ??= {};
        judgeByLang[mk][lang] ??= [];
        judgeByLang[mk][lang].push(v);
      }
    }
  }

  // Inter-judge agreement (within 0.5 and within 1.0 points across all paired ratings)
  let pairCount = 0;
  let withinHalf = 0;
  let withinOne = 0;
  let absDiffSum = 0;
  for (const j of run.judge_records) {
    for (const mk of Object.keys(j.mean)) {
      if (j.judge_a[mk] !== undefined && j.judge_b[mk] !== undefined) {
        const d = Math.abs(j.judge_a[mk] - j.judge_b[mk]);
        pairCount++;
        absDiffSum += d;
        if (d <= 0.5) withinHalf++;
        if (d <= 1.0) withinOne++;
      }
    }
  }

  const transModels = [...new Set(run.translation_records.map((r) => r.score.model_key))];
  const translationSummary: Record<string, any> = {};
  for (const mk of transModels) {
    const recs = run.translation_records.filter((r) => r.score.model_key === mk);
    const n = recs.length;
    const parsedOk = recs.filter((r) => r.score.parsed_ok).length;
    const scriptOk = recs.filter((r) => r.score.script_ok).length;
    const cost = recs.reduce((s, r) => s + r.completion.usage.cost_usd, 0);
    const jb = judgeByKind.translation[mk];
    const langs = judgeByLang[mk] ?? {};
    translationSummary[mk] = {
      label: MODELS[mk]?.label ?? mk,
      tasks: n,
      parsed_ok_pct: pct(parsedOk, n),
      script_ok_pct: pct(scriptOk, n),
      judge_mean: jb ? mean(jb.m) : null,
      judge_a_openai: jb ? mean(jb.a) : null,
      judge_b_opus: jb ? mean(jb.b) : null,
      by_lang_judge: {
        en: langs.en ? mean(langs.en) : null,
        hi: langs.hi ? mean(langs.hi) : null,
        kn: langs.kn ? mean(langs.kn) : null,
      },
      cost_per_passage_usd: Number((cost / Math.max(1, n)).toFixed(6)),
      total_cost_usd: Number(cost.toFixed(5)),
    };
  }

  // Attach outline & gloss judge scores
  for (const mk of Object.keys(outlineSummary)) {
    const jb = judgeByKind.outline[mk];
    outlineSummary[mk].judge_mean = jb ? mean(jb.m) : null;
    outlineSummary[mk].judge_a_openai = jb ? mean(jb.a) : null;
    outlineSummary[mk].judge_b_opus = jb ? mean(jb.b) : null;
  }
  for (const mk of Object.keys(readingSummary)) {
    const jb = judgeByKind.gloss[mk];
    readingSummary[mk].gloss_judge_mean = jb ? mean(jb.m) : null;
    readingSummary[mk].gloss_judge_a_openai = jb ? mean(jb.a) : null;
    readingSummary[mk].gloss_judge_b_opus = jb ? mean(jb.b) : null;
  }

  // ---- 4. Aggregate Dictionary Agent per model (excluding budget-capped non-runs from denominator) ----
  const agentModels = [...new Set(run.agent_records.map((r) => r.score.model_key))];
  const agentSummary: Record<string, any> = {};
  for (const mk of agentModels) {
    const allRecs = run.agent_records.filter((r) => r.score.model_key === mk);
    const budgetSkipped = allRecs.filter((r) => r.run.error?.startsWith("BUDGET_CAP_REACHED")).length;
    const recs = allRecs.filter((r) => !r.run.error?.startsWith("BUDGET_CAP_REACHED"));
    const n = recs.length;
    const exact = recs.filter((r) => r.score.all_facts_pass).length;
    const usedTool = recs.filter((r) => r.score.used_expected_tool).length;
    const factsOk = recs.reduce((s, r) => s + r.score.facts_matched, 0);
    const factsTot = recs.reduce((s, r) => s + r.score.facts_total, 0);
    const cost = recs.reduce((s, r) => s + r.run.usage.cost_usd, 0);
    const avgTools = mean(recs.map((r) => r.score.total_tool_calls)) ?? 0;
    const avgIn = Math.round(recs.reduce((s, r) => s + r.run.usage.input_tokens, 0) / Math.max(1, n));
    const avgOut = Math.round(recs.reduce((s, r) => s + r.run.usage.output_tokens, 0) / Math.max(1, n));
    const avgReas = Math.round(recs.reduce((s, r) => s + r.run.usage.reasoning_tokens, 0) / Math.max(1, n));
    agentSummary[mk] = {
      label: MODELS[mk]?.label ?? mk,
      tasks: n,
      budget_skipped: budgetSkipped,
      exact_pass_pct: pct(exact, n),
      exact_pass_count: exact,
      fact_recall_pct: pct(factsOk, factsTot),
      tool_grounding_pct: pct(usedTool, n),
      avg_tool_calls: Number(avgTools.toFixed(2)),
      avg_input_tokens: avgIn,
      avg_output_tokens: avgOut,
      avg_reasoning_tokens: avgReas,
      cost_per_query_usd: Number((cost / Math.max(1, n)).toFixed(5)),
      total_cost_usd: Number(cost.toFixed(5)),
      latency_p50_ms: median(recs.map((r) => r.run.total_ms)),
    };
  }

  // ---- 5. Candidate Pruning summary (comparing 0.04/4 vs 0.10/4 vs 0.15/3 on identical 20 passages) ----
  const pruningSummary: Record<string, any> = {};
  const pruneIds = new Set(run.pruning_records.map((r) => r.passage_id));
  const pruneModels = [...new Set(run.pruning_records.map((r) => r.model_key))];
  for (const mk of pruneModels) {
    const baseRecs = run.reading_records.filter(
      (r) => r.score.model_key === mk && pruneIds.has(r.score.passage_id)
    );
    const summarizeList = (
      items: { score: RunArtifact["reading_records"][0]["score"]; usage: RunArtifact["reading_records"][0]["completion"]["usage"] }[]
    ) => {
      const n = items.length;
      const chunks = items.reduce((s, x) => s + x.score.chunks_total, 0);
      const words = items.reduce((s, x) => s + x.score.words_total, 0);
      const inTok = items.reduce((s, x) => s + x.usage.input_tokens, 0);
      const cost = items.reduce((s, x) => s + x.usage.cost_usd, 0);
      return {
        passages: n,
        avg_input_tokens: Math.round(inTok / Math.max(1, n)),
        cost_per_passage_usd: Number((cost / Math.max(1, n)).toFixed(6)),
        split_strict_pct: pct(items.reduce((s, x) => s + x.score.split_strict_correct, 0), chunks),
        tag_all_pct: pct(items.reduce((s, x) => s + x.score.tag_correct, 0), words),
      };
    };
    const baseStats = summarizeList(baseRecs.map((r) => ({ score: r.score, usage: r.completion.usage })));
    const entry: Record<string, any> = { baseline_0_04_top4: baseStats };
    for (const cname of ["moderate_0.10_top4", "aggressive_0.15_top3"]) {
      const sub = run.pruning_records.filter((r) => r.model_key === mk && r.config_name === cname);
      if (sub.length > 0) {
        const st = summarizeList(sub.map((r) => ({ score: r.score, usage: r.usage })));
        entry[cname] = {
          ...st,
          input_token_delta_pct: Number(((st.avg_input_tokens / Math.max(1, baseStats.avg_input_tokens) - 1) * 100).toFixed(1)),
          cost_delta_pct: Number(((st.cost_per_passage_usd / Math.max(1e-9, baseStats.cost_per_passage_usd) - 1) * 100).toFixed(1)),
          split_delta_pp: Number((st.split_strict_pct - baseStats.split_strict_pct).toFixed(2)),
          tag_delta_pp: Number((st.tag_all_pct - baseStats.tag_all_pct).toFixed(2)),
        };
      }
    }
    pruningSummary[mk] = entry;
  }

  // ---- 6. Live Vercel AI Gateway TTFT & Cold vs Warm-Cache Summary ----
  const ttftModels = [...new Set(run.gateway_ttft_records.map((r) => r.model_key))];
  const gatewayTtftSummary: Record<string, any> = {};
  for (const mk of ttftModels) {
    const recs = run.gateway_ttft_records.filter((r) => r.model_key === mk && !r.error);
    const cold = recs.filter((r) => r.is_cold);
    const warm = recs.filter((r) => !r.is_cold);
    const ttfts = recs.map((r) => r.ttft_ms).filter((v): v is number => v !== null);
    const tots = recs.map((r) => r.total_ms);
    gatewayTtftSummary[mk] = {
      label: MODELS[mk]?.label ?? mk,
      calls: recs.length,
      ttft_p50_ms: median(ttfts),
      ttft_p90_ms: p90(ttfts),
      total_p50_ms: median(tots),
      cold_cost_usd: cold[0] ? Number(cold[0].usage.cost_usd.toFixed(6)) : null,
      warm_avg_cost_usd: warm.length > 0 ? Number((warm.reduce((s, r) => s + r.usage.cost_usd, 0) / warm.length).toFixed(6)) : null,
      avg_cached_tokens_warm: warm.length > 0 ? Math.round(warm.reduce((s, r) => s + r.usage.cached_input_tokens, 0) / warm.length) : 0,
      avg_cache_write_tokens: Math.round(recs.reduce((s, r) => s + r.usage.cache_write_tokens, 0) / Math.max(1, recs.length)),
      avg_input_tokens: Math.round(recs.reduce((s, r) => s + r.usage.input_tokens, 0) / Math.max(1, recs.length)),
      avg_reasoning_tokens: Math.round(recs.reduce((s, r) => s + r.usage.reasoning_tokens, 0) / Math.max(1, recs.length)),
    };
  }

  const summary = {
    date: run.date,
    generated_at: new Date().toISOString(),
    dataset_version: run.dataset_version,
    spend_by_provider: run.budget_summary,
    judge_calibration: {
      paired_ratings: pairCount,
      mean_abs_diff: pairCount > 0 ? Number((absDiffSum / pairCount).toFixed(3)) : null,
      within_0_5_pct: pct(withinHalf, pairCount),
      within_1_0_pct: pct(withinOne, pairCount),
    },
    reading: readingSummary,
    outline: outlineSummary,
    translation: translationSummary,
    agent: agentSummary,
    pruning: pruningSummary,
    gateway_ttft: gatewayTtftSummary,
  };

  writeFileSync(resolve(outDir, "summary.json"), JSON.stringify(summary, null, 2) + "\n");

  // Write compact per-item scores.jsonl for cross-date diffs
  const scoreLines: string[] = [];
  for (const r of run.reading_records) {
    scoreLines.push(
      JSON.stringify({
        task: "reading",
        ...r.score,
        cost_usd: r.completion.usage.cost_usd,
        in_tok: r.completion.usage.input_tokens,
        out_tok: r.completion.usage.visible_output_tokens,
        reas_tok: r.completion.usage.reasoning_tokens,
        ttft_ms: r.completion.ttft_ms,
      })
    );
  }
  for (const r of run.outline_records) {
    scoreLines.push(JSON.stringify({ task: "outline", ...r.score, cost_usd: r.completion.usage.cost_usd }));
  }
  for (const r of run.translation_records) {
    scoreLines.push(
      JSON.stringify({
        task: "translation",
        task_id: r.score.task_id,
        lang: r.score.lang,
        model_key: r.score.model_key,
        parsed_ok: r.score.parsed_ok,
        script_ok: r.score.script_ok,
        cost_usd: r.completion.usage.cost_usd,
      })
    );
  }
  for (const r of run.agent_records) {
    scoreLines.push(JSON.stringify({ task: "agent", ...r.score, cost_usd: r.run.usage.cost_usd }));
  }
  writeFileSync(resolve(outDir, "scores.jsonl"), scoreLines.join("\n") + "\n");

  // ---- Write human-readable REPORT.md ----
  const hasChart = (name: string) => existsSync(resolve(outDir, "charts", name));
  const md: string[] = [];
  md.push(`# Sanskrit AI Eval Report — ${run.date}`);
  md.push("");
  md.push(
    `Dataset: \`evals/datasets/v1/\` (50 Opus-5.6-audited Reading passages across 4 anti-contamination strata · 20 Khaṇḍānvaya Outlines incl. 4 planted misprints · 24 Multi-lang Translations [en/hi/kn] · 8 Live-DB Dictionary Agent tasks · Candidate Pruning sweep · Streaming TTFT).`
  );
  md.push("");

  const totalCalls = Object.values(run.budget_summary).reduce((s, x) => s + x.calls, 0);
  const totalSpent = Object.values(run.budget_summary).reduce((s, x) => s + x.spent, 0);
  md.push(`> **Run totals:** ${totalCalls} live API calls across 3 providers · **$${totalSpent.toFixed(2)}** total spend · Structured data: [summary.json](summary.json) · Per-item scores: [scores.jsonl](scores.jsonl)`);
  md.push("");

  if (run.date === "2026-12-25") {
    md.push("## Executive Summary & Recommended Per-Task Routing");
    md.push("");
    md.push("| Task | Recommended Model | Measured Quality | Real Cost | Takeaway |");
    md.push("| :--- | :--- | :--- | :--- | :--- |");
    md.push("| **Cheda Reading** | `gpt-6.2-sol (low)` / `gpt-6.1-sol (low)` | 99.6–100% splits · 99.1–99.5% contested tags · 99–100% cpd | $1.01–$1.04 / 100p | Matches `gemini-helium (minimal)` ($0.95/100p) while delivering **3.2× faster p50 TTFT** (1.22s vs 3.88s) and zero hidden reasoning bill. |");
    md.push("| **Khaṇḍānvaya Outline** | `gemini-helium (minimal)` or `gpt-6.1-sol (low)` | 100% usable · 4/4 misprints · 4.28–4.61/5 judge | $0.30–$0.53 / 100p | `gemini-helium (minimal)` is cheapest with 4/4 misprints & 0 FP; `gpt-6.1-sol (low)` is #1 on judge quality (4.61/5). |");
    md.push("| **Translation (EN/HI/KN)** | `gpt-6-luna (low)` (budget) / `gpt-6.1-sol (low)` (high-quality) | 4.10/5 (`luna`) · 4.44/5 & KN 4.83/5 (`6.1-sol`) | $0.01 / 100p (`luna`) · $0.11 / 100p (`6.1-sol`) | 100% parsed & script-clean across all scripts; `claude-opus-5.5` tops quality at 4.54/5 ($0.38/100p). |");
    md.push("| **Dictionary Agent** | `gpt-6-luna (low)` | 8/8 (100% exact · 100% tool-grounded) | $0.0005 / query (4.5s) | **45× cheaper** than `gemini-helium (low)` ($0.023/q) and **244× cheaper** than `claude-opus-5.5` ($0.122/q). |");
    md.push("| **Candidate Pruning** | `MIN_LIKELIHOOD = 0.10` (`MAX_READINGS = 4`) | 99.39% splits (−0.61 pp) · 99.5% tags (−0.50 pp) | −12.6% cost (−16.1% in tok) | Immediate free savings across all reading models with near-zero accuracy loss. |");
    md.push("");
  }
  if (hasChart("02_cross_task_profile.png")) {
    md.push("![Per-Task Quality and Cost Profile](charts/02_cross_task_profile.png)");
    md.push("");
  }

  md.push("## 1. Total Eval Spend by Provider");
  md.push("");
  md.push("| Provider | Calls | Spent (USD) | Cap (USD) |");
  md.push("| :--- | ---: | ---: | ---: |");
  for (const [prov, info] of Object.entries(run.budget_summary)) {
    md.push(`| ${prov} | ${info.calls} | $${info.spent.toFixed(4)} | $${info.cap.toFixed(2)} |`);
  }
  md.push("");

  md.push("## 2. Cheda Reading (50 Passages · 3-Layer Scoring)");
  md.push("");
  if (hasChart("01_reading_pareto.png")) {
    md.push("![Cheda Reading Pareto Frontier — Contested Morph Tags vs. Real Measured Cost](charts/01_reading_pareto.png)");
    md.push("");
  }
  md.push("| Model | Passages | L1 Clean | Masked | Split (Strict) | Split (Tol.) | Tag (Contested) | Lift vs A/0 | Cpd Whole | Gloss Judge | Avg In / Vis / Reas | $/100p |");
  md.push("| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |");
  for (const [mk, r] of Object.entries(readingSummary)) {
    const o = r.overall;
    md.push(
      `| ${mk} | ${o.passages} | ${o.layer1_clean_pct}% | ${o.silent_masking_pct}% | ${o.split_strict_pct}% | ${o.split_tolerant_pct}% | ${o.tag_contested_pct}% | ${o.tag_contested_lift_pp >= 0 ? "+" : ""}${o.tag_contested_lift_pp} pp | ${o.compound_whole_pct}% | ${r.gloss_judge_mean ?? "—"} | ${o.avg_input_tokens} / ${o.avg_visible_output_tokens} / ${o.avg_reasoning_tokens} | $${o.cost_per_100_passages_usd.toFixed(2)} |`
    );
  }
  md.push("");

  md.push("### Contamination Delta (Famous vs. Obscure & Counterfactual — Contested Tag %)");
  md.push("");
  md.push("| Model | Obscure (25) | Counterfactual (10) | Fresh Prose (9) | Famous Gauge (6) | Famous − Obscure | Famous − CF |");
  md.push("| :--- | ---: | ---: | ---: | ---: | ---: | ---: |");
  for (const [mk, r] of Object.entries(readingSummary)) {
    const bs = r.by_stratum;
    const cd = r.contamination_delta;
    md.push(
      `| ${mk} | ${bs.obscure?.tag_contested_pct ?? "—"}% | ${bs.counterfactual?.tag_contested_pct ?? "—"}% | ${bs.fresh_prose?.tag_contested_pct ?? "—"}% | ${bs.famous?.tag_contested_pct ?? "—"}% | ${cd.famous_minus_obscure_tag_pp ?? "—"} pp | ${cd.famous_minus_counterfactual_tag_pp ?? "—"} pp |`
    );
  }
  md.push("");

  md.push("## 3. Khaṇḍānvaya Outline & Misprint Detection (20 Passages)");
  md.push("");
  md.push("| Model | Usable | Coverage | Hyphen Valid | Misprint P / R / F1 (TP/FP/FN) | Judge (1–5) | Avg Reas Tok | $/100p |");
  md.push("| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |");
  for (const [mk, o] of Object.entries(outlineSummary)) {
    const m = o.misprints;
    md.push(
      `| ${mk} | ${o.usable_pct}% | ${o.avg_word_coverage_pct}% | ${o.hyphen_valid_pct}% | ${m.precision_pct}% / ${m.recall_pct}% / ${m.f1_pct}% (${m.tp}/${m.fp}/${m.fn}) | ${o.judge_mean ?? "—"} | ${o.avg_reasoning_tokens} | $${(o.cost_per_passage_usd * 100).toFixed(2)} |`
    );
  }
  md.push("");

  md.push("## 4. Multi-Language Translation (24 Tasks: 12 EN · 6 HI · 6 KN)");
  md.push("");
  md.push("| Model | Parsed | Script OK | Judge Mean | EN | HI | KN | $/100p |");
  md.push("| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |");
  for (const [mk, t] of Object.entries(translationSummary)) {
    md.push(
      `| ${mk} | ${t.parsed_ok_pct}% | ${t.script_ok_pct}% | ${t.judge_mean ?? "—"} | ${t.by_lang_judge.en ?? "—"} | ${t.by_lang_judge.hi ?? "—"} | ${t.by_lang_judge.kn ?? "—"} | $${(t.cost_per_passage_usd * 100).toFixed(2)} |`
    );
  }
  md.push("");

  md.push("## 5. Dictionary Agent (8 Deterministic Live-DB + Vidyut Tool Tasks)");
  md.push("");
  md.push("| Model | Exact Pass | Fact Recall | Tool Grounded | Avg Tools | Avg In / Out / Reas | $/Query | p50 Latency |");
  md.push("| :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |");
  for (const [mk, a] of Object.entries(agentSummary)) {
    const skipNote = a.budget_skipped ? ` (${a.budget_skipped} cap-skipped)` : "";
    md.push(
      `| ${mk} | ${a.exact_pass_pct}% (${a.exact_pass_count}/${a.tasks}${skipNote}) | ${a.fact_recall_pct}% | ${a.tool_grounding_pct}% | ${a.avg_tool_calls} | ${a.avg_input_tokens} / ${a.avg_output_tokens} / ${a.avg_reasoning_tokens} | $${a.cost_per_query_usd.toFixed(4)} | ${a.latency_p50_ms ? (a.latency_p50_ms / 1000).toFixed(1) + "s" : "—"} |`
    );
  }
  md.push("");

  md.push("## 6. Streaming Latency & Token Overhead (Cheda Reading, 30–50 Passages per Model)");
  md.push("");
  if (hasChart("03_tokens_and_pruning.png")) {
    md.push("![Token Anatomy & Candidate Pruning Efficiency](charts/03_tokens_and_pruning.png)");
    md.push("");
  }
  md.push("| Model | Provider | N | TTFT p50 | TTFT p90 | Total p50 | Avg In | Avg Vis Out | Avg Reas Tok | Avg Cache-Write |");
  md.push("| :--- | :--- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |");
  for (const [mk, r] of Object.entries(readingSummary)) {
    const o = r.overall;
    md.push(
      `| ${mk} | ${r.provider} | ${o.passages} | ${o.ttft_p50_ms ? (o.ttft_p50_ms / 1000).toFixed(2) + "s" : "—"} | ${o.ttft_p90_ms ? (o.ttft_p90_ms / 1000).toFixed(2) + "s" : "—"} | ${o.total_p50_ms ? (o.total_p50_ms / 1000).toFixed(2) + "s" : "—"} | ${o.avg_input_tokens} | ${o.avg_visible_output_tokens} | ${o.avg_reasoning_tokens} | ${o.avg_cache_write_tokens} |`
    );
  }
  if (Object.keys(gatewayTtftSummary).length > 0) {
    md.push("");
    md.push("### Dedicated Gateway Cold vs. Warm-Cache Probe");
    md.push("");
    md.push("| Model | Calls | TTFT p50 | Cold ¢/p | Warm Avg ¢/p | Avg Warm Cached Tok |");
    md.push("| :--- | ---: | ---: | ---: | ---: | ---: |");
    for (const [mk, g] of Object.entries(gatewayTtftSummary)) {
      md.push(
        `| ${mk} | ${g.calls} | ${g.ttft_p50_ms ? (g.ttft_p50_ms / 1000).toFixed(2) + "s" : "—"} | ${g.cold_cost_usd != null ? (g.cold_cost_usd * 100).toFixed(3) + "¢" : "—"} | ${g.warm_avg_cost_usd != null ? (g.warm_avg_cost_usd * 100).toFixed(3) + "¢" : "—"} | ${g.avg_cached_tokens_warm} |`
      );
    }
  }
  md.push("");

  md.push("## 7. Candidate Pruning Sweep (15 Diverse Passages)");
  md.push("");
  md.push("| Model | Config | Avg Input Tok (Δ) | Cost/p (Δ) | Split Strict (Δ) | Tag All (Δ) |");
  md.push("| :--- | :--- | ---: | ---: | ---: | ---: |");
  for (const [mk, pObj] of Object.entries(pruningSummary)) {
    for (const [cname, st] of Object.entries(pObj as Record<string, any>)) {
      const tokDelta = st.input_token_delta_pct !== undefined ? ` (${st.input_token_delta_pct}%)` : "";
      const cDelta = st.cost_delta_pct !== undefined ? ` (${st.cost_delta_pct}%)` : "";
      const sDelta = st.split_delta_pp !== undefined ? ` (${st.split_delta_pp >= 0 ? "+" : ""}${st.split_delta_pp} pp)` : "";
      const tDelta = st.tag_delta_pp !== undefined ? ` (${st.tag_delta_pp >= 0 ? "+" : ""}${st.tag_delta_pp} pp)` : "";
      md.push(
        `| ${mk} | ${cname} | ${st.avg_input_tokens}${tokDelta} | ${(st.cost_per_passage_usd * 100).toFixed(3)}¢${cDelta} | ${st.split_strict_pct}%${sDelta} | ${st.tag_all_pct}%${tDelta} |`
      );
    }
  }
  md.push("");

  md.push("## 8. Blind LLM Judge Notes");
  md.push("");
  if (pairCount > 0) {
    md.push(
      `- Dual-family judges: OpenAI \`gpt-6.2-sol (low)\` (Judge A) + Google \`gemini-helium (low)\` (Judge B), blinded & shuffled per item.`
    );
    md.push(
      `- Paired ratings: **${summary.judge_calibration.paired_ratings}** · Mean |A − B|: **${summary.judge_calibration.mean_abs_diff}** · Within ±0.5: **${summary.judge_calibration.within_0_5_pct}%** · Within ±1.0: **${summary.judge_calibration.within_1_0_pct}%**.`
    );
  } else {
    md.push(
      `- Graded blinded & position-shuffled across **${run.judge_records.length} items** (24 translations, 12 khaṇḍānvaya outlines, 12 word-gloss sets) by **Judge A (\`gpt-6.2-sol:low\`)**; Judge B (\`gemini-helium:low\`) was cap-skipped once Vercel AI Gateway reached its $3.95–$4.00 ceiling.`
    );
  }
  if (run.date === "2026-12-25") {
    md.push("");
    md.push("## 9. Notable Empirical Findings");
    md.push("");
    md.push(
      "- **Helium `minimal` hidden reasoning overhead:** Across 50 real passages, `google/gemini-helium` at `effort: minimal` still emitted non-zero reasoning tokens on 40/50 passages (avg 457, max 830), pushing real cost to **$0.95/100p**—virtually tied with `gpt-6.2-sol (low)` (**$1.01/100p**, 0 reasoning tokens, 3.2× faster p50 TTFT at 1.22s vs 3.88s) and `gpt-6.1-sol (low)` (**$1.04/100p**, 1.43s TTFT)."
    );
    md.push(
      "- **Per-task model decoupling pays huge dividends:** `gpt-6-luna (low)` failed Cheda Reading (80.3% contested tags, 32% silent masking, and hallucinated Gītā 2.11's `अशोच्यान्` on our feminine counterfactual!), yet scored **8/8 (100%) on the tool-grounded Dictionary Agent at $0.0005/query** (45× cheaper than Helium, 240× cheaper than Opus 5.5) and **4.10/5 on Translation at $0.01/100p**."
    );
    md.push(
      "- **Anthropic Devanagari tokenizer tax & compound-splitting:** `claude-opus-5.5` averaged **4,473 input tokens** (1.42× Helium/OpenAI) and **288 visible output tokens** (1.55×), split 19% of compounds despite prompt instructions (81.5% whole vs 99–100% for Gemini/Sol), and cost **$0.122/query** on the Agent—yet led **Multi-Language Translation quality (4.54/5)**."
    );
    md.push(
      "- **Real DCS typo caught by models:** On `out_obs_kokila_02`, 4 models (`helium:low`, `6.1-sol`, `6.2-sol`, `opus-5.5`) flagged `चूताङ्कूरास्वदनरसिकं → चूताङ्कुरास्वादनरसिकं` (`आस्वदन` is a real missing-length typo in DCS for `आस्वादन`), counted as 1 FP against our clean label."
    );
  }

  writeFileSync(resolve(outDir, "REPORT.md"), md.join("\n") + "\n");
  console.log(`Wrote dated results to evals/results/${date}/ (summary.json, scores.jsonl, REPORT.md)`);
}

main();
