#!/usr/bin/env bun
/**
 * Main TypeScript/Bun eval runner for Sanskrit Dictionary AI tasks.
 *
 * Usage:
 *   bun run evals/src/run.ts --dry-run
 *   bun run evals/src/run.ts --date 2026-12-25 --max-gateway 3.5 --max-openai 4.75 --max-openrouter 5.55
 *   bun run evals/src/run.ts --only reading,outline
 *
 * Resumable: every raw LLM completion is cached under `evals/.cache/raw/` (git-ignored).
 * Budget-safe: hard per-provider USD circuit-breakers abort BEFORE exceeding any cap.
 */

import { existsSync, mkdirSync, readFileSync, writeFileSync } from "fs";
import { resolve } from "path";
import { type BridgeChedaChunk, EvalBridge } from "./bridge";
import type { AgentTask, EvalPassage, OutlineTask, TranslationTask } from "./build-dataset";
import { type JudgeScores, judgeItemDualFamily } from "./judge";
import {
  type AgentRunResult,
  BudgetGuard,
  type CompletionResult,
  MODELS,
  type ProviderId,
  callStreamingChat,
  loadEnvKeys,
  runToolAgentLoop,
} from "./providers";
import {
  type AgentTaskScore,
  type OutlineTaskScore,
  type ReadingPassageScore,
  type TranslationTaskScore,
  scoreAgentTask,
  scoreOutlineTask,
  scoreReadingPassage,
  scoreTranslationTask,
} from "./scoring";

const REPO_ROOT = resolve(import.meta.dir, "../..");
const DATASET_DIR = resolve(REPO_ROOT, "evals/datasets/v1");
const CACHE_ROOT = resolve(REPO_ROOT, "evals/.cache");

function readJsonl<T>(path: string): T[] {
  return readFileSync(path, "utf8")
    .split("\n")
    .map((l) => l.trim())
    .filter(Boolean)
    .map((l) => JSON.parse(l) as T);
}

function parseArgs() {
  const args = process.argv.slice(2);
  const get = (flag: string, def: string) => {
    const i = args.indexOf(flag);
    return i !== -1 && args[i + 1] ? args[i + 1] : def;
  };
  const date = get("--date", new Date().toISOString().slice(0, 10));
  const onlyStr = get("--only", "reading,outline,translate,agent,pruning,ttft,judge");
  return {
    date,
    dryRun: args.includes("--dry-run"),
    only: new Set(onlyStr.split(",").map((s) => s.trim()).filter(Boolean)),
    concurrency: Math.max(1, Number(get("--concurrency", "4"))),
    caps: {
      gateway: Number(get("--max-gateway", "3.60")),
      openai: Number(get("--max-openai", "4.60")),
      openrouter: Number(get("--max-openrouter", "0.95")),
    },
  };
}

/** Run async tasks with bounded concurrency. */
async function mapPool<T, R>(items: T[], limit: number, fn: (item: T, idx: number) => Promise<R>): Promise<R[]> {
  const out = new Array<R>(items.length);
  let next = 0;
  const workers = Array.from({ length: Math.min(limit, items.length) }, async () => {
    while (true) {
      const idx = next++;
      if (idx >= items.length) break;
      out[idx] = await fn(items[idx], idx);
    }
  });
  await Promise.all(workers);
  return out;
}

/**
 * Group model entries by provider and run independent providers in parallel, while keeping models
 * on the same provider sequential so per-provider concurrency never exceeds `--concurrency`.
 */
async function runByProvider<T extends { provider?: ProviderId; key: string }, R>(
  entries: T[],
  fn: (entry: T) => Promise<R[]>
): Promise<R[]> {
  const byProv = new Map<ProviderId, T[]>();
  for (const e of entries) {
    const prov = e.provider ?? MODELS[e.key].provider;
    const arr = byProv.get(prov) ?? [];
    arr.push(e);
    byProv.set(prov, arr);
  }
  const chunks = await Promise.all(
    [...byProv.values()].map(async (list) => {
      const res: R[] = [];
      for (const item of list) res.push(...(await fn(item)));
      return res;
    })
  );
  return chunks.flat();
}

/** Pick N stratified passages across all 4 strata. */
function stratifiedSubset(
  passages: EvalPassage[],
  quotas: Record<EvalPassage["stratum"], number>
): Set<string> {
  const chosen = new Set<string>();
  const counts: Record<string, number> = {};
  for (const p of passages) {
    const c = counts[p.stratum] ?? 0;
    if (c < quotas[p.stratum]) {
      chosen.add(p.id);
      counts[p.stratum] = c + 1;
    }
  }
  return chosen;
}

