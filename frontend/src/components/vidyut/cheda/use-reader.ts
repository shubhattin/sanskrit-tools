// The data behind the Cheda reader. vidyut's reading comes for the whole text, a few passages at a
// time; the AI's follows for signed-in readers: the first passages by themselves, the rest when the
// reader goes on. Both fill in as they arrive.
import { useCallback, useEffect, useMemo, useReducer, useRef, useState } from 'react';
import { useQueries, useQueryClient } from '@tanstack/react-query';
import { ApiError } from '@/lib/api/client';
import type { AiChunk } from '@/lib/vidyut/api';
import {
  aiMemory,
  chedaQuery,
  readEvents,
  translateEvents,
  type AiAsk,
  type AiEffort,
  type AiModel,
  type AiEvent,
  type AnvayaWord,
  type ChedaPassage,
  type GlossLang
} from '@/lib/vidyut/cheda';
import type { Passage } from '@/lib/vidyut/passages';

/** Passages the AI reads without being asked, and per click after that. */
export const AI_STEP = 10;
/** Passages of one stream, and streams side by side: the text fills in from two places at once. */
const STREAM = 5;
const STREAMS = 2;
/** Passages before the ones asked about that go along for the sense. */
const CONTEXT = 4;
/** Earlier answers looked up at once. */
export const CACHED_STEP = 60;

/* ───────────────────────────── vidyut ───────────────────────────── */

/** Passages and words of one request (the server takes 12 and 400). */
const BATCH = { passages: 8, words: 240 };

/** Small first batch: the top of the page is there at once. */
function batches(passages: Passage[]): Passage[][] {
  const out: Passage[][] = [];
  let words = 0;
  for (const p of passages) {
    const last = out.at(-1);
    const room = out.length === 1 ? 3 : BATCH.passages;
    if (last && last.length < room && words + p.words <= BATCH.words) {
      last.push(p);
      words += p.words;
    } else {
      out.push([p]);
      words = p.words;
    }
  }
  return out;
}

/** vidyut's reading of every passage, in order, two batches at a time. */
export function useSplits(passages: Passage[]) {
  const parts = useMemo(() => batches(passages), [passages]);
  const [reach, setReach] = useState(2);
  const results = useQueries({
    queries: parts.map((b, i) => ({
      ...chedaQuery(b.map((p) => p.text)),
      enabled: i < reach
    }))
  });
  const settled = results.findIndex((r) => r.isPending);
  const next = Math.min(parts.length, (settled < 0 ? parts.length : settled) + 2);
  if (next > reach) setReach(next);
  const byPassage = new Map<number, ChedaPassage>();
  parts.forEach((b, i) => {
    b.forEach((p, k) => {
      const read = results[i]?.data?.[k];
      if (read) byPassage.set(p.index, read);
    });
  });
  const failed = results.find((r) => r.isError);
  return {
    byPassage,
    done: settled < 0,
    error: failed?.error ?? null,
    retry: () => results.filter((r) => r.isError).forEach((r) => void r.refetch())
  };
}

/* ───────────────────────────── The AI ───────────────────────────── */

export interface PassageAi {
  chunks: (AiChunk | null | undefined)[];
  anvaya?: AnvayaWord[];
  /** `partial`: it stopped before the end. */
  status: 'reading' | 'done' | 'partial';
  /** While it is read again: the reading it had, which comes back if the new one fails. */
  was?: PassageAi;
}

interface AiState {
  passages: Record<number, PassageAi>;
  translations: Record<number, string>;
  /** Passages now being translated. */
  translating: number[];
  reading: boolean;
  error: string | null;
}

const EMPTY: AiState = {
  passages: {},
  translations: {},
  translating: [],
  reading: false,
  error: null
};

type Action =
  | { do: 'reset'; state: Partial<AiState> }
  | { do: 'start'; passages: number[] }
  | { do: 'chunk'; passage: number; index: number; chunk: AiChunk }
  | { do: 'passage'; passage: number; ai: PassageAi }
  | { do: 'stop'; error?: string }
  | { do: 'translate'; passages: number[] }
  | { do: 'translated'; passage: number; text: string }
  | { do: 'translate-stop'; passages: number[]; error?: string }
  | { do: 'clear-error' };

/** These passages are now being read. */
function begin(all: AiState['passages'], list: number[]): AiState['passages'] {
  const passages = { ...all };
  for (const p of list) {
    const old = all[p];
    passages[p] = { chunks: [], status: 'reading', was: old?.status === 'done' ? old : undefined };
  }
  return passages;
}

