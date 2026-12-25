// Small pieces shared by the layouts of a passage.
import { Skeleton } from '@/components/ui/skeleton';
import type { UnderlineStyle } from '@/lib/vidyut/cheda-store';
import type { Word } from '@/lib/vidyut/reading';
import { cn } from '@/lib/utils';
import { KIND } from '../kinds';

/** The line under a written word: a segment for each word in it, in the colour of its class; faint
 * until the AI has read it. */
export function Underline({
  words,
  look,
  read,
  waiting
}: {
  words: Word[];
  look: UnderlineStyle;
  read: boolean;
  /** The AI is on its way to it. */
  waiting: boolean;
}) {
  if (look === 'off') return null;
  const color = look === 'color';
  return (
    <span
      aria-hidden
      className={cn(
        'absolute inset-x-0.5 bottom-1 flex gap-[3px]',
        color ? 'h-[3px]' : 'h-[1.5px]'
      )}
    >
      {words.map((w) => (
        <i
          key={w.index}
          style={{ flexGrow: w.part.text.length }}
          className={cn(
            'h-full basis-0 rounded-full transition-[background-color,opacity] duration-500',
            color && w.analysis ? KIND[w.analysis.kind].dot : 'bg-muted-foreground/50',
            read ? 'opacity-90' : 'opacity-35',
            waiting && 'animate-pulse'
          )}
        />
      ))}
    </span>
  );
}

/** A word of the prose order that the text leaves to be understood. */
export function Supplied({ text }: { text: string }) {
  return (
    <span
      title="Understood, not in the text (supplied by AI)"
      className="text-muted-foreground/70 italic"
    >
      ({text})
    </span>
  );
}

export function Translation({ text, pending }: { text?: string; pending: boolean }) {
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
