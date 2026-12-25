import { createHash } from "crypto";
import {
  type BudgetGuard,
  type EnvKeys,
  MODELS,
  type ProviderId,
  callStreamingChat,
} from "./providers";

export interface JudgeCandidate {
  model_key: string;
  text: string;
}

export interface JudgeScores {
  item_id: string;
  task_kind: "translation" | "outline" | "gloss";
  /** Anonymized scores per model_key from Judge A and Judge B (1.0 - 5.0). */
  judge_a: Record<string, number>;
  judge_b: Record<string, number>;
  mean: Record<string, number>;
  notes_a?: string;
  notes_b?: string;
}

const JUDGE_PROMPT = `You are a strict, impartial Sanskrit scholar grading anonymized candidate outputs (labeled M1, M2, ...) on a 1–5 scale (decimals like 4.5 allowed).

Scoring rubric:
- 5.0: Completely accurate to Sanskrit grammar, compounds, tense/mood, and case relations; natural in the target language; zero errors.
- 4.0: Accurate meaning and grammar with only minor stylistic stiffness or a tiny nuance slip.
- 3.0: Broadly right gist, but misses an important grammatical detail (case, tense, compound sense, or dependency attachment).
- 2.0: Major grammatical error, wrong subject/object, mistranslated key compound, or wrong target script.
- 1.0: Garbled, mostly wrong, missing, or unfaithful.

Return ONLY valid JSON with this exact shape and no markdown fences:
{"scores":{"M1":4.5,"M2":3.0},"note":"1 short sentence noting the main differentiator"}`;

/** Deterministic Fisher-Yates shuffle seeded by item_id + judgeTag to eliminate position bias. */
function deterministicOrder<T>(items: T[], seed: string): T[] {
  const arr = [...items];
  const digest = createHash("sha256").update(seed).digest();
  for (let i = arr.length - 1; i > 0; i--) {
    const j = digest[i % digest.length] % (i + 1);
    [arr[i], arr[j]] = [arr[j], arr[i]];
  }
  return arr;
}

function parseJudgeJson(raw: string): { scores: Record<string, number>; note?: string } | null {
  const cleaned = raw
    .trim()
    .replace(/^```json\s*/i, "")
    .replace(/^```\s*/i, "")
    .replace(/\s*```$/, "")
    .trim();
  try {
    const obj = JSON.parse(cleaned);
    if (obj && typeof obj.scores === "object" && obj.scores !== null) {
      return obj;
    }
  } catch {
    const m = cleaned.match(/\{[\s\S]*\}/);
    if (m) {
      try {
        const obj = JSON.parse(m[0]);
        if (obj && typeof obj.scores === "object") return obj;
      } catch {}
    }
  }
  return null;
}

async function runSingleJudge(params: {
  judgeKey: string;
  judgeProvider: ProviderId;
  itemId: string;
  taskKind: "translation" | "outline" | "gloss";
  contextBlock: string;
  candidates: JudgeCandidate[];
  cacheDir: string;
  keys: EnvKeys;
  budget: BudgetGuard;
}): Promise<{ scores: Record<string, number>; note?: string }> {
  const spec = MODELS[params.judgeKey];
  const shuffled = deterministicOrder(params.candidates, `${params.itemId}|${params.judgeKey}`);
  const aliasToModel = new Map<string, string>();
  const candLines = shuffled.map((c, idx) => {
    const alias = `M${idx + 1}`;
    aliasToModel.set(alias, c.model_key);
    return `[${alias}]\n${c.text.trim() || "(empty)"}`;
  });

  const userInput = `${params.contextBlock}\n\nCANDIDATES:\n${candLines.join("\n\n")}`;
  const res = await callStreamingChat({
    spec,
    provider: params.judgeProvider,
    systemPrompt: JUDGE_PROMPT,
    userInput,
    maxTokens: 1024,
    cacheDir: params.cacheDir,
    cacheTag: `judge_${params.taskKind}_${params.itemId}`,
    keys: params.keys,
    budget: params.budget,
    estimatedMaxUsd: 0.04,
  });

  const parsed = parseJudgeJson(res.content);
  const out: Record<string, number> = {};
  if (parsed) {
    for (const [alias, score] of Object.entries(parsed.scores)) {
      const mk = aliasToModel.get(alias);
      const num = Number(score);
      if (mk && Number.isFinite(num) && num >= 1 && num <= 5) {
        out[mk] = num;
      }
    }
  }
  return { scores: out, note: parsed?.note };
}

/**
 * Runs 2 independent cross-family judges (OpenAI `gpt-6.2-sol` + Google `gemini-helium`)
 * in parallel on blinded, shuffled candidates.
 */
export async function judgeItemDualFamily(params: {
  itemId: string;
  taskKind: "translation" | "outline" | "gloss";
  contextBlock: string;
  candidates: JudgeCandidate[];
  cacheDir: string;
  keys: EnvKeys;
  budget: BudgetGuard;
}): Promise<JudgeScores> {
  const runSafe = async (judgeKey: string, judgeProvider: ProviderId) => {
    try {
      return await runSingleJudge({ ...params, judgeKey, judgeProvider });
    } catch {
      return { scores: {} as Record<string, number>, note: undefined };
    }
  };
  const [a, b] = await Promise.all([
    runSafe("gpt-6.2-sol:low", "openai"),
    runSafe("gemini-helium:low", "gateway"),
  ]);

  const mean: Record<string, number> = {};
  for (const c of params.candidates) {
    const sa = a.scores[c.model_key];
    const sb = b.scores[c.model_key];
    if (sa !== undefined && sb !== undefined) mean[c.model_key] = Number(((sa + sb) / 2).toFixed(3));
    else if (sa !== undefined) mean[c.model_key] = sa;
    else if (sb !== undefined) mean[c.model_key] = sb;
  }

  return {
    item_id: params.itemId,
    task_kind: params.taskKind,
    judge_a: a.scores,
    judge_b: b.scores,
    mean,
    notes_a: a.note,
    notes_b: b.note,
  };
}
