// One passage on the page, in one of four layouts: the text as written, its words one by one (in
// the text's order or in prose order), broken down from the main idea, or a table. Pointing at a word lights up what agrees with it.
import { memo, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import { Link } from '@tanstack/react-router';
import { AudioLinesIcon, LanguagesIcon } from 'lucide-react';
import { GrammarTerm } from '@/components/grammar/term-info';
import { Button } from '@/components/ui/button';
import { Skeleton } from '@/components/ui/skeleton';
import type { ChedaPassage, MeterMatch } from '@/lib/vidyut/cheda';
import type { Choices, WordOrder } from '@/lib/vidyut/cheda-store';
import { padaFeatures, padaTags, showsOrigin } from '@/lib/vidyut/labels';
import type { Passage, Token } from '@/lib/vidyut/passages';
import {
  proseOrder,
  related,
  viewChunk,
  type ChunkView,
  type ProseWord,
  type Relation,
  type Word
} from '@/lib/vidyut/reading';
import { cn } from '@/lib/utils';
import { KIND } from '../kinds';
import { pointing, relationOf } from './highlight';
import { Outline } from './outline';
import type { PassageOutline } from './use-outlines';
import type { PassageAi } from './use-reader';

export type View = 'text' | 'padas' | 'outline' | 'table';

/** A word on the page: passage, chunk, and which word of the chunk. */
export interface Place {
  passage: number;
  chunk: number;
  word: number;
  /** Opened from the prose order under the text: its panel stands by that word. */
  prose?: boolean;
}

export interface PassageProps {
  passage: Passage;
  split?: ChedaPassage;
  ai?: PassageAi;
  choices: Choices;
  view: View;
  order: WordOrder;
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
  const { passage, split, ai, choices, view, order } = props;
  const chunks = useMemo(
    () => viewPassage(passage, split, ai, choices),
    [passage, split, ai, choices]
  );
  const [pointed, setPointed] = useState<string[] | null>(null);
  const words = chunks?.flatMap((c) => c.words) ?? [];
  const from = pointed ?? (props.open ? [`${props.open.chunk}.${props.open.word}`] : null);
  const lit = from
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
          {view === 'padas' ? <PadaCards {...shared} order={order} /> : <TextLines {...shared} />}
          {view === 'text' && ai?.anvaya?.length && chunks ? (
            <Anvaya {...shared} words={proseOrder(chunks, ai.anvaya)} />
          ) : null}
          {view === 'outline' ? <Outline {...shared} /> : null}
          <Translation text={props.translation} pending={props.translating} />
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

/* ───────────────────────────── As written ───────────────────────────── */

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
      aria-haspopup="dialog"
      aria-expanded={open}
      aria-label={`${text}: ${words.map((w) => w.part.text + (w.gloss ? `, ${w.gloss}` : '')).join(' + ')}. Show what it is`}
      onClick={() => p.onOpen({ passage: p.passage.index, chunk: index, word: 0 })}
      {...pointing(p.onPoint, words)}
      className={cn(
        'relative cursor-pointer rounded-md px-0.5 text-left break-words transition-[background-color,box-shadow] duration-200 outline-none hover:bg-primary/10 focus-visible:ring-2 focus-visible:ring-ring',
        relationOf(p.lit, words),
        (open || words.some((w) => p.pointed?.includes(w.id))) && 'bg-primary/15'
      )}
    >
      {text}
      <span aria-hidden className="absolute inset-x-0.5 bottom-1 flex h-[3px] gap-[3px]">
        {words.map((w) => (
          <i
            key={w.index}
            style={{ flexGrow: w.part.text.length }}
            className={cn(
              'h-full basis-0 rounded-full transition-[background-color,opacity] duration-500',
              w.analysis ? KIND[w.analysis.kind].dot : 'bg-muted-foreground/50',
              read ? 'opacity-90' : 'opacity-35',
              waiting && 'animate-pulse'
            )}
          />
        ))}
      </span>
    </button>
  );
}