/** Nothing is read any more: what was still being read stays as far as it came, or as it was. */
function end(all: AiState['passages']): AiState['passages'] {
  const passages: AiState['passages'] = {};
  for (const [k, p] of Object.entries(all)) {
    if (p.status !== 'reading') passages[Number(k)] = p;
    else if (p.was) passages[Number(k)] = p.was;
    else if (p.chunks.some(Boolean)) passages[Number(k)] = { ...p, status: 'partial' };
  }
  return passages;
}

function reduce(s: AiState, a: Action): AiState {
  switch (a.do) {
    case 'reset':
      return { ...EMPTY, ...a.state };
    case 'start':
      return {
        ...s,
        passages: begin(s.passages, a.passages),
        reading: true,
        error: null
      };
    case 'chunk': {
      const old = s.passages[a.passage];
      const chunks = [...(old?.chunks ?? [])];
      chunks[a.index] = a.chunk;
      return {
        ...s,
        passages: { ...s.passages, [a.passage]: { ...old, chunks, status: 'reading' } }
      };
    }
    case 'passage': {
      const was = s.passages[a.passage]?.was;
      const ai = a.ai.status === 'partial' && was ? was : a.ai;
      return { ...s, passages: { ...s.passages, [a.passage]: ai } };
    }
    case 'stop':
      return { ...s, passages: end(s.passages), reading: false, error: a.error ?? null };
    case 'translate':
      return { ...s, translating: [...s.translating, ...a.passages], error: null };
    case 'translated':
      return {
        ...s,
        translations: { ...s.translations, [a.passage]: a.text },
        translating: s.translating.filter((p) => p !== a.passage)
      };
    case 'translate-stop':
      return {
        ...s,
        translating: s.translating.filter((p) => !a.passages.includes(p)),
        error: a.error ?? s.error
      };
    case 'clear-error':
      return s.error ? { ...s, error: null } : s;
  }
}

export const isAbort = (e: unknown) => e instanceof DOMException && e.name === 'AbortError';
export const messageOf = (e: unknown) =>
  e instanceof ApiError ? e.message : 'The AI could not be reached';

/**
 * The AI's reading of the passages in `lang` by `model`, thought over as long as `effort` says. With
 * `enabled`, the first [`AI_STEP`] are read and whatever was read before is fetched; `read` goes on
 * from there.
 */
