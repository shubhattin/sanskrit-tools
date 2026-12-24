// Reading a text as words, shared by the Cheda page and Sandhi's split tab: the split (per chunk,
// its best readings) is public; for signed-in readers one AI call then reads the whole text: which
// split is meant, what each word is and means here, prose order and translation.
import { useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import { ScissorsIcon } from 'lucide-react';
import { radioKeys } from './controls';
import { AiBadge } from './ai';
import { useIsSignedIn } from '@/lib/auth-client';
import {
  aiChedaQuery,
  splitQuery,
  type AiChunk,
  type AiWord,
  type ChunkSplit,
  type PadaInfo,
  type Part,
  type Reading
} from '@/lib/vidyut/api';
import { cn } from '@/lib/utils';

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

/** A chunk with the AI's reading placed among its candidates. */
export interface ReadingChunk extends ChunkSplit {
  /** The reading the AI chose; undefined without an AI answer. */
  aiIndex?: number;
  /** That reading is the AI's own split, not one of the grammar's candidates. */
  aiOverride?: boolean;
  /** What the AI says of each word of that reading. */
  aiWords?: (AiWord | undefined)[];
}

const sameWords = (r: Reading, words: string[]) =>
  r.parts.length === words.length && r.parts.every((p, i) => p.text === words[i]);

/** The AI's own split as a reading; words the candidates also have keep their analyses. */
function overrideReading(chunk: ChunkSplit, words: string[]): Reading {
  const seen = new Map(chunk.readings.flatMap((r) => r.parts).map((p) => [p.text, p]));
  return {
    cheda: false,
    label: `AI: ${words.join(' + ')}`,
    parts: words.map(
      (text): Part => seen.get(text) ?? { text, analyses: [], dictionary: false, known: false }
    )
  };
}

/** The picked analysis can come from the same word in another reading: list it here too. */
function withPicked(part: Part, word: AiWord | undefined, chunk: ChunkSplit): Part {
  const key = word?.analysis_key;
  if (!key || part.analyses.some((a) => a.key === key)) return part;
  const found: PadaInfo | undefined = chunk.readings
    .flatMap((r) => r.parts)
    .filter((p) => p.text === part.text)
    .flatMap((p) => p.analyses)
    .find((a) => a.key === key);
  return found ? { ...part, analyses: [found, ...part.analyses] } : part;
}

function withAi(chunk: ChunkSplit, ai: AiChunk | undefined): ReadingChunk {
  if (!ai || ai.chunk !== chunk.chunk) return chunk;
  let readings = chunk.readings;
  let aiIndex = ai.reading_index ?? -1;
  let aiOverride = false;
  if (ai.reading_index == null && ai.override_words?.length) {
    const words = ai.override_words;
    aiIndex = readings.findIndex((r) => sameWords(r, words));
    if (aiIndex < 0) {
      readings = [overrideReading(chunk, words), ...readings];
      aiIndex = 0;
      aiOverride = true;
    }
  }
  const reading = readings[aiIndex];
  if (!reading) return chunk;
  const aligned = ai.words.length === reading.parts.length;
  const aiWords = reading.parts.map((p, i) =>
    aligned ? ai.words[i] : ai.words.find((w) => w.word === p.text)
  );
  const parts = reading.parts.map((p, i) => withPicked(p, aiWords[i], chunk));
  return {
    ...chunk,
    readings: readings.map((r, i) => (i === aiIndex ? { ...r, parts } : r)),
    aiIndex,
    aiOverride,
    aiWords
  };
}

/** `askAi: false` holds the AI back (a text still being typed). */
export function useReading(q: string, askAi = true) {
  const { signedIn, pending: authPending } = useIsSignedIn();
  const split = useQuery({ ...splitQuery(q), enabled: !!q });
  const hasChunks = (split.data?.length ?? 0) > 0;
  const aiQuery = useQuery({
    ...aiChedaQuery(q),
    enabled: !!q && signedIn && hasChunks && askAi
  });
  const ai = signedIn ? aiQuery.data : undefined;
  const chunks = (split.data ?? []).map((c, i) => withAi(c, ai?.chunks[i]));
  // The reader's choice of reading per chunk (by label); default: the AI's, else the first.
  const [chosen, setChosen] = useState<Record<string, string>>({});
  const selected = chunks.map((c, i) => {
    const label = chosen[`${q}\0${i}:${c.chunk}`];
    const mine = label ? c.readings.findIndex((r) => r.label === label) : -1;
    return mine >= 0 ? mine : (c.aiIndex ?? 0);
  });
  return {
    split,
    chunks,
    selected,
    choose: (i: number, label: string) =>
      setChosen((m) => ({ ...m, [`${q}\0${i}:${chunks[i]!.chunk}`]: label })),
    /** The AI's words for chunk `i`; none when the reader switched to another reading. */
    aiWords: (i: number): (AiWord | undefined)[] | undefined =>
      selected[i] === chunks[i]?.aiIndex ? chunks[i]?.aiWords : undefined,
    anvaya: ai?.anvaya,
    translation: ai?.translation,
    note: ai?.note ?? undefined,
    aiPending: signedIn && aiQuery.isFetching,
    aiFailed: signedIn && aiQuery.isError && !aiQuery.isFetching,
    signedIn,
    authPending
  };
}

/** Marks the AI's reading of a chunk. */
export function AiReadingBadge({ chunk }: { chunk: ReadingChunk }) {
  return chunk.aiOverride ? (
    <AiBadge label="AI split" title="None of the grammar’s splits fit, so the AI split it itself" />
  ) : (
    <AiBadge title="AI read the whole text and picked this split" />
  );
}

/** Marks the reading vidyut's statistical segmenter chose. */
export function ChedaBadge() {
  return (
    <span
      title="cheda, vidyut's statistical segmenter (trained on Sanskrit texts), picked this reading"
      className="inline-flex shrink-0 items-center gap-1 rounded-full bg-emerald-500/12 px-2 py-0.5 text-[11px] font-semibold text-emerald-800 ring-1 ring-emerald-500/30 dark:text-emerald-300"
    >
      <ScissorsIcon className="size-3" aria-hidden />
      cheda
    </span>
  );
}

/**
 * One reading as plain text: dictionary words bold, grammar-only forms green, unknowns struck
 * (violet in the reading the AI chose, which it vouches for).
 */
export function ReadingText({ reading, byAi }: { reading: Reading; byAi?: boolean }) {
  return (
    <span className="flex flex-wrap items-baseline gap-x-1.5 font-devanagari">
      {reading.parts.map((p, i) => (
        <span key={i} className="flex items-baseline gap-1.5">
          {i > 0 ? <span className="text-muted-foreground">+</span> : null}
          <span
            className={cn(
              p.dictionary
                ? 'font-semibold text-foreground'
                : p.known
                  ? 'font-semibold text-emerald-700 dark:text-emerald-300'
                  : byAi
                    ? 'font-semibold text-violet-700 dark:text-violet-300'
                    : 'text-muted-foreground line-through decoration-muted-foreground/40'
            )}
          >
            {p.text}
          </span>
        </span>
      ))}
    </span>
  );
}

/** A chunk's readings as a radio group, with cheda's and the AI's marks. */
export function ReadingChoices({
  chunk,
  selected,
  onSelect
}: {
  chunk: ReadingChunk;
  selected: number;
  onSelect: (i: number) => void;
}) {
  return (
    <div
      role="radiogroup"
      aria-label={`Readings of ${chunk.chunk}`}
      onKeyDown={radioKeys}
      className="flex flex-col gap-0.5"
    >
      {chunk.readings.map((r, i) => {
        const on = i === selected;
        return (
          <button
            key={r.label}
            type="button"
            role="radio"
            aria-checked={on}
            tabIndex={on ? 0 : -1}
            onClick={() => onSelect(i)}
            className={cn(
              'flex items-center gap-3 rounded-lg px-2.5 py-1.5 text-left text-base transition-colors focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none',
              on ? 'bg-primary/8 ring-1 ring-primary/25' : 'hover:bg-muted/70'
            )}
          >
            <span
              className={cn(
                'grid size-4 shrink-0 place-items-center rounded-full border',
                on ? 'border-primary bg-primary' : 'border-muted-foreground/40'
              )}
              aria-hidden
            >
              {on ? <span className="size-1.5 rounded-full bg-primary-foreground" /> : null}
            </span>
            <ReadingText reading={r} byAi={i === chunk.aiIndex} />
            <span className="ml-auto flex shrink-0 items-center gap-2">
              {r.cheda ? <ChedaBadge /> : null}
              {i === chunk.aiIndex ? <AiReadingBadge chunk={chunk} /> : null}
            </span>
          </button>
        );
      })}
    </div>
  );
}

/** Legend for the word cards. */
export function Legend({ children }: { children?: React.ReactNode }) {
  const dot = (c: string) => <span className={cn('size-2 rounded-full', c)} aria-hidden />;
  return (
    <p className="flex flex-wrap items-center gap-x-4 gap-y-1 text-xs text-muted-foreground">
      <span className="flex items-center gap-1.5">{dot('bg-emerald-500')} verb</span>
      <span className="flex items-center gap-1.5">{dot('bg-sky-500')} noun / adjective</span>
      <span className="flex items-center gap-1.5">{dot('bg-amber-500')} indeclinable</span>
      {children ?? <span>Click a word for all its analyses, its derivation and its forms.</span>}
    </p>
  );
}