/** The prose order under a passage: the same words, each still opening its panel. */
function Anvaya({ words, ...p }: Shared & { words: ProseWord[] | null }) {
  if (!words) return null;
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
              type="button"
              data-w={`${p.passage.index}.${x.word.id}`}
              data-prose
              onClick={() =>
                p.onOpen({
                  passage: p.passage.index,
                  chunk: x.word.chunk,
                  word: x.word.index,
                  prose: true
                })
              }
              {...pointing(p.onPoint, [x.word])}
              className={cn(
                'rounded-sm transition-[background-color,box-shadow] duration-200 outline-none hover:bg-primary/10 hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring',
                relationOf(p.lit, [x.word])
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

function Supplied({ text }: { text: string }) {
  return (
    <span
      title="Understood, not in the text (supplied by AI)"
      className="text-muted-foreground/70 italic"
    >
      ({text})
    </span>
  );
}

/* ───────────────────────────── Word by word ───────────────────────────── */

/** Moves the cards to their new places when the order changes. */
function useFlip(order: string) {
  const root = useRef<HTMLDivElement>(null);
  const places = useRef(new Map<string, [number, number]>());
  const last = useRef(order);
  useLayoutEffect(() => {
    const el = root.current;
    const moved = last.current !== order;
    last.current = order;
    if (!el) return;
    const { top, bottom } = el.getBoundingClientRect();
    const near = bottom > -200 && top < window.innerHeight + 200;
    const still = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
    const now = new Map<string, [number, number]>();
    if (near) {
      for (const card of el.querySelectorAll<HTMLElement>('[data-flip]')) {
        const id = card.dataset.flip!;
        const at: [number, number] = [card.offsetLeft, card.offsetTop];
        const old = places.current.get(id);
        now.set(id, at);
        if (!moved || still) continue;
        const from = old
          ? { transform: `translate(${old[0] - at[0]}px, ${old[1] - at[1]}px)` }
          : { opacity: 0, transform: 'scale(0.9)' };
        card.animate([from, { opacity: 1, transform: 'none' }], {
          duration: 520,
          easing: 'cubic-bezier(0.22, 1, 0.36, 1)'
        });
      }
    }
    places.current = now;
  });
  return root;
}

function PadaCards(p: Shared) {
  const prose = p.order === 'prose' && p.chunks ? proseOrder(p.chunks, p.ai?.anvaya) : null;
  const root = useFlip(prose ? 'prose' : 'text');
  if (!p.chunks)
    return (
      <div className="flex flex-wrap gap-2" role="status" aria-label="Splitting">
        {p.passage.lines.flat().map((t) => (
          <Skeleton key={t.chunk} className="h-16 w-24 rounded-xl" />
        ))}
      </div>
    );
  const card = (w: Word) => <PadaCard key={w.id} {...p} word={w} />;
  // Line by line in the text's order; one run in prose.
  const lines: ReactNode[][] = prose
    ? [
        prose.map((x, i) =>
          'word' in x ? (
            card(x.word)
          ) : (
            <span
              key={`s${i}`}
              data-flip={`s${i}`}
              className="self-center px-1 font-devanagari text-lg"
            >
              <Supplied text={x.supplied} />
            </span>
          )
        )
      ]
    : p.chunks.length === p.passage.words
      ? p.passage.lines.map((l) => l.flatMap((t) => p.chunks![t.chunk]!.words.map(card)))
      : [p.chunks.flatMap((c) => c.words.map(card))];
  return (
    <div ref={root} className="relative flex flex-col gap-3">
      {lines.map((l, i) => (
        <div key={i} className="flex flex-wrap gap-2">
          {l}
        </div>
      ))}
      {p.order === 'prose' && !prose ? (
        <p className="text-xs text-muted-foreground">
          {p.ai?.status === 'reading'
            ? 'The prose order comes when the passage is read to its end.'
            : 'The prose order (अन्वयः) comes with the AI’s reading; these are in the text’s order.'}
        </p>
      ) : null}
    </div>
  );
}

function PadaCard({ word: w, ...p }: Shared & { word: Word }) {
  const a = w.analysis;
  const open = p.open?.chunk === w.chunk && p.open.word === w.index;
  const waiting = p.ai?.status === 'reading' && !p.ai.chunks[w.chunk];
  return (
    <button
      type="button"
      data-flip={w.id}
      data-w={`${p.passage.index}.${w.id}`}
      aria-haspopup="dialog"
      aria-expanded={open}
      onClick={() => p.onOpen({ passage: p.passage.index, chunk: w.chunk, word: w.index })}
      {...pointing(p.onPoint, [w])}
      className={cn(
        'group/pada relative flex max-w-60 min-w-16 cursor-pointer flex-col items-start gap-0.5 overflow-hidden rounded-xl border bg-background/60 px-3 pt-2 pb-2.5 text-left transition-[background-color,box-shadow,border-color] duration-200 outline-none hover:border-primary/40 hover:shadow-md focus-visible:ring-2 focus-visible:ring-ring',
        relationOf(p.lit, [w]),
        open && 'border-primary/60 bg-primary/10',
        !a && !w.gloss && 'border-dashed'
      )}
    >
      <span className="font-devanagari text-xl leading-snug font-semibold">{w.part.text}</span>
      {a ? (
        <span className="font-devanagari text-[11px] leading-snug text-muted-foreground">
          <span className={KIND[a.kind].text}>{a.lemma}</span> ·{' '}
          {a.kind === 'avyaya' ? KIND.avyaya.label : padaTags(a)}
        </span>
      ) : null}
      {w.gloss ? (
        <span className="gloss-in text-[13px] leading-snug text-iris">{w.gloss}</span>
      ) : waiting ? (
        <Skeleton className="mt-1 h-3 w-16 rounded-full" />
      ) : null}
      <span
        aria-hidden
        className={cn(
          'absolute inset-x-0 bottom-0 h-[3px] opacity-70',
          a ? KIND[a.kind].dot : 'bg-muted-foreground/40'
        )}
      />
    </button>
  );
}

/* ───────────────────────────── Table ───────────────────────────── */

function TableRows(p: Shared) {
  const head = (
    <tr className="border-t bg-muted/30 first:border-t-0">
      <th
        scope="rowgroup"
        colSpan={4}
        className="px-3 py-1.5 text-left font-devanagari text-sm font-medium text-muted-foreground"
      >
        {p.numbered ? (
          <span className="mr-2 font-sans text-xs tabular-nums">{p.passage.index + 1}</span>
        ) : null}
        {p.passage.lines.map((l) => l.map((t) => t.word + t.after).join(' ')).join(' ')}
      </th>
    </tr>
  );
  if (!p.chunks)
    return (
      <tbody>
        {head}
        <tr>
          <td colSpan={4} className="px-3 py-2">
            <Skeleton className="h-5 w-2/3" />
          </td>
        </tr>
      </tbody>
    );
  return (
    <tbody className="passage-table">
      {head}
      {p.chunks
        .flatMap((c) => c.words)
        .map((w) => (
          <WordRow key={w.id} {...p} word={w} />
        ))}
      {p.translation || p.translating ? (
        <tr>
          <td colSpan={4} className="px-3 pt-1 pb-3">
            <Translation text={p.translation} pending={p.translating} />
          </td>
        </tr>
      ) : null}
    </tbody>
  );
}

function WordRow({ word: w, ...p }: Shared & { word: Word }) {
  const a = w.analysis;
  const open = p.open?.chunk === w.chunk && p.open.word === w.index;
  return (
    <tr
      className={cn(
        'align-baseline transition-colors hover:bg-primary/5',
        relationOf(p.lit, [w]),
        open && 'bg-primary/10'
      )}
    >
      <td className="px-3 py-1.5">
        <button
          type="button"
          data-w={`${p.passage.index}.${w.id}`}
          aria-haspopup="dialog"
          aria-expanded={open}
          onClick={() => p.onOpen({ passage: p.passage.index, chunk: w.chunk, word: w.index })}
          {...pointing(p.onPoint, [w])}
          className="cursor-pointer rounded-sm text-left font-devanagari text-lg leading-snug font-semibold underline decoration-transparent underline-offset-4 transition-colors outline-none hover:decoration-primary focus-visible:ring-2 focus-visible:ring-ring"
        >
          {w.part.text}
        </button>
      </td>
      <td className="px-3 py-1.5 font-devanagari">
        {a ? (
          <span className="flex flex-wrap items-baseline gap-x-1.5">
            <span className={cn('font-medium', KIND[a.kind].text)}>{a.lemma}</span>
            {showsOrigin(a) ? (
              <span className="text-xs text-muted-foreground">
                ← {a.dhatu} + {a.krt}
              </span>
            ) : null}
          </span>
        ) : (
          <span className="text-xs text-muted-foreground">
            {w.part.dictionary ? 'in the dictionaries' : 'unknown'}
          </span>
        )}
      </td>
      <td className="px-3 py-1.5">
        {a ? (
          <span className="font-devanagari text-[15px]">
            {padaFeatures(a)
              .map((f) => f.sa.replace(' विभक्तिः', ''))
              .join(' · ')}
          </span>
        ) : null}
      </td>
      <td className="min-w-28 px-3 py-1.5 text-[15px] text-iris">
        {w.gloss ? <span className="gloss-in">{w.gloss}</span> : null}
      </td>
    </tr>
  );
}

/* ───────────────────────────── Around a passage ───────────────────────────── */

function Translation({ text, pending }: { text?: string; pending: boolean }) {
  if (text)
    return (
      <p className="gloss-in max-w-prose border-l-2 border-saffron/50 pl-3 text-[15px] leading-relaxed">
        {text}
      </p>
    );
  if (!pending) return null;
  return (
    <div className="flex max-w-prose flex-col gap-1.5 pl-3" role="status" aria-label="Translating">
      <Skeleton className="h-4 w-full" />
      <Skeleton className="h-4 w-3/5" />
    </div>
  );
}

function Aside({ meter, passage, ...p }: PassageProps & { meter: MeterMatch | null }) {
  const canTranslate = p.onTranslate && !p.translation && !p.translating;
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
