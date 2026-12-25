import type { AgentModelId } from './types';

export type { AgentModelId };

/** What the picker offers, the default first (mirror of `AgentModel::SELECTABLE`). */
export const AGENT_MODELS: Record<AgentModelId, { label: string; hint: string }> = {
  'gpt-6.1-sol': {
    label: 'GPT-6.1 Sol',
    hint: 'Default · careful reasoning, well-sourced answers'
  },
  'gemini-helium': { label: 'Gemini 4 Helium', hint: 'Fast and economical' },
  'gemini-4-neon': { label: 'Gemini 4 Neon', hint: 'Deepest reasoning · costs the most' }
};

export const AGENT_MODEL_IDS = Object.keys(AGENT_MODELS) as AgentModelId[];

/** Every new chat starts on it: the choice is never remembered across chats. */
export const DEFAULT_AGENT_MODEL: AgentModelId = 'gpt-6.1-sol';

/** Models older chats and replies may name; no longer offered. */
const RETIRED_MODEL_LABELS: Record<string, string> = {
  'gpt-6-luna': 'GPT-6 Luna',
  'claude-sonnet-5.5': 'Claude Sonnet 5.5'
};

export function isAgentModelId(value: unknown): value is AgentModelId {
  return typeof value === 'string' && Object.hasOwn(AGENT_MODELS, value);
}

/** The model a chat goes on with: its own, else (a retired one) the default. */
export function chatModel(stored: string | undefined): AgentModelId {
  return isAgentModelId(stored) ? stored : DEFAULT_AGENT_MODEL;
}

/** A readable name for any model a chat or reply names, retired ones included. */
export function modelLabel(id: string): string {
  return isAgentModelId(id) ? AGENT_MODELS[id].label : (RETIRED_MODEL_LABELS[id] ?? id);
}
