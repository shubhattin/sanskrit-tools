import type {
  BridgeChedaChunk,
  BridgeScoreOutlineResult,
  BridgeScoreReadingResult,
  EvalBridge,
} from "./bridge";
import type { AgentTask, EvalPassage, GoldChunk, GoldWord, OutlineTask, TranslationTask } from "./build-dataset";
import type { AgentRunResult } from "./providers";

export interface ReadingPassageScore {
  passage_id: string;
  stratum: EvalPassage["stratum"];
  model_key: string;
  // Layer 1 (raw format contract BEFORE silent server repairs)
  layer1_clean: boolean;
  server_complete: boolean;
  silent_masking: boolean;
  unparsed_lines: number;
  missing_chunks: number;
  wrong_field_count_chunks: number;
  out_of_range_reading_chunks: number;
  out_of_range_analysis_words: number;
  question_missing_word_chunks: number;
  empty_gloss_words: number;
  resolve_dropped_chunks: number;
  silent_fallback_words: number;
  needless_question_overrides: number;
  total_question_overrides: number;
  // Split accuracy (strict whole-compound vs split-tolerant)
  chunks_total: number;
  chunks_contested: number;
  split_strict_correct: number;
  split_tolerant_correct: number;
  split_contested_strict_correct: number;
  split_contested_tolerant_correct: number;
  // Baseline vidyut A/0 on exact same chunks
  baseline_split_strict_correct: number;
  baseline_split_tolerant_correct: number;
  baseline_split_contested_strict_correct: number;
  // Error attribution on split misses
  split_miss_candidate_absent: number;
  split_miss_model_wrong: number;
  // Morph tag accuracy (on words where split matches whole or split)
  words_total: number;
  words_contested: number;
  tag_correct: number;
  tag_contested_correct: number;
  baseline_tag_correct: number;
  baseline_tag_contested_correct: number;
  tag_miss_candidate_absent: number;
  tag_miss_model_wrong: number;
  // Compound-specific score
  compound_chunks_total: number;
  compound_kept_whole_correct: number;
  // Anvaya alignment
  anvaya_aligned_ratio: number;
}

/** Normalize a Sanskrit word before canonicalizing (handles avagraha ऽ→अ and स/एष visarga drop). */
function normSurface(w: string): string {
  let s = w.trim();
  if (s.startsWith("ऽ")) s = "अ" + s.slice(1);
  if (s === "स") s = "सः";
  if (s === "एष") s = "एषः";
  return s;
}

/** Normalize a Sanskrit word key using eval-bridge's exact canon_key(deva_key()). */
async function canonMap(bridge: EvalBridge, words: string[]): Promise<Map<string, string>> {
  const uniq = [...new Set(words.filter(Boolean))];
  if (uniq.length === 0) return new Map();
  const normed = uniq.map(normSurface);
  const { keys } = await bridge.canonKeys(normed);
  const m = new Map<string, string>();
  for (let i = 0; i < uniq.length; i++) m.set(uniq[i], keys[i]);
  return m;
}

function wordsMatch(a: string[], b: string[], cmap: Map<string, string>): boolean {
  if (a.length !== b.length) return false;
  for (let i = 0; i < a.length; i++) {
    const ka = cmap.get(a[i]) ?? a[i];
    const kb = cmap.get(b[i]) ?? b[i];
    if (ka !== kb) return false;
  }
  return true;
}

function tagMatches(predTag: string | null | undefined, gold: GoldWord): boolean {
  if (!predTag) return false;
  if (gold.tag === "cpd") return true; // DCS compound non-final stems have no vibhakti
  const norm = (t: string) => t.trim().toLowerCase().replace(/\s+/g, " ");
  const p = norm(predTag);
  if (p === norm(gold.tag)) return true;
  if (gold.alt_tags?.some((alt) => norm(alt) === p)) return true;
  return false;
}