/** Pick 15 diverse passages for the Candidate Pruning sweep. */
function pruningSubset(passages: EvalPassage[]): EvalPassage[] {
  const quotas: Record<EvalPassage["stratum"], number> = {
    obscure: 9,
    counterfactual: 3,
    fresh_prose: 2,
    famous: 1,
  };
  const out: EvalPassage[] = [];
  const counts: Record<string, number> = {};
  for (const p of passages) {
    const c = counts[p.stratum] ?? 0;
    if (c < quotas[p.stratum]) {
      out.push(p);
      counts[p.stratum] = c + 1;
    }
  }
  return out;
}

/** Format an AiOutline as readable indented text for blind LLM judging. */
function formatOutlineForJudge(outline: {
  lines: { depth: number; words: { text: string; at: [number, number][] }[] }[];
  misprints: { written: string; right: string }[];
}): string {
  const parts: string[] = [];
  for (const m of outline.misprints) {
    parts.push(`! ${m.written} = ${m.right}`);
  }
  for (const l of outline.lines) {
    const indent = "  ".repeat(l.depth);
    const words = l.words.map((w) => (w.at.length === 0 ? `(${w.text})` : w.text)).join(" ");
    parts.push(`${indent}${words}`);
  }
  return parts.join("\n") || "(empty outline)";
}

/** Format Layer 3 word glosses compactly for blind LLM judging. */
function formatGlossesForJudge(
  chunks: (null | { chunk: string; words: { word: string; tag: string | null; gloss: string }[] })[]
): string {
  return chunks
    .map((c, i) => {
      if (!c) return `#${i}: (dropped)`;
      return `#${i}: ` + c.words.map((w) => `${w.word} [${w.tag ?? "?"}] = ${w.gloss || "(blank)"}`).join(" | ");
    })
    .join("\n");
}

export interface RunArtifact {
  date: string;
  generated_at: string;
  dataset_version: string;
  budget_summary: ReturnType<BudgetGuard["summary"]>;
  reading_records: {
    score: ReadingPassageScore;
    completion: Omit<CompletionResult, "content"> & { raw_chars: number };
    layer3_chunks: unknown;
  }[];
  outline_records: {
    score: OutlineTaskScore;
    completion: Omit<CompletionResult, "content"> & { raw_chars: number };
    outline_text: string;
  }[];
  translation_records: {
    score: TranslationTaskScore;
    completion: Omit<CompletionResult, "content"> & { raw_chars: number };
  }[];
  agent_records: {
    score: AgentTaskScore;
    run: Omit<AgentRunResult, "final_answer"> & { answer_preview: string };
  }[];
  pruning_records: {
    config_name: string;
    max_readings: number;
    min_likelihood: number;
    model_key: string;
    passage_id: string;
    score: ReadingPassageScore;
    usage: CompletionResult["usage"];
    ttft_ms: number | null;
    total_ms: number;
  }[];
  gateway_ttft_records: {
    model_key: string;
    passage_id: string;
    call_index: number;
    is_cold: boolean;
    ttft_ms: number | null;
    total_ms: number;
    usage: CompletionResult["usage"];
    error?: string;
  }[];
  judge_records: JudgeScores[];
}

