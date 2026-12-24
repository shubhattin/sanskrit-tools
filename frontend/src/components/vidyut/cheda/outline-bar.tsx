// Over the text in its खण्डान्वयः tab: asks the AI for the breakdowns not made yet, a few at a time.
import { CopyIcon, ListTreeIcon, RotateCcwIcon, SquareIcon } from 'lucide-react';
import { TermInfoIcon } from '@/components/grammar/term-info';
import { Button } from '@/components/ui/button';
import { toOutlines, type ReadPassage } from '@/lib/vidyut/cheda-export';
import { copy } from './copy';
import type { Outlines } from './use-outlines';
import { AI_STEP } from './use-reader';

const count = (n: number) => (n > 1 ? `${n} passages` : 'one passage');

export function OutlineBar({
  outlines,
  readable,
  reading,
  read
}: {
  outlines: Outlines;
  /** Passages the AI has read. */
  readable: number[];
  /** The AI is still reading the text. */
  reading: boolean;
  read: () => ReadPassage[];
}) {
  const { of, asking, error } = outlines;
  const made = readable.filter((p) => of[p]?.whole).length;
  const left = readable.filter((p) => !of[p]?.whole && !asking.includes(p));
  const next = left.slice(0, AI_STEP);
  if (!readable.length && !reading) return null;
  return (
    <div className="flex flex-wrap items-center gap-x-3 gap-y-2 rounded-xl bg-iris/8 px-4 py-2.5 ring-1 ring-iris/20">
      <p className="min-w-0 flex-1 basis-64 text-sm">
        {error ? (
          <span role="alert">{error}.</span>
        ) : asking.length ? (
          <span role="status" className="inline-flex items-center gap-2 text-iris tabular-nums">
            <span className="size-1.5 animate-ping rounded-full bg-iris" aria-hidden />
            Breaking down {count(asking.length)}…
          </span>
        ) : (
          <>
            From the main verb down: every word stands under the word it explains.
            <TermInfoIcon term="खण्डान्वयः" side="bottom" />
          </>
        )}
      </p>
      {asking.length ? (
        <Button size="sm" variant="ghost" onClick={outlines.stop}>
          <SquareIcon className="fill-current" aria-hidden /> Stop
        </Button>
      ) : left.length ? (
        <>
          <Button size="sm" disabled={reading} onClick={() => outlines.make(next)}>
            {error ? <RotateCcwIcon aria-hidden /> : <ListTreeIcon aria-hidden />}
            {error
              ? 'Try again'
              : `Break down ${left.length > next.length ? 'the next ' : ''}${count(next.length)}`}
          </Button>
          {left.length > next.length ? (
            <Button
              size="sm"
              variant="ghost"
              disabled={reading}
              onClick={() => outlines.make(left)}
            >
              All {left.length}
            </Button>
          ) : null}
        </>
      ) : null}
      {made && !asking.length ? (
        <Button
          size="sm"
          variant="outline"
          onClick={() => void copy(toOutlines(read()), 'Breakdown')}
        >
          <CopyIcon aria-hidden /> Copy {made > 1 ? 'all' : 'it'}
        </Button>
      ) : null}
    </div>
  );
}