function extractAnalysisShortTag(a: {
  kind: string;
  linga: string | null;
  vibhakti: string | null;
  vacana: string | null;
  lakara: string | null;
  purusha: string | null;
  prayoga: string | null;
}): string {
  if (a.kind === "avyaya") return "ind";
  const vac: Record<string, string> = { eka: "sg", dvi: "du", bahu: "pl" };
  if (a.kind === "subanta") {
    const lin: Record<string, string> = { pum: "m", stri: "f", napumsaka: "n" };
    const vib: Record<string, string> = {
      prathama: "1",
      dvitiya: "2",
      trtiya: "3",
      caturthi: "4",
      panchami: "5",
      sasthi: "6",
      saptami: "7",
      sambodhana: "voc",
    };
    return `${lin[a.linga ?? ""] ?? ""}${vib[a.vibhakti ?? ""] ?? ""}${vac[a.vacana ?? ""] ?? ""}`;
  }
  if (a.kind === "tinanta") {
    const pur: Record<string, string> = { prathama: "3", madhyama: "2", uttama: "1" };
    const voice = a.prayoga === "karmani" || a.prayoga === "bhave" ? ` ${a.prayoga}` : "";
    return `${a.lakara ?? ""} ${pur[a.purusha ?? ""] ?? ""}${vac[a.vacana ?? ""] ?? ""}${voice}`;
  }
  return "";
}

