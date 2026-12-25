// One passage on the page, in one of four layouts: the text as written, its words one by one (in
// the text's order or in prose order), broken down from the main idea, or a table. Under the text as
// written, the other three open passage by passage. Pointing at a word lights up what agrees with it.
import { memo, useMemo, useState } from 'react';
import { Link } from '@tanstack/react-router';
import { AudioLinesIcon, LanguagesIcon } from 'lucide-react';
import { GrammarTerm } from '@/components/grammar/term-info';
import { Button } from '@/components/ui/button';
import type { ChedaPassage, MeterMatch } from '@/lib/vidyut/cheda';
import type { Choices, DisplayPrefs, WordOrder } from '@/lib/vidyut/cheda-store';
import type { Passage, Token } from '@/lib/vidyut/passages';
import {
  proseOrder,
  related,
  viewChunk,
  type ChunkView,
  type ProseWord,
  type Relation
} from '@/lib/vidyut/reading';
import { cn } from '@/lib/utils';
import { atOf, isMarked, opens, pointing, relationOf } from './highlight';
import { Supplied, Translation, Underline } from './marks';
import { Outline } from './outline';
import { PadaView } from './pada-view';
import { PeekPanel, PeekStrip } from './peek';
import type { PassageOutline } from './use-outlines';
import type { PassageAi } from './use-reader';
import { TableRows } from './word-table';

export type View = 'text' | 'padas' | 'outline' | 'table';

/** A layout opened under one passage of the text as written. */
export type Peek = Exclude<View, 'text'>;

/** Where on the page a word was opened: the same word can stand in a verse and in what is open
 * under it, and its panel stands by the one clicked. */
export type Surface = View | 'prose';

/** A word on the page: passage, chunk, and which word of the chunk. */
export interface Place {
  passage: number;
  chunk: number;
  word: number;
  surface: Surface;
}

export interface PassageProps {
  passage: Passage;
  split?: ChedaPassage;
  ai?: PassageAi;
  choices: Choices;
  view: View;
  order: WordOrder;
  display: DisplayPrefs;
  /** The word whose panel is open, when it is in this passage. */
  open?: Place;
  onOpen: (at: Place) => void;
  /** Its translation: undefined when not asked for. */
  translation?: string;
  translating: boolean;
  /** Asks for it; absent when signed out. */
  onTranslate?: (passage: number) => void;
  /** Its खण्डान्वयः, once made. */
  outline?: PassageOutline;
  outlining: boolean;
  /** Asks for it; absent until the AI has read the passage. */
  onOutline?: (passage: number) => void;
  /** Why the last breakdown asked for here did not come. */
  outlineError?: string;
  /** What is open under the passage, in the text as written. */
  peek?: Peek;
  onPeek: (passage: number, peek: Peek | null) => void;
  /** Asks the AI to read it anew; admins only, once it has been read. */
  onReread?: (passage: number) => void;
  /** Numbers the passages of a longer text. */
  numbered: boolean;
}

/** The passage's chunks as shown, or null before vidyut has read it. */
export function viewPassage(
  passage: Passage,
  split: ChedaPassage | undefined,
  ai: PassageAi | undefined,
  choices: Choices
): ChunkView[] | null {
  if (!split) return null;
  return split.chunks.map((c, i) => viewChunk(c, i, ai?.chunks[i], passage.key, choices));
}

