import { existsSync } from "fs";
import { resolve } from "path";

const REPO_ROOT = resolve(import.meta.dir, "../..");

export interface BridgeOfferedReading {
  letter: string;
  likelihood: number;
  cheda: boolean;
  words: string[];
}

export interface BridgePadaInfo {
  kind: "subanta" | "avyaya" | "tinanta";
  lemma: string;
  dhatu: string | null;
  krt: string | null;
  linga: string | null;
  vibhakti: string | null;
  vacana: string | null;
  purusha: string | null;
  lakara: string | null;
  prayoga: string | null;
  key: string;
}

export interface BridgePart {
  text: string;
  known: boolean;
  dictionary: boolean;
  analyses: BridgePadaInfo[];
}

export interface BridgeReading {
  parts: BridgePart[];
  label: string;
  cheda: boolean;
  likelihood: number;
}

export interface BridgeChedaChunk {
  index: number;
  chunk: string;
  readings: BridgeReading[];
  offered: BridgeOfferedReading[];
}

export interface BridgeBuildChedaResult {
  system_prompt: string;
  user_input: string;
  max_readings: number;
  min_likelihood: number;
  passages: {
    index: number;
    text: string;
    chunks: BridgeChedaChunk[];
  }[];
}

export interface BridgeScoreReadingResult {
  layer1: {
    total_nonempty_lines: number;
    parsed_chunk_lines: number;
    unparsed_lines: string[];
    has_anvaya: boolean;
    chunk_line_dupes: number;
    missing_chunks: number;
    wrong_field_count_chunks: number;
    out_of_range_reading_chunks: number;
    out_of_range_analysis_words: number;
    question_missing_word_chunks: number;
    empty_gloss_words: number;
    resolve_dropped_chunks: number;
    silent_fallback_words: number;
    custom_split_chunks: number;
    stated_tag_words: number;
  };
  layer2: {
    chunks: (null | {
      chunk_index: number;
      chunk: string;
      mode: "listed" | "custom" | "dropped";
      reading_index: number | null;
      reading_letter: string | null;
      words: {
        word: string | null;
        pick_kind: "listed" | "stated" | "none" | "missing_field";
        listed_index?: number;
        matched_lemma?: string | null;
        matched_tag?: string | null;
        stated_stem?: string;
        stated_tag?: string;
        fallback_used: boolean;
        gloss: string;
      }[];
    })[];
    anvaya_raw: [string, boolean][];
  };
  layer3: {
    complete: boolean;
    anvaya_aligned_count: number;
    anvaya_total_words: number;
    chunks: (null | {
      chunk: string;
      words: {
        word: string;
        analysis_key: string | null;
        lemma: string | null;
        tag: string | null;
        gloss: string;
      }[];
    })[];
    passage: unknown;
  };
}

export interface BridgeBuildOutlineResult {
  system_prompt: string;
  user_input: string;
  passages: {
    index: number;
    text: string;
    word_count: number;
    numbered_words: { index: number; text: string; key: string; gloss: string }[];
    check: string[];
    written: string[];
  }[];
}

export interface BridgeScoreOutlineResult {
  layer1: {
    total_nonempty_lines: number;
    accepted_lines: number;
    rejected_lines: number;
    depth_clamps: number;
    attempted_misprints: number;
    accepted_misprints: number;
    attempted_hyphenations: number;
    kept_hyphenations: number;
    dropped_hyphenations: number;
  };
  layer3: {
    usable: boolean;
    total_words: number;
    placed_words: number;
    coverage: number;
    outline: {
      lines: { depth: number; words: { text: string; at: [number, number][] }[] }[];
      misprints: { written: string; right: string }[];
    };
  };
}

export interface BridgeAgentInitResult {
  system_prompt: string;
  tools: {
    type: "function";
    name: string;
    description: string;
    parameters: Record<string, unknown>;
  }[];
}

/**
 * Persistent stdio JSONL client around `target/debug/eval-bridge` (or release).
 * Loads vidyut kosha + Postgres once per session; subsequent ops take 1–5 ms.
 */
export class EvalBridge {
  private proc: Bun.Subprocess<"pipe", "pipe", "inherit">;
  private reader: ReadableStreamDefaultReader<Uint8Array>;
  private decoder = new TextDecoder();
  private buffer = "";
  private nextId = 1;
  private queue: Promise<unknown> = Promise.resolve();