export async function scoreReadingPassage(params: {
  bridge: EvalBridge;
  passage: EvalPassage;
  chedaChunks: BridgeChedaChunk[];
  rawOutput: string;
  modelKey: string;
  maxReadings?: number;
  minLikelihood?: number;
}): Promise<{ score: ReadingPassageScore; bridgeResult: BridgeScoreReadingResult }> {
  const { bridge, passage, chedaChunks, rawOutput, modelKey, maxReadings, minLikelihood } = params;
  const br = await bridge.scoreReading({
    chunks: chedaChunks.map((c) => ({ chunk: c.chunk, readings: c.readings })),
    raw_output: rawOutput,
    max_readings: maxReadings,
    min_likelihood: minLikelihood,
  });

  // Collect all words to canonicalize in one fast RPC call.
  const allWords: string[] = [];
  for (const gc of passage.chunks) {
    for (const w of gc.words_whole) allWords.push(w.word);
    for (const w of gc.words_split) allWords.push(w.word);
  }
  for (const bc of chedaChunks) {
    for (const o of bc.offered) for (const w of o.words) allWords.push(w);
  }
  for (const l3 of br.layer3.chunks) {
    if (l3) for (const w of l3.words) allWords.push(w.word);
  }
  const cmap = await canonMap(bridge, allWords);

  let chunksContested = 0;
  let splitStrictCorrect = 0;
  let splitTolerantCorrect = 0;
  let splitContestedStrictCorrect = 0;
  let splitContestedTolerantCorrect = 0;
  let baselineSplitStrictCorrect = 0;
  let baselineSplitTolerantCorrect = 0;
  let baselineSplitContestedStrictCorrect = 0;
  let splitMissCandidateAbsent = 0;
  let splitMissModelWrong = 0;

  let wordsTotal = 0;
  let wordsContested = 0;
  let tagCorrect = 0;
  let tagContestedCorrect = 0;
  let baselineTagCorrect = 0;
  let baselineTagContestedCorrect = 0;
  let tagMissCandidateAbsent = 0;
  let tagMissModelWrong = 0;

  let compoundChunksTotal = 0;
  let compoundKeptWholeCorrect = 0;
  let needlessQuestionOverrides = 0;
  let totalQuestionOverrides = 0;

  for (let i = 0; i < passage.chunks.length; i++) {
    const gc: GoldChunk = passage.chunks[i];
    const bc: BridgeChedaChunk = chedaChunks[i];
    const l2 = br.layer2.chunks[i];
    const l3 = br.layer3.chunks[i];

    const goldWholeWords = gc.words_whole.map((w) => w.word);
    const goldSplitWords = gc.words_split.map((w) => w.word);
    const offeredLists = bc.offered.map((o) => o.words);
    const top1Words = offeredLists[0] ?? [];

    const goldWholeInOffered = offeredLists.some((ow) => wordsMatch(ow, goldWholeWords, cmap));
    const goldAnyInOffered =
      goldWholeInOffered || offeredLists.some((ow) => wordsMatch(ow, goldSplitWords, cmap));

    const baseStrictOk = wordsMatch(top1Words, goldWholeWords, cmap);
    const baseTolOk = baseStrictOk || wordsMatch(top1Words, goldSplitWords, cmap);

    // A chunk is contested if >1 reading was offered OR vidyut top-1 doesn't match gold whole.
    const isContestedChunk = offeredLists.length > 1 || !baseStrictOk;
    if (isContestedChunk) chunksContested++;
    if (baseStrictOk) baselineSplitStrictCorrect++;
    if (baseTolOk) baselineSplitTolerantCorrect++;
    if (isContestedChunk && baseStrictOk) baselineSplitContestedStrictCorrect++;

    if (l2?.mode === "custom") {
      totalQuestionOverrides++;
      if (goldWholeInOffered) needlessQuestionOverrides++;
    }

    const predWords = l3 ? l3.words.map((w) => w.word) : [];
    const strictOk = l3 !== null && wordsMatch(predWords, goldWholeWords, cmap);
    const tolOk = strictOk || (l3 !== null && wordsMatch(predWords, goldSplitWords, cmap));

    if (strictOk) splitStrictCorrect++;
    if (tolOk) splitTolerantCorrect++;
    if (isContestedChunk && strictOk) splitContestedStrictCorrect++;
    if (isContestedChunk && tolOk) splitContestedTolerantCorrect++;

    if (!strictOk) {
      if (goldWholeInOffered) splitMissModelWrong++;
      else splitMissCandidateAbsent++;
    }

    if (gc.is_compound) {
      compoundChunksTotal++;
      if (strictOk) compoundKeptWholeCorrect++;
    }

    // Word-level morph tag scoring (on gold_whole words)
    const top1Parts = bc.readings[0]?.parts ?? [];
    for (let wi = 0; wi < gc.words_whole.length; wi++) {
      const gw = gc.words_whole[wi];
      wordsTotal++;

      // Find all offered analyses for this word across offered readings
      const matchingParts = bc.readings
        .slice(0, bc.offered.length)
        .flatMap((r) => r.parts)
        .filter((pt) => (cmap.get(pt.text) ?? pt.text) === (cmap.get(gw.word) ?? gw.word));
      const offeredTags = [
        ...new Set(matchingParts.flatMap((pt) => pt.analyses.map(extractAnalysisShortTag))),
      ];
      const goldTagInOffered = offeredTags.some((t) => tagMatches(t, gw));

      // vidyut A/0 tag baseline
      const basePart =
        baseStrictOk && top1Parts[wi] ? top1Parts[wi] : null;
      const baseTag = basePart?.analyses[0] ? extractAnalysisShortTag(basePart.analyses[0]) : null;
      const baseTagOk = baseStrictOk && tagMatches(baseTag, gw);

      const isContestedWord = isContestedChunk || offeredTags.length !== 1 || !baseTagOk;
      if (isContestedWord) wordsContested++;
      if (baseTagOk) baselineTagCorrect++;
      if (isContestedWord && baseTagOk) baselineTagContestedCorrect++;

      // Predicted word tag: match exact word if strict split ok, OR last head word if split-tolerant!
      let predTag: string | null = null;
      if (strictOk && l3?.words[wi]) {
        predTag = l3.words[wi].tag;
      } else if (tolOk && gc.is_compound && gc.words_whole.length === 1 && l3 && l3.words.length > 0) {
        // Compound split by model: check head (final member) tag!
        predTag = l3.words[l3.words.length - 1].tag;
      }
      const predTagOk = tagMatches(predTag, gw);
      if (predTagOk) tagCorrect++;
      if (isContestedWord && predTagOk) tagContestedCorrect++;

      if (!predTagOk) {
        if (goldTagInOffered && goldAnyInOffered) tagMissModelWrong++;
        else tagMissCandidateAbsent++;
      }
    }
  }

  const l1 = br.layer1;
  const layer1Clean =
    l1.unparsed_lines.length === 0 &&
    l1.missing_chunks === 0 &&
    l1.wrong_field_count_chunks === 0 &&
    l1.out_of_range_reading_chunks === 0 &&
    l1.out_of_range_analysis_words === 0 &&
    l1.question_missing_word_chunks === 0 &&
    l1.empty_gloss_words === 0 &&
    l1.resolve_dropped_chunks === 0 &&
    l1.has_anvaya;

  const silentMasking =
    br.layer3.complete &&
    (l1.wrong_field_count_chunks > 0 ||
      l1.out_of_range_analysis_words > 0 ||
      l1.empty_gloss_words > 0 ||
      l1.silent_fallback_words > 0);

  const anvayaRatio =
    br.layer3.anvaya_total_words > 0
      ? br.layer3.anvaya_aligned_count / br.layer3.anvaya_total_words
      : 0;

  return {
    bridgeResult: br,
    score: {
      passage_id: passage.id,
      stratum: passage.stratum,
      model_key: modelKey,
      layer1_clean: layer1Clean,
      server_complete: br.layer3.complete,
      silent_masking: silentMasking,
      unparsed_lines: l1.unparsed_lines.length,
      missing_chunks: l1.missing_chunks,
      wrong_field_count_chunks: l1.wrong_field_count_chunks,
      out_of_range_reading_chunks: l1.out_of_range_reading_chunks,
      out_of_range_analysis_words: l1.out_of_range_analysis_words,
      question_missing_word_chunks: l1.question_missing_word_chunks,
      empty_gloss_words: l1.empty_gloss_words,
      resolve_dropped_chunks: l1.resolve_dropped_chunks,
      silent_fallback_words: l1.silent_fallback_words,
      needless_question_overrides: needlessQuestionOverrides,
      total_question_overrides: totalQuestionOverrides,
      chunks_total: passage.chunks.length,
      chunks_contested: chunksContested,
      split_strict_correct: splitStrictCorrect,
      split_tolerant_correct: splitTolerantCorrect,
      split_contested_strict_correct: splitContestedStrictCorrect,
      split_contested_tolerant_correct: splitContestedTolerantCorrect,
      baseline_split_strict_correct: baselineSplitStrictCorrect,
      baseline_split_tolerant_correct: baselineSplitTolerantCorrect,
      baseline_split_contested_strict_correct: baselineSplitContestedStrictCorrect,
      split_miss_candidate_absent: splitMissCandidateAbsent,
      split_miss_model_wrong: splitMissModelWrong,
      words_total: wordsTotal,
      words_contested: wordsContested,
      tag_correct: tagCorrect,
      tag_contested_correct: tagContestedCorrect,
      baseline_tag_correct: baselineTagCorrect,
      baseline_tag_contested_correct: baselineTagContestedCorrect,
      tag_miss_candidate_absent: tagMissCandidateAbsent,
      tag_miss_model_wrong: tagMissModelWrong,
      compound_chunks_total: compoundChunksTotal,
      compound_kept_whole_correct: compoundKeptWholeCorrect,
      anvaya_aligned_ratio: anvayaRatio,
    },
  };
}

