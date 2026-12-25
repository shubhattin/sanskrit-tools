import type { AgentKind, AgentModelId } from './types';

export type { AgentKind, AgentModelId };

export const AGENT_KINDS = ['general', 'poetry'] as const satisfies readonly AgentKind[];

export const AGENT_KIND_META: Record<
  AgentKind,
  { label: string; description: string; defaultModel: AgentModelId }
> = {
  general: {
    label: 'Dictionary',
    description: 'Look up words, inflections, roots, sūtras and commentaries across all works.',
    defaultModel: 'gpt-6.1-sol'
  },
  poetry: {
    label: 'Poetry & Chandas',
    description:
      'Find metrical words and compounds, swap synonyms in verses, and polish ślokas with verified laghu–guru.',
    defaultModel: 'gpt-6.3-astra'
  }
};

/** A chat's kind as stored or sent; anything else (rows from before kinds) is a dictionary chat. */
export function agentKind(value: unknown): AgentKind {
  return value === 'poetry' ? 'poetry' : 'general';
}

/** What the picker offers, the default first (mirror of `AgentModel::SELECTABLE`). */
export const AGENT_MODELS: Record<AgentModelId, { label: string; hint: string }> = {
  'gpt-6.1-sol': {
    label: 'GPT-6.1 Sol',
    hint: 'Default · careful reasoning, well-sourced answers'
  },
  'gpt-6.3-astra': {
    label: 'GPT-6.3 Astra (High)',
    hint: 'Creative & hard tasks · high reasoning (OpenAI)'
  },
  'gemini-helium': { label: 'Gemini 4 Helium', hint: 'Fast and economical' },
  'gemini-4-neon': { label: 'Gemini 4 Neon', hint: 'Deepest reasoning · costs the most' }
};

export const AGENT_MODEL_IDS = Object.keys(AGENT_MODELS) as AgentModelId[];

/** Every new chat of a kind starts on it: the choice is never remembered across chats. */
export function defaultModelForKind(kind: AgentKind): AgentModelId {
  return AGENT_KIND_META[kind].defaultModel;
}

/** Models older chats and replies may name; no longer offered. */
const RETIRED_MODEL_LABELS: Record<string, string> = {
  'gpt-6-luna': 'GPT-6 Luna',
  'claude-sonnet-5.5': 'Claude Sonnet 5.5'
};

export function isAgentModelId(value: unknown): value is AgentModelId {
  return typeof value === 'string' && Object.hasOwn(AGENT_MODELS, value);
}

/** The model a chat goes on with: its own, else (a retired one) its kind's default. */
export function chatModel(stored: string | undefined, kind: AgentKind): AgentModelId {
  return isAgentModelId(stored) ? stored : defaultModelForKind(kind);
}

/** A readable name for any model a chat or reply names, retired ones included. */
export function modelLabel(id: string): string {
  return isAgentModelId(id) ? AGENT_MODELS[id].label : (RETIRED_MODEL_LABELS[id] ?? id);
}
