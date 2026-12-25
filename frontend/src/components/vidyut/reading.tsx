// A chunk's possible splits and which one is shown, shared by the Cheda reader and Sandhi's split tab.
import { useMemo, useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import { useIsSignedIn } from '@/lib/auth-client';
import { splitQuery, type ChunkSplit } from '@/lib/vidyut/api';
import { DEFAULT_AI_MODEL, DEFAULT_EFFORT } from '@/lib/vidyut/cheda';
import { type Choices, useChedaPrefs } from '@/lib/vidyut/cheda-store';
import type { Passage } from '@/lib/vidyut/passages';
import { choiceKey, viewChunk, type ChunkView, type ReadingView } from '@/lib/vidyut/reading';
import { cn } from '@/lib/utils';
import { AiDot } from './ai';
import { useAiReading } from './cheda/use-reader';
import { radioKeys } from './controls';

export const CHEDA_SAMPLES = [
  {
    label: 'गीता १.१',
    text: 'धर्मक्षेत्रे कुरुक्षेत्रे समवेता युयुत्सवः।\nमामकाः पाण्डवाश्चैव किमकुर्वत सञ्जय॥'
  },
  {
    label: 'विद्या ददाति विनयम्',
    text: 'विद्या ददाति विनयं विनयाद्याति पात्रताम्।\nपात्रत्वाद्धनमाप्नोति धनाद्धर्मं ततः सुखम्॥'
  },
  { label: 'रामो वनं गच्छति', text: 'रामो वनं गच्छति' }
];

/** A reading's words joined by +: known words plain, unknown stretches struck through. */
function ReadingText({ reading, vouched }: { reading: ReadingView; vouched: boolean }) {
  return (
    <span className="flex flex-wrap items-baseline gap-x-1 font-devanagari text-[13px] leading-snug">
      {reading.parts.map((p, i) => (
        <span key={i} className="flex items-baseline gap-1">
          {i > 0 ? <span className="text-muted-foreground/60">+</span> : null}
          <span
            className={cn(
              !p.known &&
                !vouched &&
                'text-muted-foreground line-through decoration-muted-foreground/40'
            )}
          >
            {p.text}
          </span>
        </span>
      ))}
    </span>
  );
}

/**
 * A chunk's splits as a small radio grid that scrolls after two rows, likeliest first, each with a
 * bar for how likely it is beside the others.
 */
export function SplitChoices({
  view,
  onSelect,
  className
}: {
  view: ChunkView;
  onSelect: (label: string) => void;
  className?: string;
}) {
  return (
    <div
      role="radiogroup"
      aria-label={`Ways to split ${view.chunk}`}
      onKeyDown={radioKeys}
      className={cn(
        'grid max-h-[5.6rem] grid-cols-1 gap-1 overflow-y-auto overscroll-contain p-px min-[26rem]:grid-cols-2',
        className
      )}
    >
      {view.readings.map((r, i) => {
        const on = i === view.selected;
        const ai = i === view.aiIndex;
        return (
          <button
            key={r.label}
            type="button"
            role="radio"
            aria-checked={on}
            tabIndex={on ? 0 : -1}
            onClick={() => onSelect(r.label)}
            className={cn(
              'relative flex min-w-0 items-center justify-between gap-1 overflow-hidden rounded-lg px-2 pt-1 pb-1.5 text-left ring-1 transition-colors focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none',
              on ? 'bg-primary/8 ring-primary/35' : 'ring-border/60 hover:bg-muted/70'
            )}
          >
            <ReadingText reading={r} vouched={ai} />
            {ai ? <AiDot title="The split the AI chose for this text" /> : null}
            <span
              aria-hidden
              title="How likely, beside the others"
              className="absolute inset-x-0 bottom-0 h-0.5 bg-muted"
            >
              <span
                className={cn(
                  'block h-full rounded-r-full transition-[width] duration-500',
                  on ? 'bg-primary' : 'bg-muted-foreground/45'
                )}
                style={{ width: `${Math.max(4, Math.round(r.bar * 100))}%` }}
              />
            </span>
          </button>
        );
      })}
    </div>
  );
}

/** Legend for word colours. */
export function Legend({ children }: { children?: React.ReactNode }) {
  const dot = (c: string) => <span className={cn('size-2 rounded-full', c)} aria-hidden />;
  return (
    <p className="flex flex-wrap items-center gap-x-4 gap-y-1 text-xs text-muted-foreground">
      <span className="flex items-center gap-1.5">{dot('bg-emerald-500')} verb</span>
      <span className="flex items-center gap-1.5">{dot('bg-sky-500')} noun / adjective</span>
      <span className="flex items-center gap-1.5">{dot('bg-amber-500')} indeclinable</span>
      {children}
    </p>
  );
}

/** Sandhi's split tab: a short text split chunk by chunk, with the AI's choice for signed-in
 * readers. `askAi: false` holds the AI back (a text still being typed). */
export function useReading(q: string, askAi = true) {
  const { signedIn, pending: authPending } = useIsSignedIn();
  const { lang } = useChedaPrefs();
  const split = useQuery({ ...splitQuery(q), enabled: !!q });
  const words = split.data?.length ?? 0;
  const passages = useMemo<Passage[]>(
    () => (words ? [{ index: 0, key: q, lines: [], text: q, words }] : []),
    [q, words]
  );
  // Sandhi's split tab has no model or effort picker of its own: keep it on the defaults.
  const ai = useAiReading(passages, lang, DEFAULT_AI_MODEL, DEFAULT_EFFORT, signedIn && askAi);
  const [choices, setChoices] = useState<Choices>({});
  const read = ai.passages[0];
  const chunks = (split.data ?? []).map((c, i): { split: ChunkSplit; view: ChunkView } => ({
    split: c,
    view: viewChunk(c, i, read?.chunks[i], q, choices)
  }));
  return {
    split,
    chunks,
    choose: (chunk: number, label: string) =>
      setChoices((m) => ({ ...m, [choiceKey(q, chunk)]: label })),
    aiPending: ai.reading,
    aiFailed: !!ai.error,
    signedIn,
    authPending
  };
}