// ---- Outline Scorer ------------------------------------------------------------------------

export interface OutlineTaskScore {
  task_id: string;
  passage_id: string;
  stratum: EvalPassage["stratum"];
  model_key: string;
  usable: boolean;
  coverage: number;
  total_words: number;
  placed_words: number;
  rejected_lines: number;
  depth_clamps: number;
  attempted_hyphenations: number;
  kept_hyphenations: number;
  dropped_hyphenations: number;
  has_planted_misprint: boolean;
  misprint_tp: number;
  misprint_fp: number;
  misprint_fn: number;
}

export async function scoreOutlineTask(params: {
  bridge: EvalBridge;
  task: OutlineTask;
  written: string[];
  rawOutput: string;
  modelKey: string;
}): Promise<{ score: OutlineTaskScore; bridgeResult: BridgeScoreOutlineResult }> {
  const { bridge, task, written, rawOutput, modelKey } = params;
  const br = await bridge.scoreOutline({
    reading: task.reading,
    written,
    raw_output: rawOutput,
  });

  const pred = br.layer3.outline.misprints;
  const exp = task.expected_misprints;
  let tp = 0;
  let fp = 0;
  const matchedExp = new Set<number>();

  // Canonicalize misprint strings for fair nasal comparison
  const allM = [...pred.flatMap((m) => [m.written, m.right]), ...exp.flatMap((m) => [m.written, m.right])];
  const cmap = await canonMap(bridge, allM);
  const eq = (a: string, b: string) => (cmap.get(a) ?? a) === (cmap.get(b) ?? b);

  for (const pm of pred) {
    const idx = exp.findIndex((em, ei) => !matchedExp.has(ei) && eq(pm.written, em.written) && eq(pm.right, em.right));
    if (idx !== -1) {
      tp++;
      matchedExp.add(idx);
    } else {
      fp++;
    }
  }
  const fn = exp.length - matchedExp.size;

  return {
    bridgeResult: br,
    score: {
      task_id: task.id,
      passage_id: task.passage_id,
      stratum: task.stratum,
      model_key: modelKey,
      usable: br.layer3.usable,
      coverage: br.layer3.coverage,
      total_words: br.layer3.total_words,
      placed_words: br.layer3.placed_words,
      rejected_lines: br.layer1.rejected_lines,
      depth_clamps: br.layer1.depth_clamps,
      attempted_hyphenations: br.layer1.attempted_hyphenations,
      kept_hyphenations: br.layer1.kept_hyphenations,
      dropped_hyphenations: br.layer1.dropped_hyphenations,
      has_planted_misprint: task.has_planted_misprint,
      misprint_tp: tp,
      misprint_fp: fp,
      misprint_fn: fn,
    },
  };
}

