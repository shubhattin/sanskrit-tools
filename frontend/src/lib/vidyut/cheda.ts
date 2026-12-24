// The Cheda reader's side of the API (docs/api.md § Cheda): vidyut's reading of passages, the AI
// streams over them, and the texts an admin keeps.
import { queryOptions, type QueryClient } from '@tanstack/react-query';
import { ApiError, fetchJson } from '@/lib/api/client';
import type {
  AiEvent,
  AiOutline,
  AiPassage,
  ChangeChedaText,
  ChedaPassage,
  ChedaText,
  ChedaTextSummary,
  GlossLang
} from '@/lib/api/generated/types.gen';
import { FOREVER, post } from './api';

export type {
  AiEvent,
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
  cached_only?: boolean;
}

export const readEvents = (body: AiReadRequest, signal: AbortSignal) =>
  events('/ai/cheda', body, signal);
export const translateEvents = (
  body: { passages: string[]; before?: string[]; lang: GlossLang },
  signal: AbortSignal
) => events('/ai/translate', body, signal);
/** Of passages the AI has read in `lang`. */
export const outlineEvents = (
  body: { passages: string[]; lang: GlossLang; cached_only?: boolean },
  signal: AbortSignal
) => events('/ai/outline', body, signal);

/** What the AI already said of a passage in this session. */
const readingKey = (lang: GlossLang, passage: string) =>
  ['vidyut', 'ai', 'passage', lang, passage] as const;
const translationKey = (lang: GlossLang, passage: string) =>
  ['vidyut', 'ai', 'translation', lang, passage] as const;
const outlineKey = (lang: GlossLang, passage: string) =>
  ['vidyut', 'ai', 'outline', lang, passage] as const;

export const aiMemory = {
  reading: (qc: QueryClient, lang: GlossLang, passage: string) =>
    qc.getQueryData<AiPassage>(readingKey(lang, passage)),
  keepReading: (qc: QueryClient, lang: GlossLang, passage: string, reading: AiPassage) => {
    qc.setQueryDefaults(['vidyut', 'ai'], FOREVER);
    qc.setQueryData(readingKey(lang, passage), reading);
  },
  translation: (qc: QueryClient, lang: GlossLang, passage: string) =>
    qc.getQueryData<string>(translationKey(lang, passage)),
  keepTranslation: (qc: QueryClient, lang: GlossLang, passage: string, text: string) => {
    qc.setQueryDefaults(['vidyut', 'ai'], FOREVER);
    qc.setQueryData(translationKey(lang, passage), text);
  },
  outline: (qc: QueryClient, lang: GlossLang, passage: string) =>
    qc.getQueryData<AiOutline>(outlineKey(lang, passage)),
  keepOutline: (qc: QueryClient, lang: GlossLang, passage: string, outline: AiOutline) => {
    qc.setQueryDefaults(['vidyut', 'ai'], FOREVER);
    qc.setQueryData(outlineKey(lang, passage), outline);
  }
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