export function useAiReading(
  passages: Passage[],
  lang: GlossLang,
  model: AiModel,
  effort: AiEffort,
  enabled: boolean
) {
  const qc = useQueryClient();
  const ask = useMemo<AiAsk>(() => ({ lang, model, effort }), [lang, model, effort]);
  const [state, dispatch] = useReducer(reduce, EMPTY);
  /** Ends every stream of this text, language, model and effort. */
  const session = useRef<AbortController | null>(null);
  /** The reading now running (Stop ends it alone). */
  const run = useRef<AbortController | null>(null);

  const texts = useCallback(
    (from: number, list: number[]) => ({
      passages: list.map((p) => passages[p]!.text),
      before: passages.slice(Math.max(0, from - CONTEXT), from).map((p) => p.text)
    }),
    [passages]
  );

  /** Takes in one event of a stream over `list`; returns an error it reports. */
  const take = useCallback(
    (e: AiEvent, list: number[]): string | undefined => {
      if (e.type === 'chunk') {
        dispatch({ do: 'chunk', passage: list[e.passage]!, index: e.index, chunk: e.chunk });
      } else if (e.type === 'passage') {
        const p = list[e.passage]!;
        dispatch({
          do: 'passage',
          passage: p,
          ai: { ...e.reading, status: e.whole ? 'done' : 'partial' }
        });
        if (e.whole) aiMemory.keepReading(qc, ask, passages[p]!.text, e.reading);
      } else if (e.type === 'translation') {
        const p = list[e.passage]!;
        dispatch({ do: 'translated', passage: p, text: e.text });
        aiMemory.keepTranslation(qc, ask, passages[p]!.text, e.text);
      } else if (e.type === 'error') return e.message;
      return undefined;
    },
    [qc, ask, passages]
  );

  /** Reads these passages in order, each stream with the text before it for context; `force` asks
   * anew for what was read before. Resolves to whether all of them were read whole. */
  const read = useCallback(
    async (list: number[], within: AbortController, force?: true): Promise<boolean> => {
      const mine = new AbortController();
      const stop = () => mine.abort();
      within.signal.addEventListener('abort', stop);
      run.current = mine;
      const steps: number[][] = [];
      for (let i = 0; i < list.length; i += STREAM) steps.push(list.slice(i, i + STREAM));
      let error: string | undefined;
      const open = new Set(list);
      const work = async () => {
        for (let step = steps.shift(); step && !error; step = steps.shift()) {
          dispatch({ do: 'start', passages: step });
          const body = { ...texts(step[0]!, step), ...ask, force };
          try {
            for await (const e of readEvents(body, mine.signal)) {
              error = take(e, step) ?? error;
              if (e.type === 'passage' && e.whole) open.delete(step[e.passage]!);
            }
          } catch (e) {
            if (mine.signal.aborted || isAbort(e)) return;
            error = messageOf(e);
          }
        }
      };
      await Promise.all(Array.from({ length: STREAMS }, work));
      within.signal.removeEventListener('abort', stop);
      if (run.current === mine) run.current = null;
      // A new text, language, model or effort has started its own.
      if (within.signal.aborted) return false;
      dispatch({ do: 'stop', error });
      return !open.size;
    },
    [texts, take, ask]
  );

  /** Fetches what the AI said of these passages earlier. */
  const recall = useCallback(
    async (list: number[], signal: AbortSignal) => {
      try {
        for (let i = 0; i < list.length; i += CACHED_STEP) {
          const step = list.slice(i, i + CACHED_STEP);
          const body = { passages: step.map((p) => passages[p]!.text), ...ask, cached_only: true };
          for await (const e of readEvents(body, signal)) take(e, step);
        }
      } catch {
        // Nothing lost: they can still be read.
      }
    },
    [passages, ask, take]
  );

  useEffect(() => {
    if (!enabled || !passages.length) {
      dispatch({ do: 'reset', state: {} });
      return;
    }
    const controller = new AbortController();
    session.current = controller;
    const known: Record<number, PassageAi> = {};
    const translations: Record<number, string> = {};
    for (const p of passages) {
      const r = aiMemory.reading(qc, ask, p.text);
      if (r) known[p.index] = { ...r, status: 'done' };
      const t = aiMemory.translation(qc, ask, p.text);
      if (t) translations[p.index] = t;
    }
    dispatch({ do: 'reset', state: { passages: known, translations } });
    const open = passages.map((p) => p.index).filter((p) => !known[p]);
    // After a tick: a mount that is undone at once (React's strict mode) asks nothing.
    const start = setTimeout(() => {
      const first = open.filter((p) => p < AI_STEP);
      const rest = open.filter((p) => p >= AI_STEP);
      if (first.length) void read(first, controller);
      if (rest.length) void recall(rest, controller.signal);
    });
    return () => {
      clearTimeout(start);
      controller.abort();
    };
  }, [enabled, passages, ask, qc, read, recall]);

  const translate = useCallback(
    async (list: number[]) => {
      const within = session.current;
      if (!within || !list.length) return;
      dispatch({ do: 'translate', passages: list });
      let error: string | undefined;
      const open = new Set(list);
      try {
        for (let i = 0; i < list.length && !error; i += AI_STEP) {
          const step = list.slice(i, i + AI_STEP);
          for await (const e of translateEvents(
            { ...texts(step[0]!, step), ...ask },
            within.signal
          )) {
            error = take(e, step) ?? error;
            if (e.type === 'translation') open.delete(step[e.passage]!);
          }
        }
        // Said out loud: what stays untranslated without an error is asked for again at once.
        if (open.size) error ??= 'The AI did not translate every passage';
      } catch (e) {
        if (!isAbort(e)) error = messageOf(e);
      }
      if (!within.signal.aborted) dispatch({ do: 'translate-stop', passages: list, error });
    },
    [texts, take, ask]
  );

  /** One passage, by the button beside it; the same function for as long as the text is. */
  const translateOne = useCallback((p: number) => void translate([p]), [translate]);

  /** Reads one passage anew (admins), unless a reading runs; resolves to whether it was read. The
   * same function for as long as the text is. */
  const rereadOne = useCallback(
    async (p: number) => {
      const within = session.current;
      if (!within || run.current) return false;
      return read([p], within, true);
    },
    [read]
  );

  return {
    ...state,
    /** Reads these passages now; nothing while another reading runs. */
    read: (list: number[]) => {
      if (session.current && !state.reading && list.length) void read(list, session.current);
    },
    stop: () => {
      run.current?.abort();
    },
    translate: (list: number[]) => void translate(list),
    translateOne,
    rereadOne,
    clearError: () => dispatch({ do: 'clear-error' })
  };
}

export type AiReading = ReturnType<typeof useAiReading>;
