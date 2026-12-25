// The Cheda reader's side of the API (docs/api.md § Cheda): vidyut's reading of passages, the AI
// streams over them, and the texts an admin keeps.
import { queryOptions, type QueryClient } from '@tanstack/react-query';
import { ApiError, fetchJson } from '@/lib/api/client';
import type {
  AiEvent,
  AiModel,
  AiOutline,
  AiPassage,
  ChangeChedaText,
  ChedaPassage,
  ChedaText,
  ChedaTextSummary,
  Effort,
  GlossLang
} from '@/lib/api/generated/types.gen';
import { FOREVER, post } from './api';

export type {
  AiEvent,
  AiModel,
  AiOutline,
  AiPassage,
  AnvayaWord,
  ChangeChedaText,
  ChedaChunk,
  ChedaPassage,
  ChedaText,
  ChedaTextSummary,
  GlossLang,
  MeterMatch,
  Misprint,
  OutlineLine,
  OutlineWord
} from '@/lib/api/generated/types.gen';

const BASE = '/api/vidyut';

/** Languages of meanings and translations, each by its own name. */
export const GLOSS_LANGS: { id: GlossLang; label: string; en: string }[] = [
  { id: 'en', label: 'English', en: 'English' },
  { id: 'hi', label: 'हिन्दी', en: 'Hindi' },
  { id: 'bn', label: 'বাংলা', en: 'Bengali' },
  { id: 'mr', label: 'मराठी', en: 'Marathi' },
  { id: 'te', label: 'తెలుగు', en: 'Telugu' },
  { id: 'ta', label: 'தமிழ்', en: 'Tamil' },
  { id: 'gu', label: 'ગુજરાતી', en: 'Gujarati' },
  { id: 'kn', label: 'ಕನ್ನಡ', en: 'Kannada' },
  { id: 'or', label: 'ଓଡ଼ିଆ', en: 'Odia' },
  { id: 'ml', label: 'മലയാളം', en: 'Malayalam' },
  { id: 'pa', label: 'ਪੰਜਾਬੀ', en: 'Punjabi' },
  { id: 'as', label: 'অসমীয়া', en: 'Assamese' },
  { id: 'ne', label: 'नेपाली', en: 'Nepali' }
];

/** How long the AI thinks before it answers. */
export type AiEffort = Effort;

export const DEFAULT_EFFORT: AiEffort = 'low';

export const AI_EFFORTS: { id: AiEffort; label: string; hint: string }[] = [
  { id: 'minimal', label: 'Minimal', hint: 'Fastest, least thinking' },
  { id: 'low', label: 'Low', hint: 'Balanced (default)' },
  { id: 'medium', label: 'Medium', hint: 'Deeper, slower' },
  { id: 'high', label: 'High', hint: 'Deepest, slowest' }
];

/** Which model reads (mirror of `AiModel` in `src/ai/mod.rs`); each has its own answers. */
export const DEFAULT_AI_MODEL: AiModel = 'gpt-6.1-sol';

export const AI_MODELS: { id: AiModel; label: string; hint: string }[] = [
  { id: 'gpt-6.1-sol', label: 'GPT-6.1 Sol', hint: 'Careful, steady readings (default)' },
  { id: 'gemini-helium', label: 'Gemini 4 Helium', hint: 'Fast and economical' },
  { id: 'gemini-4-neon', label: 'Gemini 4 Neon', hint: 'Deepest reasoning, costs the most' }
];

/** vidyut's reading of some passages. */
export function chedaQuery(passages: string[]) {
  return queryOptions({
    queryKey: ['vidyut', 'cheda', passages],
    queryFn: () => post<ChedaPassage[]>('/cheda', { passages }),
    ...FOREVER
  });
}

/* ───────────────────────────── AI streams ───────────────────────────── */

/** Server-sent events of one POST, as they come. */
async function* events(
  path: string,
  body: unknown,
  signal: AbortSignal
): AsyncGenerator<AiEvent, void> {
  const res = await fetch(`${BASE}${path}`, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify(body),
    signal
  });
  if (!res.ok || !res.body) {
    const error = (await res.json().catch(() => null)) as { error?: string } | null;
    throw new ApiError(res.status, error?.error ?? `Request failed (${res.status})`);
  }
  const reader = res.body.pipeThrough(new TextDecoderStream()).getReader();
  let pending = '';
  try {
    for (;;) {
      const { value, done } = await reader.read();
      if (done) return;
      pending += value;
      const frames = pending.split('\n\n');
      pending = frames.pop()!;
      for (const frame of frames)
        if (frame.startsWith('data: ')) yield JSON.parse(frame.slice(6)) as AiEvent;
    }
  } finally {
    // Left early: closes the connection, and the server stops the model.
    void reader.cancel().catch(() => {});
  }
}