async function main() {
  const cfg = parseArgs();
  const keys = loadEnvKeys();
  const rawCacheDir = resolve(CACHE_ROOT, "raw");
  const runCachePath = resolve(CACHE_ROOT, `run_${cfg.date}.json`);
  const ledgerPath = resolve(CACHE_ROOT, `spend_${cfg.date}.json`);
  mkdirSync(rawCacheDir, { recursive: true });

  const budget = new BudgetGuard(cfg.caps, ledgerPath);
  const passages = readJsonl<EvalPassage>(resolve(DATASET_DIR, "passages.jsonl"));
  const outlines = readJsonl<OutlineTask>(resolve(DATASET_DIR, "outlines.jsonl"));
  const translations = readJsonl<TranslationTask>(resolve(DATASET_DIR, "translations.jsonl"));
  const agentTasks = readJsonl<AgentTask>(resolve(DATASET_DIR, "agent_tasks.jsonl"));

  console.log(`Loaded v1 dataset: ${passages.length} passages, ${outlines.length} outlines, ${translations.length} translations, ${agentTasks.length} agent tasks`);
  console.log("Budget caps:", cfg.caps);
  console.log("Current ledger:", budget.summary());

  if (cfg.dryRun) {
    console.log("Dry-run complete. No paid API calls executed.");
    return;
  }

  // Load any partial run artifact so `--only` reruns merge cleanly!
  const artifact: RunArtifact = existsSync(runCachePath)
    ? JSON.parse(readFileSync(runCachePath, "utf8"))
    : {
        date: cfg.date,
        generated_at: new Date().toISOString(),
        dataset_version: "v1",
        budget_summary: budget.summary(),
        reading_records: [],
        outline_records: [],
        translation_records: [],
        agent_records: [],
        pruning_records: [],
        gateway_ttft_records: [],
        judge_records: [],
      };

  const saveProgress = () => {
    artifact.generated_at = new Date().toISOString();
    artifact.budget_summary = budget.summary();
    writeFileSync(runCachePath, JSON.stringify(artifact, null, 2));
  };

  const bridge = await EvalBridge.start();

  try {
    // Pre-build exact vidyut prompts + candidates for all 50 passages once (offline, ~0.3s!)
    console.log("\n[Prep] Building exact vidyut candidates for 50 passages...");
    const chedaBuilt = new Map<
      string,
      { systemPrompt: string; userInput: string; chunks: BridgeChedaChunk[] }
    >();
    for (const p of passages) {
      const b = await bridge.buildCheda({ passages: [p.text], lang: "en" });
      chedaBuilt.set(p.id, {
        systemPrompt: b.system_prompt,
        userInput: b.user_input,
        chunks: b.passages[0].chunks,
      });
    }

    // ---- SUITE 1: CHEDA READING (50 passages; stratified subsets for costly secondary configs) ----
    if (cfg.only.has("reading")) {
      console.log("\n=== SUITE 1: CHEDA READING ===");
      const set30 = stratifiedSubset(passages, { obscure: 15, counterfactual: 6, fresh_prose: 5, famous: 4 });
      const set35 = stratifiedSubset(passages, { obscure: 18, counterfactual: 8, fresh_prose: 5, famous: 4 });
      const set40 = stratifiedSubset(passages, { obscure: 20, counterfactual: 8, fresh_prose: 7, famous: 5 });
      const readingPlan: { key: string; provider?: ProviderId; ids?: Set<string> }[] = [
        { key: "gemini-helium:minimal", provider: "gateway" },
        { key: "gemini-helium:low", provider: "gateway", ids: set30 },
        { key: "gemini-4-neon:low", provider: "gateway", ids: set40 },
        { key: "gpt-6-luna:none", provider: "openai" },
        { key: "gpt-6-luna:low", provider: "openai" },
        { key: "gpt-6.1-sol:low", provider: "openai" },
        { key: "gpt-6.2-sol:low", provider: "openai" },
        { key: "gpt-6.3-astra:low", provider: "openai", ids: set40 },
        { key: "claude-opus-5.5:low", provider: "openrouter", ids: set35 },
      ];

      artifact.reading_records = await runByProvider(readingPlan, async (entry) => {
        const spec = MODELS[entry.key];
        const prov = entry.provider ?? spec.provider;
        const targetPassages = entry.ids ? passages.filter((p) => entry.ids!.has(p.id)) : passages;
        console.log(
          `  -> ${spec.key} via ${prov} (${targetPassages.length} passages, remaining $${budget.remaining(prov).toFixed(2)})`
        );
        const recs = await mapPool(targetPassages, cfg.concurrency, async (p) => {
          const built = chedaBuilt.get(p.id)!;
          let comp: CompletionResult;
          try {
            comp = await callStreamingChat({
              spec,
              provider: prov,
              systemPrompt: built.systemPrompt,
              userInput: built.userInput,
              maxTokens: 4096,
              cacheDir: rawCacheDir,
              cacheTag: `read_${p.id}`,
              keys,
              budget,
              estimatedMaxUsd: 0.04,
            });
          } catch (e: any) {
            console.warn(`    [STOP] ${spec.key} ${p.id}: ${e.message}`);
            return null;
          }
          const { score, bridgeResult } = await scoreReadingPassage({
            bridge,
            passage: p,
            chedaChunks: built.chunks,
            rawOutput: comp.content,
            modelKey: spec.key,
          });
          const { content, ...compMeta } = comp;
          return {
            score,
            completion: { ...compMeta, raw_chars: content.length },
            layer3_chunks: bridgeResult.layer3.chunks,
          };
        });
        const valid = recs.filter((x): x is NonNullable<typeof x> => x !== null);
        const avgStrict =
          valid.reduce((s, r) => s + r.score.split_strict_correct, 0) /
          Math.max(1, valid.reduce((s, r) => s + r.score.chunks_total, 0));
        const avgTag =
          valid.reduce((s, r) => s + r.score.tag_correct, 0) /
          Math.max(1, valid.reduce((s, r) => s + r.score.words_total, 0));
        const costSum = valid.reduce((s, r) => s + r.completion.usage.cost_usd, 0);
        console.log(
          `     done ${valid.length}/${targetPassages.length} (${spec.key}): split_strict=${(avgStrict * 100).toFixed(1)}% tag=${(avgTag * 100).toFixed(1)}% cost=$${costSum.toFixed(4)}`
        );
        return valid;
      });
      saveProgress();
    }

    // ---- SUITE 2: KHAṆḌĀNVAYA OUTLINE + MISPRINT PROOFREADING (20 passages) ----
    if (cfg.only.has("outline")) {
      console.log("\n=== SUITE 2: KHAṆḌĀNVAYA OUTLINE & MISPRINTS ===");
      const outlineBuilt = new Map<
        string,
        { systemPrompt: string; userInput: string; written: string[] }
      >();
      for (const o of outlines) {
        const b = await bridge.buildOutline({ passages: [{ text: o.text, reading: o.reading }] });
        outlineBuilt.set(o.id, {
          systemPrompt: b.system_prompt,
          userInput: b.user_input,
          written: b.passages[0].written,
        });
      }

      // Keep OpenRouter strictly <= $0.95 (12 outlines for Opus 5.5 incl. all 4 planted typos!)
      const opusOutlineIds = new Set([
        ...outlines.filter((o) => o.has_planted_misprint).map((o) => o.id),
        ...outlines.filter((o) => !o.has_planted_misprint).slice(0, 8).map((o) => o.id),
      ]);
      const outlinePlan: { key: string; provider: ProviderId; ids?: Set<string> }[] = [
        { key: "gemini-helium:minimal", provider: "gateway" },
        { key: "gemini-helium:low", provider: "gateway" },
        { key: "gemini-4-neon:low", provider: "gateway" },
        { key: "gpt-6-luna:none", provider: "openai" },
        { key: "gpt-6-luna:low", provider: "openai" },
        { key: "gpt-6.1-sol:low", provider: "openai" },
        { key: "gpt-6.2-sol:low", provider: "openai" },
        { key: "gpt-6.3-astra:low", provider: "openai" },
        { key: "claude-opus-5.5:low", provider: "gateway", ids: opusOutlineIds },
      ];

      const newOutlines: RunArtifact["outline_records"] = [];
      for (const entry of outlinePlan) {
        const spec = MODELS[entry.key];
        const prov = entry.provider;
        const targetOutlines = entry.ids ? outlines.filter((o) => entry.ids!.has(o.id)) : outlines;
        console.log(
          `  -> ${spec.key} via ${prov} (${targetOutlines.length} outlines, remaining $${budget.remaining(prov).toFixed(2)})`
        );
        const recs = await mapPool(targetOutlines, cfg.concurrency, async (o) => {
          const built = outlineBuilt.get(o.id)!;
          let comp: CompletionResult;
          try {
            comp = await callStreamingChat({
              spec,
              provider: prov,
              systemPrompt: built.systemPrompt,
              userInput: built.userInput,
              maxTokens: 4096,
              cacheDir: rawCacheDir,
              cacheTag: `outline_${o.id}`,
              keys,
              budget,
              estimatedMaxUsd: 0.04,
            });
          } catch (e: any) {
            console.warn(`    [STOP] ${spec.key} ${o.id}: ${e.message}`);
            return null;
          }
          const { score, bridgeResult } = await scoreOutlineTask({
            bridge,
            task: o,
            written: built.written,
            rawOutput: comp.content,
            modelKey: spec.key,
          });
          const { content, ...compMeta } = comp;
          return {
            score,
            completion: { ...compMeta, raw_chars: content.length },
            outline_text: formatOutlineForJudge(bridgeResult.layer3.outline),
          };
        });
        const valid = recs.filter((x): x is NonNullable<typeof x> => x !== null);
        newOutlines.push(...valid);
        const usable = valid.filter((r) => r.score.usable).length;
        const tp = valid.reduce((s, r) => s + r.score.misprint_tp, 0);
        const fp = valid.reduce((s, r) => s + r.score.misprint_fp, 0);
        const costSum = valid.reduce((s, r) => s + r.completion.usage.cost_usd, 0);
        console.log(
          `     done ${valid.length}/${outlines.length}: usable=${usable}/${valid.length} misprints(tp=${tp},fp=${fp}) cost=$${costSum.toFixed(4)}`
        );
      }
      artifact.outline_records = newOutlines;
      saveProgress();
    }

    // ---- SUITE 3: MULTI-LANGUAGE TRANSLATION (24 tasks: 12 en, 6 hi, 6 kn) ----
    if (cfg.only.has("translate")) {
      console.log("\n=== SUITE 3: MULTI-LANGUAGE TRANSLATION (en / hi / kn) ===");
      const transBuilt = new Map<string, { systemPrompt: string; userInput: string }>();
      for (const t of translations) {
        const b = await bridge.buildTranslate({ passages: [t.text], lang: t.lang });
        transBuilt.set(t.id, { systemPrompt: b.system_prompt, userInput: b.user_input });
      }

      // Stratified 12-item translation slice for Opus 5.5 (6 en, 3 hi, 3 kn) to stay inside Gateway $4 cap
      const opusTransIds = new Set([
        ...translations.filter((t) => t.lang === "en").slice(0, 6).map((t) => t.id),
        ...translations.filter((t) => t.lang === "hi").slice(0, 3).map((t) => t.id),
        ...translations.filter((t) => t.lang === "kn").slice(0, 3).map((t) => t.id),
      ]);
      const transPlan: { key: string; provider: ProviderId; ids?: Set<string> }[] = [
        { key: "gemini-helium:minimal", provider: "gateway" },
        { key: "gemini-4-neon:low", provider: "gateway" },
        { key: "gpt-6-luna:none", provider: "openai" },
        { key: "gpt-6-luna:low", provider: "openai" },
        { key: "gpt-6.1-sol:low", provider: "openai" },
        { key: "gpt-6.2-sol:low", provider: "openai" },
        { key: "gpt-6.3-astra:low", provider: "openai" },
        { key: "claude-opus-5.5:low", provider: "gateway", ids: opusTransIds },
      ];

      const newTrans: RunArtifact["translation_records"] = [];
      for (const entry of transPlan) {
        const spec = MODELS[entry.key];
        const prov = entry.provider;
        const targetTrans = entry.ids ? translations.filter((t) => entry.ids!.has(t.id)) : translations;
        console.log(`  -> ${spec.key} via ${prov} (${targetTrans.length} items)`);
        const recs = await mapPool(targetTrans, cfg.concurrency, async (t) => {
          const built = transBuilt.get(t.id)!;
          let comp: CompletionResult;
          try {
            comp = await callStreamingChat({
              spec,
              provider: prov,
              systemPrompt: built.systemPrompt,
              userInput: built.userInput,
              maxTokens: 1024,
              cacheDir: rawCacheDir,
              cacheTag: `trans_${t.id}`,
              keys,
              budget,
              estimatedMaxUsd: 0.025,
            });
          } catch (e: any) {
            console.warn(`    [STOP] ${spec.key} ${t.id}: ${e.message}`);
            return null;
          }
          const score = await scoreTranslationTask({
            bridge,
            task: t,
            rawOutput: comp.content,
            modelKey: spec.key,
          });
          const { content, ...compMeta } = comp;
          return {
            score,
            completion: { ...compMeta, raw_chars: content.length },
          };
        });
        const valid = recs.filter((x): x is NonNullable<typeof x> => x !== null);
        newTrans.push(...valid);
        const ok = valid.filter((r) => r.score.parsed_ok && r.score.script_ok).length;
        const costSum = valid.reduce((s, r) => s + r.completion.usage.cost_usd, 0);
        console.log(`     done ${valid.length}/${translations.length}: ok=${ok} cost=$${costSum.toFixed(4)}`);
      }
      artifact.translation_records = newTrans;
      saveProgress();
    }

    // ---- SUITE 4: DICTIONARY AGENT TOOL-USE (8 deterministic tasks) ----
    if (cfg.only.has("agent")) {
      console.log("\n=== SUITE 4: DICTIONARY AGENT (LIVE POSTGRES + VIDYUT TOOLS) ===");
      const agentSpec = await bridge.agentInit();
      const agentPlan: { key: string; provider: ProviderId }[] = [
        { key: "gemini-helium:low", provider: "gateway" },
        { key: "gemini-4-neon:low", provider: "gateway" },
        { key: "gpt-6-luna:low", provider: "openai" },
        { key: "gpt-6.1-sol:low", provider: "openai" },
        { key: "gpt-6.2-sol:low", provider: "openai" },
        { key: "gpt-6.3-astra:low", provider: "openai" },
        { key: "claude-opus-5.5:low", provider: "gateway" },
      ];

      const newAgents: RunArtifact["agent_records"] = [];
      for (const entry of agentPlan) {
        const spec = MODELS[entry.key];
        const prov = entry.provider;
        console.log(
          `  -> ${spec.key} via ${prov} (${agentTasks.length} tasks, remaining $${budget.remaining(prov).toFixed(2)})`
        );
        const recs = await mapPool(agentTasks, 2, async (task) => {
          const run = await runToolAgentLoop({
            spec,
            provider: prov,
            systemPrompt: agentSpec.system_prompt,
            tools: agentSpec.tools,
            question: task.question,
            execTool: async (name, args) => (await bridge.agentExec(name, args)).output,
            cacheDir: rawCacheDir,
            cacheTag: task.id,
            keys,
            budget,
            maxSteps: 6,
          });
          const score = scoreAgentTask(task, run);
          const { final_answer, ...runMeta } = run;
          return {
            score,
            run: { ...runMeta, answer_preview: final_answer.slice(0, 500) },
          };
        });
        newAgents.push(...recs);
        const pass = recs.filter((r) => r.score.all_facts_pass).length;
        const factRate =
          recs.reduce((s, r) => s + r.score.facts_matched, 0) /
          Math.max(1, recs.reduce((s, r) => s + r.score.facts_total, 0));
        const costSum = recs.reduce((s, r) => s + r.run.usage.cost_usd, 0);
        console.log(
          `     done ${recs.length}/${agentTasks.length}: exact_pass=${pass}/${recs.length} facts=${(factRate * 100).toFixed(1)}% cost=$${costSum.toFixed(4)}`
        );
      }
      artifact.agent_records = newAgents;
      saveProgress();
    }

    // ---- SUITE 5: CANDIDATE PRUNING SWEEP (20 passages × 2 tighter thresholds) ----
    if (cfg.only.has("pruning")) {
      console.log("\n=== SUITE 5: CANDIDATE PRUNING SWEEP ===");
      const subset = pruningSubset(passages);
      const pruneConfigs = [
        { name: "moderate_0.10_top4", max_readings: 4, min_likelihood: 0.1 },
        { name: "aggressive_0.15_top3", max_readings: 3, min_likelihood: 0.15 },
      ];
      const pruneModels: { key: string; provider: ProviderId }[] = [
        { key: "gemini-helium:minimal", provider: "gateway" },
        { key: "gpt-6.2-sol:low", provider: "openai" },
      ];

      const newPrunes: RunArtifact["pruning_records"] = [];
      for (const pc of pruneConfigs) {
        const builtMap = new Map<
          string,
          { systemPrompt: string; userInput: string; chunks: BridgeChedaChunk[] }
        >();
        for (const p of subset) {
          const b = await bridge.buildCheda({
            passages: [p.text],
            lang: "en",
            max_readings: pc.max_readings,
            min_likelihood: pc.min_likelihood,
          });
          builtMap.set(p.id, {
            systemPrompt: b.system_prompt,
            userInput: b.user_input,
            chunks: b.passages[0].chunks,
          });
        }
        for (const entry of pruneModels) {
          const spec = MODELS[entry.key];
          console.log(`  -> ${pc.name} | ${spec.key} via ${entry.provider}`);
          const recs = await mapPool(subset, cfg.concurrency, async (p) => {
            const built = builtMap.get(p.id)!;
            let comp: CompletionResult;
            try {
              comp = await callStreamingChat({
                spec,
                provider: entry.provider,
                systemPrompt: built.systemPrompt,
                userInput: built.userInput,
                maxTokens: 4096,
                cacheDir: rawCacheDir,
                cacheTag: `prune_${pc.name}_${p.id}`,
                keys,
                budget,
                estimatedMaxUsd: 0.035,
              });
            } catch (e: any) {
              console.warn(`    [STOP] ${pc.name} ${spec.key}: ${e.message}`);
              return null;
            }
            const { score } = await scoreReadingPassage({
              bridge,
              passage: p,
              chedaChunks: built.chunks,
              rawOutput: comp.content,
              modelKey: spec.key,
              maxReadings: pc.max_readings,
              minLikelihood: pc.min_likelihood,
            });
            return {
              config_name: pc.name,
              max_readings: pc.max_readings,
              min_likelihood: pc.min_likelihood,
              model_key: spec.key,
              passage_id: p.id,
              score,
              usage: comp.usage,
              ttft_ms: comp.ttft_ms,
              total_ms: comp.total_ms,
            };
          });
          newPrunes.push(...recs.filter((x): x is NonNullable<typeof x> => x !== null));
        }
      }
      artifact.pruning_records = newPrunes;
      saveProgress();
    }

    // ---- SUITE 6: LIVE VERCEL AI GATEWAY TTFT + COLD/WARM CACHE BENCHMARK (ALL 7 MODELS) ----
    if (cfg.only.has("ttft")) {
      console.log("\n=== SUITE 6: VERCEL AI GATEWAY LIVE TTFT & COLD/WARM PROBE ===");
      const probeIds = ["obs_narma_02", "obs_syaini_01"];
      const probePassages = probeIds.map((id) => passages.find((p) => p.id === id)!);
      const ttftModels = [
        "gemini-helium:minimal",
        "gemini-4-neon:low",
        "gpt-6-luna:none",
        "gpt-6-luna:low",
        "gpt-6.1-sol:low",
        "gpt-6.2-sol:low",
        "gpt-6.3-astra:low",
        "claude-opus-5.5:low",
      ];

      const newTtft: RunArtifact["gateway_ttft_records"] = [];
      for (const mk of ttftModels) {
        const spec = MODELS[mk];
        console.log(
          `  -> Gateway live sequence: ${mk} (${probePassages.length} sequential calls, GW rem=$${budget.remaining("gateway").toFixed(2)})`
        );
        // Sequential per model so call 0 is cold and calls 1..4 test warm system-prompt caching!
        for (let i = 0; i < probePassages.length; i++) {
          const p = probePassages[i];
          const built = chedaBuilt.get(p.id)!;
          try {
            const comp = await callStreamingChat({
              spec,
              provider: "gateway",
              systemPrompt: built.systemPrompt,
              userInput: built.userInput,
              maxTokens: 4096,
              cacheDir: rawCacheDir,
              cacheTag: `gw_ttft_seq${i}_${p.id}`,
              keys,
              budget,
              estimatedMaxUsd: 0.04,
            });
            newTtft.push({
              model_key: mk,
              passage_id: p.id,
              call_index: i,
              is_cold: i === 0,
              ttft_ms: comp.ttft_ms,
              total_ms: comp.total_ms,
              usage: comp.usage,
              ...(comp.error ? { error: comp.error } : {}),
            });
          } catch (e: any) {
            console.warn(`    [STOP] gw_ttft ${mk}: ${e.message}`);
            break;
          }
        }
      }
      artifact.gateway_ttft_records = newTtft;
      saveProgress();
    }

    // ---- SUITE 7: DUAL-FAMILY BLIND LLM JUDGE (OpenAI 6.2-Sol + OpenRouter Opus 5.5) ----
    if (cfg.only.has("judge")) {
      console.log("\n=== SUITE 7: DUAL-FAMILY BLIND LLM JUDGE ===");
      const judgeOut: JudgeScores[] = [];

      // 7a. Judge all 24 Translations (en / hi / kn)
      const byTransTask = new Map<string, { model_key: string; text: string }[]>();
      for (const r of artifact.translation_records) {
        const arr = byTransTask.get(r.score.task_id) ?? [];
        arr.push({ model_key: r.score.model_key, text: r.score.translation });
        byTransTask.set(r.score.task_id, arr);
      }
      const transMap = new Map(translations.map((t) => [t.id, t]));
      const transIds = [...byTransTask.keys()];
      console.log(`  -> Judging ${transIds.length} translations...`);
      const tJudged = await mapPool(transIds, 3, async (tid) => {
        const t = transMap.get(tid)!;
        const cands = byTransTask.get(tid)!;
        try {
          return await judgeItemDualFamily({
            itemId: tid,
            taskKind: "translation",
            contextBlock: `TASK: Translate Sanskrit into ${t.lang.toUpperCase()}.\nSANSKRIT: ${t.text}\nREFERENCE (English meaning): ${t.reference_en}`,
            candidates: cands,
            cacheDir: rawCacheDir,
            keys,
            budget,
          });
        } catch (e: any) {
          console.warn(`    [STOP judge trans ${tid}]: ${e.message}`);
          return null;
        }
      });
      judgeOut.push(...tJudged.filter((x): x is JudgeScores => x !== null));

      // 7b. Judge 12 diverse Outlines (khaṇḍānvaya dependency tree accuracy)
      const byOutTask = new Map<string, { model_key: string; text: string }[]>();
      for (const r of artifact.outline_records) {
        const arr = byOutTask.get(r.score.task_id) ?? [];
        arr.push({ model_key: r.score.model_key, text: r.outline_text });
        byOutTask.set(r.score.task_id, arr);
      }
      const outMap = new Map(outlines.map((o) => [o.id, o]));
      const outIdsToJudge = outlines.slice(0, 12).map((o) => o.id).filter((id) => byOutTask.has(id));
      console.log(`  -> Judging ${outIdsToJudge.length} khaṇḍānvaya outlines...`);
      const oJudged = await mapPool(outIdsToJudge, 3, async (oid) => {
        const o = outMap.get(oid)!;
        const cands = byOutTask.get(oid)!;
        try {
          return await judgeItemDualFamily({
            itemId: oid,
            taskKind: "outline",
            contextBlock: `TASK: Khaṇḍānvaya indented dependency tree (main verb at depth 0, modifiers indented under head word, compounds hyphenated cleanly).\nSANSKRIT: ${o.text}\nREFERENCE MEANING: ${o.english_ref}`,
            candidates: cands,
            cacheDir: rawCacheDir,
            keys,
            budget,
          });
        } catch (e: any) {
          console.warn(`    [STOP judge outline ${oid}]: ${e.message}`);
          return null;
        }
      });
      judgeOut.push(...oJudged.filter((x): x is JudgeScores => x !== null));

      // 7c. Judge 12 obscure/counterfactual Reading gloss sets
      const glossTargetIds = [
        "obs_narma_01",
        "obs_narma_02",
        "obs_kokila_02",
        "obs_kokila_04",
        "obs_syaini_01",
        "obs_syaini_03",
        "obs_bkss_01",
        "obs_kavya_02",
        "obs_susruta_03",
        "cf_gita_01",
        "cf_gita_02",
        "fresh_02",
      ];
      const byReadId = new Map<string, { model_key: string; text: string }[]>();
      for (const r of artifact.reading_records) {
        if (!glossTargetIds.includes(r.score.passage_id)) continue;
        const arr = byReadId.get(r.score.passage_id) ?? [];
        arr.push({
          model_key: r.score.model_key,
          text: formatGlossesForJudge(r.layer3_chunks as any),
        });
        byReadId.set(r.score.passage_id, arr);
      }
      const pMap = new Map(passages.map((p) => [p.id, p]));
      const gIds = glossTargetIds.filter((id) => byReadId.has(id));
      console.log(`  -> Judging ${gIds.length} word-level contextual gloss sets...`);
      const gJudged = await mapPool(gIds, 3, async (pid) => {
        const p = pMap.get(pid)!;
        const cands = byReadId.get(pid)!;
        try {
          return await judgeItemDualFamily({
            itemId: `gloss_${pid}`,
            taskKind: "gloss",
            contextBlock: `TASK: Word-by-word contextual English glosses (1–5 words each, with case/tense force) for Sanskrit padaccheda.\nSANSKRIT: ${p.text}\nREFERENCE MEANING: ${p.english_ref}`,
            candidates: cands,
            cacheDir: rawCacheDir,
            keys,
            budget,
          });
        } catch (e: any) {
          console.warn(`    [STOP judge gloss ${pid}]: ${e.message}`);
          return null;
        }
      });
      judgeOut.push(...gJudged.filter((x): x is JudgeScores => x !== null));

      artifact.judge_records = judgeOut;
      saveProgress();
    }

    console.log("\n=== RUN COMPLETE ===");
    console.log("Final spend ledger:", JSON.stringify(budget.summary(), null, 2));
    console.log("Saved raw run artifact to:", runCachePath);
  } finally {
    await bridge.close();
  }
}

main().catch((e) => {
  console.error(e);
  process.exit(1);
});
