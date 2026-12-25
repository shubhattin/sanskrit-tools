// The खण्डान्वयः of the passages the AI has read. Opening its tab fetches the ones made before, which
// costs nothing; new ones are made only when asked for.
import { useCallback, useEffect, useMemo, useReducer, useRef } from 'react';
import { useQueryClient } from '@tanstack/react-query';
import {
  aiMemory,
  outlineEvents,
  type AiAsk,
  type AiEffort,
  type AiModel,
  type AiOutline,
  type GlossLang
} from '@/lib/vidyut/cheda';
import type { Passage } from '@/lib/vidyut/passages';
import { CACHED_STEP, isAbort, messageOf } from './use-reader';

/** Passages of one stream, and streams side by side: small ones, so that the first comes soon. */
const STREAM = 3;
const STREAMS = 3;

export interface PassageOutline extends AiOutline {
  /** False while it is being written. */
  whole: boolean;
}

interface State {
  of: Record<number, PassageOutline>;
  /** Passages now being laid out. */
  asking: number[];
  error: string | null;
  /** Per-passage error for inline peeks, so one failed passage never blames another. */
  errors: Record<number, string>;
}

const EMPTY: State = { of: {}, asking: [], error: null, errors: {} };

type Action =
  | { do: 'reset'; of: State['of'] }
  | { do: 'ask'; passages: number[] }
  | { do: 'take'; passage: number; outline: PassageOutline }
  | { do: 'end'; passages: number[]; error?: string }
  | { do: 'forget'; passage: number };

function reduce(s: State, a: Action): State {
  switch (a.do) {
    case 'reset':
      return { ...EMPTY, of: a.of };
    case 'ask': {
      const errors = { ...s.errors };
      for (const p of a.passages) delete errors[p];
      return { ...s, asking: [...s.asking, ...a.passages], error: null, errors };
    }
    case 'take': {
      const errors = a.outline.whole && s.errors[a.passage] ? { ...s.errors } : s.errors;
      if (a.outline.whole) delete errors[a.passage];
      return {
        ...s,
        of: { ...s.of, [a.passage]: a.outline },
        asking: a.outline.whole ? s.asking.filter((p) => p !== a.passage) : s.asking,
        errors
      };
    }
    case 'end': {
      // Half an outline says the wrong thing about the verse: it goes.
      const of = { ...s.of };
      const errors = { ...s.errors };
      for (const p of a.passages) {
        if (!of[p]?.whole) {
          delete of[p];
          if (a.error) errors[p] = a.error;
        }
      }
      return {
        of,
        asking: s.asking.filter((p) => !a.passages.includes(p)),
        error: a.error ?? s.error,
        errors
      };
    }
    case 'forget': {
      const of = { ...s.of };
      const errors = { ...s.errors };
      delete of[a.passage];
      delete errors[a.passage];
      return { ...s, of, errors };
    }
  }
}

/** `readable`: the passages the AI has read; `look`: the tab is open, fetch the ones made before. */
export function useOutlines(
  passages: Passage[],
  lang: GlossLang,
  model: AiModel,
  effort: AiEffort,
  readable: number[],
  look: boolean
) {
  const qc = useQueryClient();
  const ask = useMemo<AiAsk>(() => ({ lang, model, effort }), [lang, model, effort]);
  const [state, dispatch] = useReducer(reduce, EMPTY);
  /** Ends every stream of this text, language, model and effort. */
  const session = useRef<AbortController | null>(null);
  /** The ones being made (Stop ends them alone). */
  const runs = useRef(new Set<AbortController>());
  /** Passages already looked up. */
  const looked = useRef(new Set<number>());

  useEffect(() => {
    const controller = new AbortController();
    session.current = controller;
    looked.current = new Set();
    const of: State['of'] = {};
    for (const p of passages) {
      const o = aiMemory.outline(qc, ask, p.text);
      if (o) of[p.index] = { ...o, whole: true };
    }
    dispatch({ do: 'reset', of });
    return () => controller.abort();
  }, [passages, ask, qc]);

  /** Streams the outlines of a few passages; returns what went wrong, if anything. */
  const stream = useCallback(
    async (list: number[], cachedOnly: boolean, signal: AbortSignal) => {
      const body = {
        passages: list.map((p) => passages[p]!.text),
        ...ask,
        cached_only: cachedOnly
      };
      let error: string | undefined;
      const open = new Set(list);
      for await (const e of outlineEvents(body, signal)) {
        if (e.type === 'outline') {
          const p = list[e.passage]!;
          dispatch({ do: 'take', passage: p, outline: { ...e.outline, whole: e.done } });
          if (e.done) {
            open.delete(p);
            aiMemory.keepOutline(qc, ask, passages[p]!.text, e.outline);
          }
        } else if (e.type === 'error') error = e.message;
      }
      return error ?? (open.size ? 'The AI did not finish every passage' : undefined);
    },
    [passages, ask, qc]
  );

  const open = look ? readable.filter((p) => !state.of[p]?.whole).join() : '';
  useEffect(() => {
    if (!open) return;
    // After a moment: passages read one after another are looked up together.
    const start = setTimeout(async () => {
      const list = open
        .split(',')
        .map(Number)
        .filter((p) => !looked.current.has(p));
      for (const p of list) looked.current.add(p);
      try {
        for (let i = 0; i < list.length; i += CACHED_STEP)
          await stream(list.slice(i, i + CACHED_STEP), true, session.current!.signal);
      } catch {
        // Nothing lost: they can still be made.
      }
    }, 400);
    return () => clearTimeout(start);
  }, [open, stream]);

  const make = useCallback(
    async (list: number[]) => {
      const within = session.current;
      if (!within || !list.length) return;
      const mine = new AbortController();
      const stop = () => mine.abort();
      within.signal.addEventListener('abort', stop);
      runs.current.add(mine);
      dispatch({ do: 'ask', passages: list });
      const steps: number[][] = [];
      for (let i = 0; i < list.length; i += STREAM) steps.push(list.slice(i, i + STREAM));
      let error: string | undefined;
      const work = async () => {
        for (let step = steps.shift(); step && !error; step = steps.shift()) {
          try {
            error = (await stream(step, false, mine.signal)) ?? error;
          } catch (e) {
            if (mine.signal.aborted || isAbort(e)) return;
            error = messageOf(e);
          }
        }
      };
      await Promise.all(Array.from({ length: STREAMS }, work));
      within.signal.removeEventListener('abort', stop);
      runs.current.delete(mine);
      // A new text, language, model or effort has started its own.
      if (!within.signal.aborted) dispatch({ do: 'end', passages: list, error });
    },
    [stream]
  );

  /** Drops the outline of a passage that was read anew: it was made of the words as read before. */
  const forget = useCallback(
    (p: number) => {
      aiMemory.forgetOutline(qc, ask, passages[p]!.text);
      looked.current.delete(p);
      dispatch({ do: 'forget', passage: p });
    },
    [qc, ask, passages]
  );

  return {
    ...state,
    forget,
    make: (list: number[]) => void make(list.filter((p) => !state.asking.includes(p))),
    /** One passage, by the button under it; the same function for as long as the text is. */
    makeOne: useCallback((p: number) => void make([p]), [make]),
    stop: () => {
      for (const r of runs.current) r.abort();
    }
  };
}

export type Outlines = ReturnType<typeof useOutlines>;
