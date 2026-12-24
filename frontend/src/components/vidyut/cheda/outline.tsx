// खण्डान्वयः under a verse: a tree from the main idea down, for explaining it. Each word opens its panel
// and, pointed at, shows where it stands in the verse above.
import { CopyIcon, ListTreeIcon, SpellCheckIcon } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Skeleton } from '@/components/ui/skeleton';
import type { Misprint, OutlineWord } from '@/lib/vidyut/cheda';
import { toOutlines } from '@/lib/vidyut/cheda-export';
import { joined, leftOut, nest, wordsOf, type OutlineNode } from '@/lib/vidyut/outline';
import type { ChunkView, Word } from '@/lib/vidyut/reading';
import { cn } from '@/lib/utils';
import { copy } from './copy';
import { pointing, relationOf } from './highlight';
import type { Shared } from './passage';

type Tree = Shared & { chunks: ChunkView[] };

export function Outline(p: Shared) {
  const { outline, chunks } = p;
  if (!chunks) return null;
  if (!outline?.lines.length) return p.outlining ? <Waiting /> : <Ask {...p} />;
  const rest = outline.whole ? leftOut(chunks, outline) : [];
  return (
    <div className="flex flex-col gap-2.5" aria-busy={!outline.whole || undefined}>
      <div className="flex items-start gap-2 rounded-xl border border-iris/15 bg-iris/4 py-3 pr-2 pl-4">
        <ul className="outline-tree flex min-w-0 flex-1 flex-col gap-3" aria-label="खण्डान्वयः">
          {nest(outline.lines).map((n, i) => (
            <Branch key={i} {...p} chunks={chunks} node={n} depth={0} />
          ))}
        </ul>
        {outline.whole ? (
          <Button
            variant="ghost"
            size="icon-sm"
            aria-label="Copy the verse with its breakdown"
            title="Copy the verse with its breakdown"
            onClick={() => void copy(toOutlines([p]), 'Breakdown')}
            className="text-muted-foreground"
          >
            <CopyIcon aria-hidden />
          </Button>
        ) : null}
      </div>
      {outline.misprints.length ? <Misprints list={outline.misprints} /> : null}
      {rest.length ? (
        <p className="flex flex-wrap items-baseline gap-x-2 text-xs text-muted-foreground">
          The AI gave no place to
          {rest.map((w) => (
            <WordButton
              key={w.id}
              {...p}
              chunks={chunks}
              word={asOutline(w)}
              className="text-base"
            />
          ))}
        </p>
      ) : null}
    </div>
  );
}

const asOutline = (w: Word): OutlineWord => ({ text: w.part.text, at: [[w.chunk, w.index]] });

function Branch({ node, depth, ...p }: Tree & { node: OutlineNode; depth: number }) {
  const { words, under } = node;
  const glosses = words
    .map((w) =>
      wordsOf(p.chunks, w)
        .flatMap((x) => x.gloss ?? [])
        .join(' + ')
    )
    .filter(Boolean);
  return (
    <li className="animate-surface">
      <div className="flex flex-wrap items-baseline gap-x-3">
        <span
          className={cn(
            'font-devanagari leading-relaxed',
            depth === 0 ? 'text-[1.35rem] font-semibold' : depth === 1 ? 'text-xl' : 'text-lg'
          )}
        >
          {words.map((w, i) => (
            <span key={i}>
              {i === 0 ? null : joined(words[i - 1], w) ? <span className="-mx-0.5">-</span> : ' '}
              <WordButton {...p} word={w} />
            </span>
          ))}
        </span>
        {glosses.length ? (
          <span className="text-[13px] leading-snug text-iris">{glosses.join(' · ')}</span>
        ) : null}
      </div>
      {under.length ? (
        <ul>
          {under.map((n, i) => (
            <Branch key={i} {...p} node={n} depth={depth + 1} />
          ))}
        </ul>
      ) : null}
    </li>
  );
}

function WordButton({ word, className, ...p }: Tree & { word: OutlineWord; className?: string }) {
  const [first] = word.at;
  if (!first)
    return (
      <span
        title="Understood here, not written (supplied by AI)"
        className="text-muted-foreground/70 italic"
      >
        ({word.text})
      </span>
    );
  const [chunk, index] = first as [number, number];
  const words = wordsOf(p.chunks, word);
  const open = p.open && word.at.some(([c, i]) => p.open!.chunk === c && p.open!.word === i);
  return (
    <button
      type="button"
      data-w={`${p.passage.index}.${chunk}.${index}`}
      aria-haspopup="dialog"
      aria-expanded={!!open}
      onClick={() => p.onOpen({ passage: p.passage.index, chunk, word: index })}
      {...pointing(p.onPoint, words)}
      className={cn(
        'cursor-pointer rounded-md px-0.5 font-devanagari transition-[background-color,box-shadow] duration-200 outline-none hover:bg-primary/10 focus-visible:ring-2 focus-visible:ring-ring',
        relationOf(p.lit, words),
        open && 'bg-primary/15',
        className
      )}
    >
      {word.text}
    </button>
  );
}

function Misprints({ list }: { list: Misprint[] }) {
  return (
    <p className="flex flex-wrap items-baseline gap-x-3 gap-y-1 text-sm">
      <span className="inline-flex items-center gap-1.5 text-xs text-saffron">
        <SpellCheckIcon className="size-3.5 self-center" aria-hidden />
        {list.length > 1 ? 'Possible misprints in the text' : 'Possible misprint in the text'}
      </span>
      {list.map((m) => (
        <span key={m.written} className="font-devanagari text-base">
          {m.written} <span className="text-muted-foreground">→</span>{' '}
          <span className="font-semibold">{m.right}</span>
        </span>
      ))}
    </p>
  );
}

/** The way in: nothing is made until it is pressed. */
function Ask({ passage, onOutline }: Shared) {
  if (!onOutline) return null;
  return (
    <Button
      variant="outline"
      size="sm"
      className="self-start"
      onClick={() => onOutline(passage.index)}
    >
      <ListTreeIcon aria-hidden /> Break it down
    </Button>
  );
}

function Waiting() {
  return (
    <div role="status" aria-label="Breaking it down" className="flex flex-col gap-2.5 py-2 pl-4">
      {['w-28', 'ml-6 w-40', 'ml-12 w-32', 'ml-6 w-36'].map((c, i) => (
        <Skeleton key={i} className={cn('h-5 rounded-full', c)} />
      ))}
    </div>
  );
}
