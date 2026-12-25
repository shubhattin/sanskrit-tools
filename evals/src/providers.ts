import { createHash } from "crypto";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "fs";
import { resolve } from "path";

export type ProviderId = "gateway" | "openai" | "openrouter";

export interface ModelRates {
  input: number; // USD per 1M tokens
  output: number; // USD per 1M tokens (includes reasoning tokens)
  cache_read: number; // USD per 1M tokens
  cache_write: number; // USD per 1M tokens
}

export interface ModelSpec {
  /** Short unique key used across caches, scores, and reports. */
  key: string;
  label: string;
  /** Default provider for bulk sweeps. */
  provider: ProviderId;
  /** Model ID on Vercel AI Gateway. */
  gatewayId: string;
  /** Model ID on OpenAI Direct (if supported). */
  openaiId?: string;
  /** Model ID on OpenRouter (if supported). */
  openrouterId?: string;
  effort: "none" | "minimal" | "low" | "medium" | "high";
  supportsTemp: boolean;
  rates: ModelRates;
  /** True for our incumbent baseline (`google/gemini-helium` minimal). */
  isBaseline?: boolean;
}

export const MODELS: Record<string, ModelSpec> = {
  "gemini-helium:minimal": {
    key: "gemini-helium:minimal",
    label: "Gemini 4 Helium (minimal)",
    provider: "gateway",
    gatewayId: "google/gemini-helium",
    effort: "minimal",
    supportsTemp: true,
    rates: { input: 1.5, output: 7.5, cache_read: 0.075, cache_write: 1.5 },
    isBaseline: true,
  },
  "gemini-helium:low": {
    key: "gemini-helium:low",
    label: "Gemini 4 Helium (low)",
    provider: "gateway",
    gatewayId: "google/gemini-helium",
    effort: "low",
    supportsTemp: true,
    rates: { input: 1.5, output: 7.5, cache_read: 0.075, cache_write: 1.5 },
  },
  "gemini-4-neon:low": {
    key: "gemini-4-neon:low",
    label: "Gemini 4 Neon (low)",
    provider: "gateway",
    gatewayId: "google/gemini-4-neon",
    effort: "low",
    supportsTemp: true,
    rates: { input: 3.0, output: 15.0, cache_read: 0.15, cache_write: 3.0 },
  },
  "gpt-6-luna:none": {
    key: "gpt-6-luna:none",
    label: "GPT-6 Luna (none)",
    provider: "openai",
    gatewayId: "openai/gpt-6-luna",
    openaiId: "gpt-6-luna",
    openrouterId: "openai/gpt-6-luna",
    effort: "none",
    supportsTemp: true,
    rates: { input: 0.1, output: 0.5, cache_read: 0.01, cache_write: 0.125 },
  },
  "gpt-6-luna:low": {
    key: "gpt-6-luna:low",
    label: "GPT-6 Luna (low)",
    provider: "openai",
    gatewayId: "openai/gpt-6-luna",
    openaiId: "gpt-6-luna",
    openrouterId: "openai/gpt-6-luna",
    effort: "low",
    supportsTemp: false,
    rates: { input: 0.1, output: 0.5, cache_read: 0.01, cache_write: 0.125 },
  },
  "gpt-6.1-sol:low": {
    key: "gpt-6.1-sol:low",
    label: "GPT-6.1 Sol (low)",
    provider: "openai",
    gatewayId: "openai/gpt-6.1-sol",
    openaiId: "gpt-6.1-sol",
    openrouterId: "openai/gpt-6.1-sol",
    effort: "low",
    supportsTemp: false,
    rates: { input: 2.0, output: 10.0, cache_read: 0.1, cache_write: 2.5 },
  },
  "gpt-6.2-sol:low": {
    key: "gpt-6.2-sol:low",
    label: "GPT-6.2 Sol (low)",
    provider: "openai",
    gatewayId: "openai/gpt-6.2-sol",
    openaiId: "gpt-6.2-sol",
    openrouterId: "openai/gpt-6.2-sol",
    effort: "low",
    supportsTemp: false,
    rates: { input: 2.0, output: 10.0, cache_read: 0.1, cache_write: 2.5 },
  },
  "gpt-6.3-astra:low": {
    key: "gpt-6.3-astra:low",
    label: "GPT-6.3 Astra (low)",
    provider: "openai",
    gatewayId: "openai/gpt-6.3-astra",
    openaiId: "gpt-6.3-astra",
    openrouterId: "openai/gpt-6.3-astra",
    effort: "low",
    supportsTemp: false,
    rates: { input: 8.0, output: 40.0, cache_read: 0.4, cache_write: 10.0 },
  },
  "claude-opus-5.5:low": {
    key: "claude-opus-5.5:low",
    label: "Claude Opus 5.5 (low)",
    provider: "openrouter",
    gatewayId: "anthropic/claude-opus-5.5",
    openrouterId: "anthropic/claude-opus-5.5",
    effort: "low",
    supportsTemp: false,
    rates: { input: 4.0, output: 20.0, cache_read: 0.2, cache_write: 5.0 },
  },
  "claude-sonnet-5.5:low": {
    key: "claude-sonnet-5.5:low",
    label: "Claude Sonnet 5.5 (low)",
    provider: "openrouter",
    gatewayId: "anthropic/claude-sonnet-5.5",
    openrouterId: "anthropic/claude-sonnet-5.5",
    effort: "low",
    supportsTemp: false,
    rates: { input: 2.0, output: 10.0, cache_read: 0.1, cache_write: 2.5 },
  },
};