  private constructor(proc: Bun.Subprocess<"pipe", "pipe", "inherit">) {
    this.proc = proc;
    this.reader = proc.stdout.getReader();
  }

  static async start(): Promise<EvalBridge> {
    const releaseBin = resolve(REPO_ROOT, "target/release/eval-bridge");
    const debugBin = resolve(REPO_ROOT, "target/debug/eval-bridge");
    const bin = existsSync(releaseBin) ? releaseBin : debugBin;
    if (!existsSync(bin)) {
      throw new Error(
        `eval-bridge binary not found at ${debugBin}. Run: cargo build --bin eval-bridge`
      );
    }
    const proc = Bun.spawn([bin], {
      cwd: REPO_ROOT,
      stdin: "pipe",
      stdout: "pipe",
      stderr: "inherit",
    });
    const bridge = new EvalBridge(proc);
    await bridge.call("ping", {});
    return bridge;
  }

  async call<T = unknown>(op: string, params: Record<string, unknown> = {}): Promise<T> {
    const run = async (): Promise<T> => {
      const id = this.nextId++;
      const line = JSON.stringify({ id, op, params }) + "\n";
      this.proc.stdin.write(line);
      await this.proc.stdin.flush();

      while (true) {
        const nl = this.buffer.indexOf("\n");
        if (nl !== -1) {
          const raw = this.buffer.slice(0, nl).trim();
          this.buffer = this.buffer.slice(nl + 1);
          if (!raw) continue;
          const resp = JSON.parse(raw) as { id: number; ok: boolean; result?: T; error?: string };
          if (!resp.ok) {
            throw new Error(`eval-bridge ${op} failed: ${resp.error}`);
          }
          return resp.result as T;
        }
        const chunk = await this.reader.read();
        if (chunk.done) {
          throw new Error(`eval-bridge exited unexpectedly during ${op}`);
        }
        this.buffer += this.decoder.decode(chunk.value, { stream: true });
      }
    };

    const next = this.queue.then(run, run);
    this.queue = next.catch(() => {});
    return next;
  }

  buildCheda(params: {
    passages: string[];
    lang?: string;
    max_readings?: number;
    min_likelihood?: number;
  }): Promise<BridgeBuildChedaResult> {
    return this.call("build-cheda", params);
  }

  scoreReading(params: {
    chunks: { chunk: string; readings: BridgeReading[] }[];
    raw_output: string;
    max_readings?: number;
    min_likelihood?: number;
  }): Promise<BridgeScoreReadingResult> {
    return this.call("score-reading", params);
  }

  buildOutline(params: {
    passages: { text: string; reading: unknown }[];
  }): Promise<BridgeBuildOutlineResult> {
    return this.call("build-outline", params);
  }

  scoreOutline(params: {
    reading: unknown;
    written: string[];
    raw_output: string;
  }): Promise<BridgeScoreOutlineResult> {
    return this.call("score-outline", params);
  }

  buildTranslate(params: {
    passages: string[];
    lang?: string;
  }): Promise<{ system_prompt: string; user_input: string }> {
    return this.call("build-translate", params);
  }

  scoreTranslate(params: {
    raw_output: string;
    passage_count: number;
  }): Promise<{
    parsed: Record<string, string>;
    unparsed_lines: string[];
    missing_passages: number[];
    complete: boolean;
  }> {
    return this.call("score-translate", params);
  }

  agentInit(): Promise<BridgeAgentInitResult> {
    return this.call("agent-init", {});
  }

  agentExec(name: string, args: Record<string, unknown>): Promise<{ output: string }> {
    return this.call("agent-exec", { name, arguments: args });
  }

  prakriyaJoin(words: string[]): Promise<{ forms: string[] }> {
    return this.call("prakriya-join", { words });
  }

  koshaAnalyze(words: string[]): Promise<{
    analyses: Record<
      string,
      { lemma: string; key: string; tag: string | null; dhatu: string | null; krt: string | null }[]
    >;
  }> {
    return this.call("kosha-analyze", { words });
  }

  iastToDeva(words: string[]): Promise<{ texts: string[] }> {
    return this.call("iast-to-deva", { words });
  }

  canonKeys(words: string[]): Promise<{ keys: string[] }> {
    return this.call("canon-keys", { words });
  }

  async close(): Promise<void> {
    try {
      this.proc.stdin.end();
    } catch {}
    await this.proc.exited;
  }
}