export const PassageRow = memo(function PassageRow(props: PassageProps) {
  const { passage, split, ai, choices, view } = props;
  const chunks = useMemo(
    () => viewPassage(passage, split, ai, choices),
    [passage, split, ai, choices]
  );
  const [pointed, setPointed] = useState<string[] | null>(null);
  const words = chunks?.flatMap((c) => c.words) ?? [];
  const from = pointed ?? (props.open ? [`${props.open.chunk}.${props.open.word}`] : null);
  const lit =
    from && props.display.hoverAgree
      ? related(
          words,
          words.filter((w) => from.includes(w.id))
        )
      : null;
  const shared: Shared = { ...props, chunks, lit, pointed, onPoint: setPointed };

  if (view === 'table') return <TableRows {...shared} />;
  const reading = ai?.status === 'reading';
  return (
    <article
      aria-busy={reading || undefined}
      className={cn(
        'group/passage passage relative px-4 py-4 transition-colors sm:px-7',
        reading && 'passage-reading'
      )}
    >
      <div className="flex items-start gap-3 sm:gap-5">
        {props.numbered ? (
          <span
            aria-hidden
            className="w-6 shrink-0 pt-2 text-right text-xs text-muted-foreground/60 tabular-nums sm:w-8"
          >
            {passage.index + 1}
          </span>
        ) : null}
        <div className="flex min-w-0 flex-1 flex-col gap-3">
          {view === 'text' ? (
            <AsWritten {...shared} />
          ) : (
            <>
              {view === 'padas' ? <PadaView {...shared} /> : <BrokenDown {...shared} />}
              <Translation text={props.translation} pending={props.translating} />
            </>
          )}
        </div>
        <Aside {...props} meter={split?.meter ?? null} />
      </div>
    </article>
  );
});

export type Shared = PassageProps & {
  chunks: ChunkView[] | null;
  lit: Map<string, Relation> | null;
  pointed: string[] | null;
  /** Word ids under the pointer or focus. */
  onPoint: (ids: string[] | null) => void;
};

/** The खण्डान्वयः tab. The verse can be left out, but not before there is a breakdown to read. */
function BrokenDown(p: Shared) {
  return (
    <>
      {p.display.outlineVerse || !p.outline?.lines.length ? <TextLines {...p} /> : null}
      <Outline {...p} />
    </>
  );
}

/* ───────────────────────────── As written ───────────────────────────── */

function AsWritten(p: Shared) {
  const anvaya = p.display.showAnvaya && p.chunks ? proseOrder(p.chunks, p.ai?.anvaya) : null;
  // There is nothing to break down until the AI has read the passage.
  const peek = p.peek === 'outline' && !p.onOutline && !p.outline ? undefined : p.peek;
  return (
    <>
      <TextLines {...p} />
      {anvaya ? <Anvaya {...p} words={anvaya} /> : null}
      <Translation text={p.translation} pending={p.translating} />
      <PeekStrip {...p} peek={peek} />
      {peek ? <PeekPanel {...p} peek={peek} /> : null}
    </>
  );
}

function TextLines(p: Shared) {
  // The words are matched to the server's by order; if the counts differ, show the server's.
  const fits = !p.chunks || p.chunks.length === p.passage.words;
  const lines: Token[][] = fits
    ? p.passage.lines
    : [p.chunks!.map((c, i) => ({ before: '', word: c.chunk, after: '', chunk: i }))];
  return (
    <div className="flex flex-col gap-2 font-devanagari text-[1.45rem] leading-[2.1] sm:text-[1.65rem]">
      {lines.map((line, i) => (
        <p key={i} className="flex flex-wrap items-baseline gap-x-2.5 gap-y-1">
          {line.map((t) => (
            <span key={t.chunk} className="inline-flex max-w-full items-baseline">
              {t.before ? (
                <span className="text-lg whitespace-pre-wrap text-muted-foreground/70">
                  {t.before}
                </span>
              ) : null}
              <ChunkWord {...p} text={t.word} chunk={p.chunks?.[t.chunk]} index={t.chunk} />
              {t.after ? <span className="text-muted-foreground/70">{t.after}</span> : null}
            </span>
          ))}
        </p>
      ))}
    </div>
  );
}

