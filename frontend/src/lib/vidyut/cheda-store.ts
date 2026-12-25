// What the Cheda page remembers on this device: the text being read (a reload or a visit to another
// page keeps it; it is never in the address) and how the reader likes to read.
import { useSyncExternalStore } from 'react';
import { z } from 'zod';
import {
  AI_EFFORTS,
  AI_MODELS,
  DEFAULT_AI_MODEL,
  DEFAULT_EFFORT,
  GLOSS_LANGS,
  type AiEffort,
  type AiModel,
  type GlossLang
} from './cheda';

function store<T>(key: string, parse: (raw: unknown) => T) {
  let raw: string | null | undefined;
  let value = parse(undefined);
  /** Set only when localStorage cannot be written. */
  let memory: { value: T } | null = null;
  const listeners = new Set<() => void>();
  const get = (): T => {
    if (memory) return memory.value;
    let now: string | null = null;
    try {
      now = localStorage.getItem(key);
    } catch {
      // Blocked storage: the default.
    }
    if (now !== raw) {
      raw = now;
      try {
        value = parse(now ? JSON.parse(now) : undefined);
      } catch {
        value = parse(undefined);
      }
    }
    return value;
  };
  const set = (next: T) => {
    try {
      localStorage.setItem(key, JSON.stringify(next));
      memory = null;
    } catch {
      memory = { value: next };
    }
    for (const l of listeners) l();
  };
  const subscribe = (l: () => void) => {
    listeners.add(l);
    return () => void listeners.delete(l);
  };
  const initial = parse(undefined);
  return { get, set, subscribe, initial: () => initial };
}

/** The reader's own choices: `passage.chunk` → a split's label, `passage.chunk.word` → an analysis. */
export type Choices = Record<string, string>;

/** Characters of a text, here and in the library. */
export const MAX_TEXT = 100_000;

const openText = z.object({
  text: z.string().refine((t) => t.length <= MAX_TEXT || [...t].length <= MAX_TEXT),
  choices: z.record(z.string(), z.string()).catch({})
});
export type OpenText = z.infer<typeof openText>;

/** The text open on this device; for an admin only until it is saved. */
export const openTextStore = store<OpenText | null>('cheda-text', (raw) => {
  const r = openText.safeParse(raw);
  return r.success && r.data.text.trim() ? r.data : null;
});

export const useOpenText = () =>
  useSyncExternalStore(openTextStore.subscribe, openTextStore.get, openTextStore.initial);

export type WordOrder = 'text' | 'prose';
export type UnderlineStyle = 'color' | 'subtle' | 'off';
export type PadaStyle = 'inline' | 'cards';

/** How the passages look, tab by tab. */
export interface DisplayPrefs {
  /** The line under a word: its class in colour, one quiet line, or none. */
  underline: UnderlineStyle;
  /** The prose order under the text. */
  showAnvaya: boolean;
  /** Pointing at a word lights up what agrees with it. */
  hoverAgree: boolean;
  /** पदच्छेदः: running words, or a card each. */
  padaStyle: PadaStyle;
  /** Meanings under the running words; cards always have them. */
  padaGlosses: boolean;
  /** खण्डान्वयः in a tinted box. */
  outlineBoxed: boolean;
  /** The verse above its खण्डान्वयः. */
  outlineVerse: boolean;
  /** Meanings beside the words of the खण्डान्वयः. */
  outlineGlosses: boolean;
}

interface ChedaPrefs extends DisplayPrefs {
  lang: GlossLang;
  /** Which model reads. */
  model: AiModel;
  /** How long the AI thinks. */
  effort: AiEffort;
  order: WordOrder;
  /** The dictionary last read in a word's panel; the next word opens on it too. */
  dict: string;
}

const prefs = z.object({
  lang: z.enum(GLOSS_LANGS.map((l) => l.id) as [GlossLang, ...GlossLang[]]).catch('en'),
  model: z.enum(AI_MODELS.map((m) => m.id) as [AiModel, ...AiModel[]]).catch(DEFAULT_AI_MODEL),
  effort: z.enum(AI_EFFORTS.map((e) => e.id) as [AiEffort, ...AiEffort[]]).catch(DEFAULT_EFFORT),
  order: z.enum(['text', 'prose']).catch('text'),
  dict: z.string().catch(''),
  underline: z.enum(['color', 'subtle', 'off']).catch('color'),
  showAnvaya: z.boolean().catch(true),
  hoverAgree: z.boolean().catch(true),
  padaStyle: z.enum(['inline', 'cards']).catch('inline'),
  padaGlosses: z.boolean().catch(false),
  outlineBoxed: z.boolean().catch(false),
  outlineVerse: z.boolean().catch(true),
  outlineGlosses: z.boolean().catch(true)
});

export const chedaPrefs = store<ChedaPrefs>('cheda-prefs', (raw) => prefs.parse(raw ?? {}));

export const useChedaPrefs = () =>
  useSyncExternalStore(chedaPrefs.subscribe, chedaPrefs.get, chedaPrefs.initial);

export const setChedaPrefs = (patch: Partial<ChedaPrefs>) =>
  chedaPrefs.set({ ...chedaPrefs.get(), ...patch });