export interface EnvKeys {
  gateway?: string;
  openai?: string;
  openrouter?: string;
}

const REPO_ROOT = resolve(import.meta.dir, "../..");

export function loadEnvKeys(): EnvKeys {
  const vars: Record<string, string> = {};
  for (const [k, v] of Object.entries(process.env)) {
    if (v) vars[k] = v;
  }
  for (const f of [".env", ".env.local"]) {
    const p = resolve(REPO_ROOT, f);
    if (!existsSync(p)) continue;
    for (const line of readFileSync(p, "utf8").split("\n")) {
      const m = line.match(/^\s*([A-Z0-9_]+)\s*=\s*(.*)\s*$/);
      if (m && !vars[m[1]]) {
        vars[m[1]] = m[2].trim().replace(/^["']|["']$/g, "");
      }
    }
  }
  return {
    gateway: vars.AI_GATEWAY_API_KEY,
    openai: vars.OPENAI_API_KEY,
    openrouter: vars.OPENROUTER_API_KEY,
  };
}

export interface UsageMetrics {
  input_tokens: number;
  output_tokens: number;
  visible_output_tokens: number;
  reasoning_tokens: number;
  cached_input_tokens: number;
  cache_write_tokens: number;
  cost_usd: number;
  cost_source: "reported" | "estimated";
}

export interface CompletionResult {
  model_key: string;
  provider: ProviderId;
  provider_model: string;
  effort: string;
  content: string;
  finish_reason: string | null;
  ttft_ms: number | null;
  total_ms: number;
  usage: UsageMetrics;
  cached_on_disk: boolean;
  error?: string;
}

export interface BudgetCaps {
  gateway: number;
  openai: number;
  openrouter: number;
}

export class BudgetGuard {
  private spend: Record<ProviderId, number> = { gateway: 0, openai: 0, openrouter: 0 };
  private calls: Record<ProviderId, number> = { gateway: 0, openai: 0, openrouter: 0 };
  private ledgerPath: string;
  public caps: BudgetCaps;

  constructor(caps: BudgetCaps, ledgerPath: string) {
    this.caps = caps;
    this.ledgerPath = ledgerPath;
    if (existsSync(ledgerPath)) {
      try {
        const saved = JSON.parse(readFileSync(ledgerPath, "utf8"));
        if (saved.spend) this.spend = { ...this.spend, ...saved.spend };
        if (saved.calls) this.calls = { ...this.calls, ...saved.calls };
      } catch {}
    }
  }

  remaining(p: ProviderId): number {
    return Math.max(0, this.caps[p] - this.spend[p]);
  }

  spent(p: ProviderId): number {
    return this.spend[p];
  }

  checkCanSpend(p: ProviderId, estimatedUsd: number): boolean {
    return this.spend[p] + estimatedUsd <= this.caps[p];
  }

  record(p: ProviderId, usd: number): void {
    this.spend[p] += Math.max(0, usd);
    this.calls[p] += 1;
    mkdirSync(resolve(this.ledgerPath, ".."), { recursive: true });
    writeFileSync(
      this.ledgerPath,
      JSON.stringify(
        {
          updated_at: new Date().toISOString(),
          caps: this.caps,
          spend: this.spend,
          calls: this.calls,
        },
        null,
        2
      )
    );
  }

  summary(): Record<ProviderId, { spent: number; cap: number; remaining: number; calls: number }> {
    return {
      gateway: {
        spent: Number(this.spend.gateway.toFixed(5)),
        cap: this.caps.gateway,
        remaining: Number(this.remaining("gateway").toFixed(5)),
        calls: this.calls.gateway,
      },
      openai: {
        spent: Number(this.spend.openai.toFixed(5)),
        cap: this.caps.openai,
        remaining: Number(this.remaining("openai").toFixed(5)),
        calls: this.calls.openai,
      },
      openrouter: {
        spent: Number(this.spend.openrouter.toFixed(5)),
        cap: this.caps.openrouter,
        remaining: Number(this.remaining("openrouter").toFixed(5)),
        calls: this.calls.openrouter,
      },
    };
  }
}

export function estimateCost(rates: ModelRates, u: Omit<UsageMetrics, "cost_usd" | "cost_source">): number {
  const cached = u.cached_input_tokens;
  const written = u.cache_write_tokens;
  const uncached = Math.max(0, u.input_tokens - cached - written);
  return (
    (uncached * rates.input +
      cached * rates.cache_read +
      written * rates.cache_write +
      u.output_tokens * rates.output) /
    1e6
  );
}

function providerEndpoint(provider: ProviderId): string {
  if (provider === "gateway") return "https://ai-gateway.vercel.sh/v1/chat/completions";
  if (provider === "openai") return "https://api.openai.com/v1/chat/completions";
  return "https://openrouter.ai/api/v1/chat/completions";
}

export function providerModelId(spec: ModelSpec, provider: ProviderId): string {
  if (provider === "gateway") return spec.gatewayId;
  if (provider === "openai") {
    if (!spec.openaiId) throw new Error(`${spec.key} has no OpenAI direct model id`);
    return spec.openaiId;
  }
  if (!spec.openrouterId) throw new Error(`${spec.key} has no OpenRouter model id`);
  return spec.openrouterId;
}

function parseUsage(raw: Record<string, any> | null | undefined, rates: ModelRates): UsageMetrics {
  const input_tokens = Number(raw?.prompt_tokens ?? raw?.input_tokens ?? 0);
  const output_tokens = Number(raw?.completion_tokens ?? raw?.output_tokens ?? 0);
  const reasoning_tokens = Number(
    raw?.completion_tokens_details?.reasoning_tokens ??
      raw?.output_tokens_details?.reasoning_tokens ??
      0
  );
  const cached_input_tokens = Number(
    raw?.prompt_tokens_details?.cached_tokens ?? raw?.input_tokens_details?.cached_tokens ?? 0
  );
  const cache_write_tokens = Number(
    raw?.cache_creation_input_tokens ?? raw?.prompt_tokens_details?.cache_write_tokens ?? 0
  );
  const visible_output_tokens = Math.max(0, output_tokens - reasoning_tokens);

  const reported = [raw?.gateway_cost, raw?.cost, raw?.market_cost]
    .map((v) => (typeof v === "number" ? v : typeof v === "string" ? Number(v) : NaN))
    .find((n) => Number.isFinite(n) && n >= 0);

  const base = {
    input_tokens,
    output_tokens,
    visible_output_tokens,
    reasoning_tokens,
    cached_input_tokens,
    cache_write_tokens,
  };
  if (reported !== undefined && reported > 0) {
    return { ...base, cost_usd: reported, cost_source: "reported" };
  }
  return { ...base, cost_usd: estimateCost(rates, base), cost_source: "estimated" };
}

export interface StreamCallParams {
  spec: ModelSpec;
  provider?: ProviderId;
  systemPrompt: string;
  userInput: string;
  maxTokens?: number;
  cacheDir: string;
  cacheTag: string;
  bypassCache?: boolean;
  keys: EnvKeys;
  budget: BudgetGuard;
  estimatedMaxUsd?: number;
}

export async function callStreamingChat(p: StreamCallParams): Promise<CompletionResult> {
  const provider = p.provider ?? p.spec.provider;
  const modelId = providerModelId(p.spec, provider);
  const maxTokens = p.maxTokens ?? 4096;

  const hash = createHash("sha256")
    .update(
      JSON.stringify({
        v: 1,
        provider,
        modelId,
        effort: p.spec.effort,
        temp: p.spec.supportsTemp ? 0 : null,
        maxTokens,
        cacheTag: p.cacheTag,
        systemPrompt: p.systemPrompt,
        userInput: p.userInput,
      })
    )
    .digest("hex")
    .slice(0, 24);
  const cacheFile = resolve(p.cacheDir, `${p.spec.key.replace(/[^a-z0-9._-]/gi, "_")}_${p.cacheTag}_${hash}.json`);

  if (!p.bypassCache && existsSync(cacheFile)) {
    const saved = JSON.parse(readFileSync(cacheFile, "utf8")) as CompletionResult;
    if (!saved.error && saved.content) {
      return { ...saved, cached_on_disk: true };
    }
  }

  const estUsd = p.estimatedMaxUsd ?? 0.03;
  if (!p.budget.checkCanSpend(provider, estUsd)) {
    throw new Error(
      `BUDGET_CAP_REACHED:${provider}: spent=$${p.budget.spent(provider).toFixed(4)} cap=$${p.budget.caps[provider]}`
    );
  }

  const token = p.keys[provider];
  if (!token) throw new Error(`Missing API key for provider ${provider}`);

  const body: Record<string, unknown> = {
    model: modelId,
    stream: true,
    stream_options: { include_usage: true },
    messages: [
      { role: "system", content: p.systemPrompt },
      { role: "user", content: p.userInput },
    ],
  };

  if (provider === "openai") {
    body.max_completion_tokens = maxTokens;
    body.reasoning_effort = p.spec.effort;
    if (p.spec.supportsTemp) body.temperature = 0;
  } else {
    body.max_tokens = maxTokens;
    body.reasoning = { effort: p.spec.effort };
    if (p.spec.supportsTemp) body.temperature = 0;
  }

  let lastErr = "";
  for (let attempt = 0; attempt < 3; attempt++) {
    const t0 = performance.now();
    let ttftMs: number | null = null;
    const chunks: string[] = [];
    let finishReason: string | null = null;
    let rawUsage: Record<string, any> | null = null;
    let streamError: string | null = null;

    try {
      const resp = await fetch(providerEndpoint(provider), {
        method: "POST",
        headers: {
          Authorization: `Bearer ${token}`,
          "Content-Type": "application/json",
          Accept: "text/event-stream",
        },
        body: JSON.stringify(body),
      });

      if (!resp.ok) {
        const errText = (await resp.text()).slice(0, 400);
        lastErr = `HTTP ${resp.status}: ${errText}`;
        if (resp.status === 429 || resp.status >= 500) {
          await Bun.sleep(1000 * (attempt + 1));
          continue;
        }
        break;
      }

      const reader = resp.body!.getReader();
      const dec = new TextDecoder();
      let buf = "";
      while (true) {
        const { done, value } = await reader.read();
        if (done) break;
        buf += dec.decode(value, { stream: true });
        let nl: number;
        while ((nl = buf.indexOf("\n")) !== -1) {
          const line = buf.slice(0, nl).trim();
          buf = buf.slice(nl + 1);
          if (!line.startsWith("data:")) continue;
          const payload = line.slice(5).trim();
          if (payload === "[DONE]") continue;
          let ev: any;
          try {
            ev = JSON.parse(payload);
          } catch {
            continue;
          }
          if (ev.error) {
            streamError = typeof ev.error === "string" ? ev.error : ev.error.message || JSON.stringify(ev.error);
            break;
          }
          if (ev.usage) rawUsage = ev.usage;
          const c0 = ev.choices?.[0];
          if (c0) {
            if (c0.finish_reason) finishReason = c0.finish_reason;
            const txt = c0.delta?.content;
            if (typeof txt === "string" && txt.length > 0) {
              if (ttftMs === null) ttftMs = Math.round(performance.now() - t0);
              chunks.push(txt);
            }
          }
        }
        if (streamError) break;
      }

      if (streamError) {
        lastErr = streamError;
        await Bun.sleep(1000 * (attempt + 1));
        continue;
      }

      const totalMs = Math.round(performance.now() - t0);
      const usage = parseUsage(rawUsage, p.spec.rates);
      p.budget.record(provider, usage.cost_usd);

      const res: CompletionResult = {
        model_key: p.spec.key,
        provider,
        provider_model: modelId,
        effort: p.spec.effort,
        content: chunks.join(""),
        finish_reason: finishReason,
        ttft_ms: ttftMs,
        total_ms: totalMs,
        usage,
        cached_on_disk: false,
      };
      if (!p.bypassCache) {
        mkdirSync(p.cacheDir, { recursive: true });
        writeFileSync(cacheFile, JSON.stringify(res, null, 2));
      }
      return res;
    } catch (e: any) {
      lastErr = String(e?.message || e);
      await Bun.sleep(1000 * (attempt + 1));
    }
  }

  return {
    model_key: p.spec.key,
    provider,
    provider_model: modelId,
    effort: p.spec.effort,
    content: "",
    finish_reason: "error",
    ttft_ms: null,
    total_ms: 0,
    usage: {
      input_tokens: 0,
      output_tokens: 0,
      visible_output_tokens: 0,
      reasoning_tokens: 0,
      cached_input_tokens: 0,
      cache_write_tokens: 0,
      cost_usd: 0,
      cost_source: "estimated",
    },
    cached_on_disk: false,
    error: lastErr,
  };
}

// ---- Multi-turn Tool-Calling Loop (for Dictionary Agent Eval) ------------------------------

export interface AgentTurnTrace {
  step: number;
  tool_calls: { name: string; arguments: Record<string, unknown>; output_chars: number; ok: boolean }[];
  usage: UsageMetrics;
  elapsed_ms: number;
}

export interface AgentRunResult {
  model_key: string;
  provider: ProviderId;
  provider_model: string;
  effort: string;
  final_answer: string;
  steps: AgentTurnTrace[];
  tools_called: string[];
  total_tool_calls: number;
  total_ms: number;
  usage: UsageMetrics;
  cached_on_disk: boolean;
  error?: string;
}

export async function runToolAgentLoop(p: {
  spec: ModelSpec;
  provider?: ProviderId;
  systemPrompt: string;
  tools: { name: string; description: string; parameters: Record<string, unknown> }[];
  question: string;
  execTool: (name: string, args: Record<string, unknown>) => Promise<string>;
  cacheDir: string;
  cacheTag: string;
  keys: EnvKeys;
  budget: BudgetGuard;
  maxSteps?: number;
}): Promise<AgentRunResult> {
  const provider = p.provider ?? p.spec.provider;
  const modelId = providerModelId(p.spec, provider);
  const maxSteps = p.maxSteps ?? 6;

  const hash = createHash("sha256")
    .update(JSON.stringify({ v: 1, provider, modelId, effort: p.spec.effort, cacheTag: p.cacheTag, question: p.question }))
    .digest("hex")
    .slice(0, 24);
  const cacheFile = resolve(p.cacheDir, `agent_${p.spec.key.replace(/[^a-z0-9._-]/gi, "_")}_${p.cacheTag}_${hash}.json`);

  if (existsSync(cacheFile)) {
    const saved = JSON.parse(readFileSync(cacheFile, "utf8")) as AgentRunResult;
    if (!saved.error && saved.final_answer) {
      return { ...saved, cached_on_disk: true };
    }
  }

  const token = p.keys[provider];
  if (!token) throw new Error(`Missing API key for ${provider}`);

  // OpenAI GPT-6 reasoning models require `/v1/responses` for function tool calling across turns.
  if (provider === "openai") {
    return runOpenAiResponsesAgentLoop(p, modelId, token, maxSteps, cacheFile);
  }

  const chatTools = p.tools.map((t) => ({
    type: "function",
    function: {
      name: t.name,
      description: t.description,
      parameters: t.parameters,
    },
  }));

  const messages: any[] = [
    { role: "system", content: p.systemPrompt },
    { role: "user", content: p.question },
  ];

  const steps: AgentTurnTrace[] = [];
  const toolsCalled: string[] = [];
  let totalToolCalls = 0;
  let finalAnswer = "";
  const tStart = performance.now();
  const agg: UsageMetrics = {
    input_tokens: 0,
    output_tokens: 0,
    visible_output_tokens: 0,
    reasoning_tokens: 0,
    cached_input_tokens: 0,
    cache_write_tokens: 0,
    cost_usd: 0,
    cost_source: "reported",
  };
  let anyEstimated = false;
  let errMsg: string | undefined;

  for (let step = 0; step < maxSteps; step++) {
    if (!p.budget.checkCanSpend(provider, 0.04)) {
      errMsg = `BUDGET_CAP_REACHED:${provider}`;
      break;
    }

    const allowTools = step < maxSteps - 1;
    const body: Record<string, unknown> = {
      model: modelId,
      messages,
      tools: chatTools,
      tool_choice: allowTools ? "auto" : "none",
      max_tokens: 4096,
      reasoning: { effort: p.spec.effort },
      ...(p.spec.supportsTemp ? { temperature: 0 } : {}),
    };

    const t0 = performance.now();
    let json: any = null;
    for (let attempt = 0; attempt < 3; attempt++) {
      try {
        const resp = await fetch(providerEndpoint(provider), {
          method: "POST",
          headers: {
            Authorization: `Bearer ${token}`,
            "Content-Type": "application/json",
          },
          body: JSON.stringify(body),
        });
        if (!resp.ok) {
          const txt = (await resp.text()).slice(0, 350);
          errMsg = `HTTP ${resp.status}: ${txt}`;
          if (resp.status === 429 || resp.status >= 500) {
            await Bun.sleep(1000 * (attempt + 1));
            continue;
          }
          break;
        }
        json = await resp.json();
        errMsg = undefined;
        break;
      } catch (e: any) {
        errMsg = String(e?.message || e);
        await Bun.sleep(1000 * (attempt + 1));
      }
    }
    if (!json || errMsg) break;

    const elapsed = Math.round(performance.now() - t0);
    const usage = parseUsage(json.usage, p.spec.rates);
    p.budget.record(provider, usage.cost_usd);
    agg.input_tokens += usage.input_tokens;
    agg.output_tokens += usage.output_tokens;
    agg.visible_output_tokens += usage.visible_output_tokens;
    agg.reasoning_tokens += usage.reasoning_tokens;
    agg.cached_input_tokens += usage.cached_input_tokens;
    agg.cache_write_tokens += usage.cache_write_tokens;
    agg.cost_usd += usage.cost_usd;
    if (usage.cost_source === "estimated") anyEstimated = true;

    const msg = json.choices?.[0]?.message;
    if (!msg) {
      errMsg = "empty message";
      break;
    }
    messages.push(msg);

    const calls: any[] = msg.tool_calls ?? [];
    if (calls.length === 0) {
      finalAnswer = typeof msg.content === "string" ? msg.content : "";
      steps.push({ step, tool_calls: [], usage, elapsed_ms: elapsed });
      break;
    }

    const stepTools: AgentTurnTrace["tool_calls"] = [];
    for (const tc of calls) {
      const name = tc.function?.name ?? "";
      let args: Record<string, unknown> = {};
      try {
        args = JSON.parse(tc.function?.arguments || "{}");
      } catch {}
      toolsCalled.push(name);
      totalToolCalls++;
      let output = "";
      let ok = true;
      try {
        output = await p.execTool(name, args);
      } catch (e: any) {
        ok = false;
        output = JSON.stringify({ error: String(e?.message || e) });
      }
      stepTools.push({ name, arguments: args, output_chars: output.length, ok });
      messages.push({
        role: "tool",
        tool_call_id: tc.id,
        content: output,
      });
    }
    steps.push({ step, tool_calls: stepTools, usage, elapsed_ms: elapsed });
  }

  if (anyEstimated) agg.cost_source = "estimated";
  const res: AgentRunResult = {
    model_key: p.spec.key,
    provider,
    provider_model: modelId,
    effort: p.spec.effort,
    final_answer: finalAnswer,
    steps,
    tools_called: [...new Set(toolsCalled)],
    total_tool_calls: totalToolCalls,
    total_ms: Math.round(performance.now() - tStart),
    usage: agg,
    cached_on_disk: false,
    ...(errMsg ? { error: errMsg } : {}),
  };

  if (!errMsg && finalAnswer) {
    mkdirSync(p.cacheDir, { recursive: true });
    writeFileSync(cacheFile, JSON.stringify(res, null, 2));
  }
  return res;
}

async function runOpenAiResponsesAgentLoop(
  p: {
    spec: ModelSpec;
    systemPrompt: string;
    tools: { name: string; description: string; parameters: Record<string, unknown> }[];
    question: string;
    execTool: (name: string, args: Record<string, unknown>) => Promise<string>;
    cacheDir: string;
    budget: BudgetGuard;
  },
  modelId: string,
  token: string,
  maxSteps: number,
  cacheFile: string
): Promise<AgentRunResult> {
  const respTools = p.tools.map((t) => ({
    type: "function",
    name: t.name,
    description: t.description,
    parameters: t.parameters,
  }));

  const input: any[] = [
    { role: "system", content: p.systemPrompt },
    { role: "user", content: p.question },
  ];

  const steps: AgentTurnTrace[] = [];
  const toolsCalled: string[] = [];
  let totalToolCalls = 0;
  let finalAnswer = "";
  const tStart = performance.now();
  const agg: UsageMetrics = {
    input_tokens: 0,
    output_tokens: 0,
    visible_output_tokens: 0,
    reasoning_tokens: 0,
    cached_input_tokens: 0,
    cache_write_tokens: 0,
    cost_usd: 0,
    cost_source: "estimated",
  };
  let errMsg: string | undefined;

  for (let step = 0; step < maxSteps; step++) {
    if (!p.budget.checkCanSpend("openai", 0.04)) {
      errMsg = "BUDGET_CAP_REACHED:openai";
      break;
    }
    const allowTools = step < maxSteps - 1;
    const body: Record<string, unknown> = {
      model: modelId,
      input,
      tools: respTools,
      tool_choice: allowTools ? "auto" : "none",
      reasoning: { effort: p.spec.effort },
      max_output_tokens: 4096,
      store: false,
    };

    const t0 = performance.now();
    let json: any = null;
    for (let attempt = 0; attempt < 3; attempt++) {
      try {
        const resp = await fetch("https://api.openai.com/v1/responses", {
          method: "POST",
          headers: {
            Authorization: `Bearer ${token}`,
            "Content-Type": "application/json",
          },
          body: JSON.stringify(body),
        });
        if (!resp.ok) {
          const txt = (await resp.text()).slice(0, 350);
          errMsg = `HTTP ${resp.status}: ${txt}`;
          if (resp.status === 429 || resp.status >= 500) {
            await Bun.sleep(1000 * (attempt + 1));
            continue;
          }
          break;
        }
        json = await resp.json();
        errMsg = undefined;
        break;
      } catch (e: any) {
        errMsg = String(e?.message || e);
        await Bun.sleep(1000 * (attempt + 1));
      }
    }
    if (!json || errMsg) break;

    const elapsed = Math.round(performance.now() - t0);
    const usage = parseUsage(json.usage, p.spec.rates);
    p.budget.record("openai", usage.cost_usd);
    agg.input_tokens += usage.input_tokens;
    agg.output_tokens += usage.output_tokens;
    agg.visible_output_tokens += usage.visible_output_tokens;
    agg.reasoning_tokens += usage.reasoning_tokens;
    agg.cached_input_tokens += usage.cached_input_tokens;
    agg.cache_write_tokens += usage.cache_write_tokens;
    agg.cost_usd += usage.cost_usd;

    const outputItems: any[] = json.output ?? [];
    const funcCalls = outputItems.filter((it) => it.type === "function_call");
    if (funcCalls.length === 0) {
      finalAnswer =
        json.output_text ||
        outputItems
          .filter((it) => it.type === "message")
          .flatMap((it) => it.content ?? [])
          .map((c: any) => c.text ?? "")
          .join("");
      steps.push({ step, tool_calls: [], usage, elapsed_ms: elapsed });
      break;
    }

    // Replay all model output items (including reasoning items & function calls) cleanly.
    for (const it of outputItems) {
      input.push(it);
    }

    const stepTools: AgentTurnTrace["tool_calls"] = [];
    for (const fc of funcCalls) {
      const name = fc.name ?? "";
      let args: Record<string, unknown> = {};
      try {
        args = JSON.parse(fc.arguments || "{}");
      } catch {}
      toolsCalled.push(name);
      totalToolCalls++;
      let output = "";
      let ok = true;
      try {
        output = await p.execTool(name, args);
      } catch (e: any) {
        ok = false;
        output = JSON.stringify({ error: String(e?.message || e) });
      }
      stepTools.push({ name, arguments: args, output_chars: output.length, ok });
      input.push({
        type: "function_call_output",
        call_id: fc.call_id,
        output,
      });
    }
    steps.push({ step, tool_calls: stepTools, usage, elapsed_ms: elapsed });
  }

  const res: AgentRunResult = {
    model_key: p.spec.key,
    provider: "openai",
    provider_model: modelId,
    effort: p.spec.effort,
    final_answer: finalAnswer,
    steps,
    tools_called: [...new Set(toolsCalled)],
    total_tool_calls: totalToolCalls,
    total_ms: Math.round(performance.now() - tStart),
    usage: agg,
    cached_on_disk: false,
    ...(errMsg ? { error: errMsg } : {}),
  };

  if (!errMsg && finalAnswer) {
    mkdirSync(p.cacheDir, { recursive: true });
    writeFileSync(cacheFile, JSON.stringify(res, null, 2));
  }
  return res;
}
