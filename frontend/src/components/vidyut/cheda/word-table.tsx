// The words of a passage in a table: a part of the whole text's, or one of its own under the verse.
import { Skeleton } from '@/components/ui/skeleton';
import { padaFeatures, showsOrigin } from '@/lib/vidyut/labels';
import type { Word } from '@/lib/vidyut/reading';
import { cn } from '@/lib/utils';
import { KIND } from '../kinds';
import { atOf, isMarked, opens, relationOf } from './highlight';
import { Translation } from './marks';
import type { Shared } from './passage';

export function TableHead() {
  return (
    <thead className="border-b bg-muted/40 text-left text-xs text-muted-foreground">
      <tr>
        {['Word', 'Base form', 'Grammar', 'Meaning here'].map((h) => (
          <th key={h} scope="col" className="px-3 py-2 font-semibold">
            {h}
          </th>
        ))}
      </tr>
    </thead>
  );
}

/** One passage as a table of its own, under the text as written. */
export function WordTable(p: Shared) {
  return (
    <div className="overflow-x-auto rounded-xl border bg-card/60">
      <table className="w-full text-sm">
        <TableHead />
        <tbody>
          <WordTableRows {...p} />
        </tbody>
      </table>
    </div>
  );
}

/** One passage in the table of the whole text: the verse, its words, its translation. */
export function TableRows(p: Shared) {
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
  return (
    <tbody>
      {head}
      <WordTableRows {...p} />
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

/** The words of a passage, a row each. */
function WordTableRows(p: Shared) {
  if (!p.chunks)
    return (
      <tr>
        <td colSpan={4} className="px-3 py-2">
          <Skeleton className="h-5 w-2/3" />
        </td>
      </tr>
    );
  return p.chunks.flatMap((c) => c.words).map((w) => <WordRow key={w.id} {...p} word={w} />);
}

function WordRow({ word: w, ...p }: Shared & { word: Word }) {
  const a = w.analysis;
  return (
    <tr
      className={cn(
        'align-baseline transition-colors hover:bg-primary/5',
        relationOf(p.lit, [w]),
        isMarked(p, atOf(w)) && 'bg-primary/10'
      )}
    >
      <td className="px-3 py-1.5">
        <button
          {...opens(p, 'table', atOf(w), [w])}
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