// ---- Translation Scorer --------------------------------------------------------------------

export interface TranslationTaskScore {
  task_id: string;
  passage_id: string;
  stratum: EvalPassage["stratum"];
  lang: TranslationTask["lang"];
  model_key: string;
  parsed_ok: boolean;
  script_ok: boolean;
  translation: string;
  unparsed_lines: number;
}

export async function scoreTranslationTask(params: {
  bridge: EvalBridge;
  task: TranslationTask;
  rawOutput: string;
  modelKey: string;
}): Promise<TranslationTaskScore> {
  const br = await params.bridge.scoreTranslate({
    raw_output: params.rawOutput,
    passage_count: 1,
  });
  const text = br.parsed["0"] ?? "";
  let scriptOk = false;
  if (text.length >= 6) {
    if (params.task.lang === "en") scriptOk = /[A-Za-z]{4,}/.test(text);
    else if (params.task.lang === "hi") scriptOk = /[\u0900-\u097F]{4,}/.test(text);
    else if (params.task.lang === "kn") scriptOk = /[\u0C80-\u0CFF]{4,}/.test(text);
  }
  return {
    task_id: params.task.id,
    passage_id: params.task.passage_id,
    stratum: params.task.stratum,
    lang: params.task.lang,
    model_key: params.modelKey,
    parsed_ok: br.complete && text.length > 0,
    script_ok: scriptOk,
    translation: text,
    unparsed_lines: br.unparsed_lines.length,
  };
}

// ---- Agent Deterministic Scorer ------------------------------------------------------------

export interface AgentTaskScore {
  task_id: string;
  category: AgentTask["category"];
  model_key: string;
  answered: boolean;
  used_expected_tool: boolean;
  tools_called: string[];
  total_tool_calls: number;
  facts_matched: number;
  facts_total: number;
  all_facts_pass: boolean;
  missing_facts: string[];
}

export function scoreAgentTask(task: AgentTask, run: AgentRunResult): AgentTaskScore {
  const text = run.final_answer || "";
  const usedExpected = task.expected_tools.some((t) => run.tools_called.includes(t));
  let matched = 0;
  const missing: string[] = [];
  for (const grp of task.required_fact_groups) {
    const ok = grp.patterns.every((pat) => new RegExp(pat, "i").test(text));
    if (ok) matched++;
    else missing.push(grp.label);
  }
  return {
    task_id: task.id,
    category: task.category,
    model_key: run.model_key,
    answered: text.trim().length > 20 && !run.error,
    used_expected_tool: usedExpected,
    tools_called: run.tools_called,
    total_tool_calls: run.total_tool_calls,
    facts_matched: matched,
    facts_total: task.required_fact_groups.length,
    all_facts_pass: matched === task.required_fact_groups.length && usedExpected,
    missing_facts: missing,
  };
}
