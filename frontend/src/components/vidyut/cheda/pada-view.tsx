// पदच्छेदः: a passage word by word, in the text's order (line by line) or in prose order (one run).
import { useLayoutEffect, useRef, type ReactNode } from 'react';
import { Skeleton } from '@/components/ui/skeleton';
import { padaTags } from '@/lib/vidyut/labels';
import { proseOrder, type Word } from '@/lib/vidyut/reading';
import { cn } from '@/lib/utils';
import { KIND } from '../kinds';
import { atOf, isMarked, opens, relationOf } from './highlight';
import { Supplied, Underline } from './marks';
import type { Shared } from './passage';

/** Moves the words to their new places when the order changes. */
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
      for (const word of el.querySelectorAll<HTMLElement>('[data-flip]')) {
        const id = word.dataset.flip!;
        const at: [number, number] = [word.offsetLeft, word.offsetTop];
        const old = places.current.get(id);
        now.set(id, at);
        if (!moved || still) continue;
        const from = old
          ? { transform: `translate(${old[0] - at[0]}px, ${old[1] - at[1]}px)` }
          : { opacity: 0, transform: 'scale(0.9)' };
        word.animate([from, { opacity: 1, transform: 'none' }], {
          duration: 520,
          easing: 'cubic-bezier(0.22, 1, 0.36, 1)'
        });
      }
    }
    places.current = now;
  });
  return root;
}

/** A passage with its sandhi undone: running words, or a card each. */
export function PadaView({ small, ...p }: Shared & { small?: boolean }) {
  const { padaStyle, padaGlosses } = p.display;
  const cards = padaStyle === 'cards';
  const prose = p.order === 'prose' && p.chunks ? proseOrder(p.chunks, p.ai?.anvaya) : null;
  const root = useFlip(prose ? 'prose' : 'text');
  if (!p.chunks)
    return (
      <div className="flex flex-wrap gap-2" role="status" aria-label="Splitting">
        {p.passage.lines.flat().map((t) => (
          <Skeleton key={t.chunk} className={cards ? 'h-16 w-24 rounded-xl' : 'h-8 w-20'} />
        ))}
      </div>
    );
  const pada = (w: Word) =>
    cards ? <PadaCard key={w.id} {...p} word={w} /> : <PadaWord key={w.id} {...p} word={w} />;
  // Line by line in the text's order; one run in prose.
  const lines: ReactNode[][] = prose
    ? [
        prose.map((x, i) =>
          'word' in x ? (
            pada(x.word)
          ) : (
            <span
              key={`s${i}`}
              data-flip={`s${i}`}
              className={cn('font-devanagari', cards && 'self-center px-1 text-lg')}
            >
              <Supplied text={x.supplied} />
            </span>
          )
        )
      ]
    : p.chunks.length === p.passage.words
      ? p.passage.lines.map((l) => l.flatMap((t) => p.chunks![t.chunk]!.words.map(pada)))
      : [p.chunks.flatMap((c) => c.words.map(pada))];
  return (
    <div
      ref={root}
      className={cn(
        'relative flex flex-col',
        cards ? 'gap-3' : 'gap-2 font-devanagari',
        !cards && (small ? 'text-xl leading-[2]' : 'text-[1.45rem] leading-[2] sm:text-[1.6rem]')
      )}
    >
      {lines.map((l, i) => (
        <div
          key={i}
          className={cn(
            'flex flex-wrap',
            cards ? 'gap-2' : padaGlosses ? 'items-start gap-x-4 gap-y-2' : 'items-baseline gap-x-3'
          )}
        >
          {l}
        </div>
      ))}
      {p.order === 'prose' && !prose ? (
        <p className="font-sans text-xs text-muted-foreground">
          {p.ai?.status === 'reading'
            ? 'The prose order comes when the passage is read to its end.'
            : 'The prose order (अन्वयः) comes with the AI’s reading; these are in the text’s order.'}
        </p>
      ) : null}
    </div>
  );
}

/** A running word; with meanings on, its own stands under it as between the lines of a book. */
function PadaWord({ word: w, ...p }: Shared & { word: Word }) {
  const read = !!p.ai?.chunks[w.chunk];
  const waiting = p.ai?.status === 'reading' && !read;
  return (
    <button
      {...opens(p, 'padas', atOf(w), [w])}
      data-flip={w.id}
      className={cn(
        'inline-flex max-w-full cursor-pointer flex-col items-start rounded-md px-0.5 text-left transition-[background-color,box-shadow] duration-200 outline-none hover:bg-primary/10 focus-visible:ring-2 focus-visible:ring-ring',
        relationOf(p.lit, [w]),
        isMarked(p, atOf(w)) && 'bg-primary/15'
      )}
    >
      <span className="relative max-w-full break-words">
        {w.part.text}
        <Underline words={[w]} look={p.display.underline} read={read} waiting={waiting} />
      </span>
      {!p.display.padaGlosses ? null : w.gloss ? (
        <span className="gloss-in max-w-40 px-0.5 pb-0.5 font-sans text-xs leading-snug text-iris">
          {w.gloss}
        </span>
      ) : waiting ? (
        <Skeleton className="mx-0.5 mb-1 h-3 w-12 rounded-full" />
      ) : null}
    </button>
  );
}

function PadaCard({ word: w, ...p }: Shared & { word: Word }) {
  const a = w.analysis;
  const waiting = p.ai?.status === 'reading' && !p.ai.chunks[w.chunk];
  return (
    <button
      {...opens(p, 'padas', atOf(w), [w])}
      data-flip={w.id}
      className={cn(
        'group/pada relative flex max-w-60 min-w-16 cursor-pointer flex-col items-start gap-0.5 overflow-hidden rounded-xl border bg-background/60 px-3 pt-2 pb-2.5 text-left transition-[background-color,box-shadow,border-color] duration-200 outline-none hover:border-primary/40 hover:shadow-md focus-visible:ring-2 focus-visible:ring-ring',
        relationOf(p.lit, [w]),
        isMarked(p, atOf(w)) && 'border-primary/60 bg-primary/10',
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