export interface AiReadRequest {
  passages: string[];
  before?: string[];
  lang: GlossLang;
  effort?: AiEffort;
  model?: AiModel;
  cached_only?: boolean;
  /** Reads the passages anew, whatever was said of them before (admins). */
  force?: boolean;
}

export const readEvents = (body: AiReadRequest, signal: AbortSignal) =>
  events('/ai/cheda', body, signal);
export const translateEvents = (
  body: {
    passages: string[];
    before?: string[];
    lang: GlossLang;
    effort?: AiEffort;
    model?: AiModel;
  },
  signal: AbortSignal
) => events('/ai/translate', body, signal);
/** Of passages the AI has read in `lang`. */
export const outlineEvents = (
  body: {
    passages: string[];
    lang: GlossLang;
    effort?: AiEffort;
    model?: AiModel;
    cached_only?: boolean;
  },
  signal: AbortSignal
) => events('/ai/outline', body, signal);

/** What an answer of the AI depends on beside the passage. */
export interface AiAsk {
  lang: GlossLang;
  model: AiModel;
  effort: AiEffort;
}

/** What the AI already said of a passage in this session. */
const memoryKey = (
  what: 'passage' | 'translation' | 'outline',
  { lang, model, effort }: AiAsk,
  passage: string
) => ['vidyut', 'ai', what, lang, model, effort, passage] as const;

function keep(qc: QueryClient, key: ReturnType<typeof memoryKey>, value: unknown) {
  qc.setQueryDefaults(['vidyut', 'ai'], FOREVER);
  qc.setQueryData(key, value);
}

export const aiMemory = {
  reading: (qc: QueryClient, ask: AiAsk, passage: string) =>
    qc.getQueryData<AiPassage>(memoryKey('passage', ask, passage)),
  keepReading: (qc: QueryClient, ask: AiAsk, passage: string, reading: AiPassage) =>
    keep(qc, memoryKey('passage', ask, passage), reading),
  translation: (qc: QueryClient, ask: AiAsk, passage: string) =>
    qc.getQueryData<string>(memoryKey('translation', ask, passage)),
  keepTranslation: (qc: QueryClient, ask: AiAsk, passage: string, text: string) =>
    keep(qc, memoryKey('translation', ask, passage), text),
  outline: (qc: QueryClient, ask: AiAsk, passage: string) =>
    qc.getQueryData<AiOutline>(memoryKey('outline', ask, passage)),
  keepOutline: (qc: QueryClient, ask: AiAsk, passage: string, outline: AiOutline) =>
    keep(qc, memoryKey('outline', ask, passage), outline),
  /** An outline speaks of one reading: with a new reading it goes. */
  forgetOutline: (qc: QueryClient, ask: AiAsk, passage: string) =>
    qc.removeQueries({ queryKey: memoryKey('outline', ask, passage), exact: true })
};

/* ───────────────────────────── Saved texts (admins) ───────────────────────────── */

const json = (method: string, body?: unknown): RequestInit => ({
  method,
  headers: { 'content-type': 'application/json' },
  body: body === undefined ? undefined : JSON.stringify(body)
});

export function chedaTextsQuery() {
  return queryOptions({
    queryKey: ['cheda-texts'],
    queryFn: () => fetchJson<ChedaTextSummary[]>(`${BASE}/texts`),
    staleTime: 1000 * 30,
    retry: false
  });
}

export function chedaTextQuery(id: string) {
  return queryOptions({
    queryKey: ['cheda-text', id],
    queryFn: () => fetchJson<ChedaText>(`${BASE}/texts/${encodeURIComponent(id)}`),
    staleTime: 1000 * 60 * 5,
    retry: false
  });
}

export const saveChedaText = (text: string, lang: GlossLang) =>
  fetchJson<ChedaText>(`${BASE}/texts`, json('POST', { text, lang }));

export const changeChedaText = (id: string, change: Partial<ChangeChedaText>) =>
  fetchJson<ChedaText>(`${BASE}/texts/${encodeURIComponent(id)}`, json('PATCH', change));

export const removeChedaText = (id: string) =>
  fetchJson<unknown>(`${BASE}/texts/${encodeURIComponent(id)}`, json('DELETE'));