/** A written word: its words' colours run under it, one segment each. */
function ChunkWord({
  text,
  chunk,
  index,
  ...p
}: Shared & { text: string; chunk?: ChunkView; index: number }) {
  if (!chunk) return <span className="px-0.5">{text}</span>;
  const { words } = chunk;
  const open = p.open?.chunk === index;
  const read = !!p.ai?.chunks[index];
  const waiting = p.ai?.status === 'reading' && !read;
  return (
    <button
      type="button"
      data-w={`${p.passage.index}.${index}`}
      data-surface="text"
      aria-haspopup="dialog"
      aria-expanded={open && p.open?.surface === 'text'}
      aria-label={`${text}: ${words.map((w) => w.part.text + (w.gloss ? `, ${w.gloss}` : '')).join(' + ')}. Show what it is`}
      onClick={() => p.onOpen({ passage: p.passage.index, chunk: index, word: 0, surface: 'text' })}
      {...pointing(p.onPoint, words)}
      className={cn(
        'relative cursor-pointer rounded-md px-0.5 text-left break-words transition-[background-color,box-shadow] duration-200 outline-none hover:bg-primary/10 focus-visible:ring-2 focus-visible:ring-ring',
        relationOf(p.lit, words),
        (open || words.some((w) => p.pointed?.includes(w.id))) && 'bg-primary/15'
      )}
    >
      {text}
      <Underline words={words} look={p.display.underline} read={read} waiting={waiting} />
    </button>
  );
}

/** The prose order under a passage: the same words, each still opening its panel. */
function Anvaya({ words, ...p }: Shared & { words: ProseWord[] }) {
  return (
    <div className="animate-surface flex items-baseline gap-2.5 border-l-2 border-iris/40 pl-3">
      <GrammarTerm
        term="अन्वयः"
        className="shrink-0 font-devanagari text-xs font-semibold text-iris"
      />
      <p className="flex flex-wrap items-baseline gap-x-1.5 font-devanagari text-base leading-relaxed text-foreground/85">
        {words.map((x, i) =>
          'word' in x ? (
            <button
              key={x.word.id}
              {...opens(p, 'prose', atOf(x.word), [x.word])}
              className={cn(
                'cursor-pointer rounded-sm transition-[background-color,box-shadow] duration-200 outline-none hover:bg-primary/10 hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring',
                relationOf(p.lit, [x.word]),
                isMarked(p, atOf(x.word)) && 'bg-primary/15'
              )}
            >
              {x.word.part.text}
            </button>
          ) : (
            <Supplied key={`s${i}`} text={x.supplied} />
          )
        )}
      </p>
    </div>
  );
}

/* ───────────────────────────── Around a passage ───────────────────────────── */

function Aside({ meter, passage, ...p }: PassageProps & { meter: MeterMatch | null }) {
  // Under the text as written, the strip of actions has it.
  const canTranslate = p.view !== 'text' && p.onTranslate && !p.translation && !p.translating;
  if (!meter && !canTranslate) return null;
  return (
    <div className="flex shrink-0 flex-col items-end gap-1 pt-1.5 max-sm:absolute max-sm:top-0 max-sm:right-2 max-sm:flex-row-reverse max-sm:items-center max-sm:pt-0.5">
      {meter ? <MeterBadge meter={meter} text={passage.text} /> : null}
      {canTranslate ? (
        <Button
          variant="ghost"
          size="icon-sm"
          aria-label="Translate this passage"
          title="Translate this passage"
          onClick={() => p.onTranslate!(passage.index)}
          className="text-muted-foreground transition-opacity hover:text-saffron focus-visible:opacity-100 [@media(hover:hover)]:opacity-0 [@media(hover:hover)]:group-hover/passage:opacity-100"
        >
          <LanguagesIcon aria-hidden />
        </Button>
      ) : null}
    </div>
  );
}

function MeterBadge({ meter: m, text }: { meter: MeterMatch; text: string }) {
  return (
    <Link
      to="/vidyut/chandas"
      search={{ v: text }}
      target="_blank"
      rel="noopener"
      preload={false}
      title={`Meter: ${m.name}${m.note ? ` (${m.note})` : ''}. Scan it in the Chandas tool, in a new tab`}
      className="inline-flex items-center gap-1 rounded-full bg-saffron/10 px-2 py-0.5 font-devanagari text-[11px] font-medium whitespace-nowrap text-saffron ring-1 ring-saffron/25 transition-colors hover:bg-saffron/20 focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none"
    >
      <AudioLinesIcon className="size-3" aria-hidden />
      {m.name}
    </Link>
  );
}
