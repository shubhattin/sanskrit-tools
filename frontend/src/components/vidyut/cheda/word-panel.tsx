// The panel of a word: which words the written chunk is made of, what the one shown is, and how else
// the chunk could split. One panel for the page, held to the word clicked; on a phone a sheet from
// below. Everything it opens (tables, derivations, dictionaries) opens on top and leaves it there.
import type { ReactNode } from 'react';
import { ChevronLeftIcon, ChevronRightIcon } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Popover, PopoverContent, PopoverTitle } from '@/components/ui/popover';
import { Sheet, SheetContent, SheetDescription, SheetTitle } from '@/components/ui/sheet';
import type { ChunkView, Word } from '@/lib/vidyut/reading';
import { useIsPhone } from '@/lib/use-media';
import { cn } from '@/lib/utils';
import { KIND } from '../kinds';
import { SplitChoices } from '../reading';
import { WordDetails } from '../word-details';
import type { Place } from './passage';

const isWord = (t: EventTarget | null | undefined) =>
  t instanceof Element && !!t.closest('[data-w]');

/** The element a word stands in: its place in the prose order, its own card, or its written chunk. */
export function elementOf(at: Place): HTMLElement | null {
  const chunk = `${at.passage}.${at.chunk}`;
  const find = (w: string, more: string) =>
    document.querySelector<HTMLElement>(`[data-w="${w}"]${more}`);
  return (
    (at.prose ? find(`${chunk}.${at.word}`, '[data-prose]') : null) ??
    find(`${chunk}.${at.word}`, ':not([data-prose])') ??
    find(chunk, '')
  );
}

export function WordPanel({
  at,
  chunk,
  onWord,
  onStep,
  onSplit,
  onAnalysis,
  onClose
}: {
  /** The word shown; null closes the panel. */
  at: Place | null;
  chunk: ChunkView | null;
  onWord: (word: number) => void;
  /** The word before / after this one in the text; absent at its ends. */
  onStep: { back?: () => void; on?: () => void };
  onSplit: (label: string) => void;
  onAnalysis: (key: string) => void;
  onClose: () => void;
}) {
  const phone = useIsPhone();
  const word = at ? (chunk?.words[at.word] ?? chunk?.words[0]) : undefined;
  const body =
    at && chunk && word ? (
      <Body
        chunk={chunk}
        word={word}
        onWord={onWord}
        onStep={onStep}
        onSplit={onSplit}
        onAnalysis={onAnalysis}
      />
    ) : null;
  const title = word ? word.part.text : 'Word';

  if (phone)
    return (
      <Sheet open={!!body} onOpenChange={(o) => !o && onClose()}>
        <SheetContent
          side="bottom"
          className="max-h-[82dvh] gap-0 overflow-y-auto overscroll-contain rounded-t-3xl p-4 pt-5"
        >
          <SheetTitle className="sr-only">{title}</SheetTitle>
          <SheetDescription className="sr-only">
            Its base form, grammar and meaning
          </SheetDescription>
          {body}
        </SheetContent>
      </Sheet>
    );
  return (
    <Popover
      open={!!body}
      onOpenChange={(open, details) => {
        if (open) return;
        // A click on another word moves the panel there; it does not close it first.
        const { reason, event: e } = details;
        const to = 'relatedTarget' in e ? (e.relatedTarget as Element | null) : null;
        if (reason === 'outside-press' && isWord(e.target)) return;
        if (reason === 'focus-out' && isWord(to)) return;
        onClose();
      }}
    >
      <PopoverContent
        anchor={() => (at ? elementOf(at) : null)}
        align="start"
        sideOffset={10}
        collisionPadding={10}
        // Under the word (or over it), never across the line being read; it scrolls if short.
        collisionAvoidance={{ side: 'flip', align: 'shift', fallbackAxisSide: 'none' }}
        finalFocus={() => (at ? elementOf(at) : null)}
        className="surface-raised max-h-[min(var(--available-height),40rem)] w-[26rem] max-w-[calc(100vw-1rem)] gap-0 overflow-y-auto overscroll-contain rounded-2xl p-3.5"
      >
        <PopoverTitle className="sr-only">{title}</PopoverTitle>
        {body}
      </PopoverContent>
    </Popover>
  );
}

function Body({
  chunk,
  word,
  onWord,
  onStep,
  onSplit,
  onAnalysis
}: {
  chunk: ChunkView;
  word: Word;
  onWord: (word: number) => void;
  onStep: { back?: () => void; on?: () => void };
  onSplit: (label: string) => void;
  onAnalysis: (key: string) => void;
}) {
  return (
    <div className="flex flex-col gap-3">
      <div className="flex items-center gap-1 max-sm:pr-9">
        <div className="flex min-w-0 flex-1 flex-wrap items-center gap-1">
          {chunk.words.length > 1 ? (
            chunk.words.map((w, i) => (
              <WordTab key={w.id} word={w} first={i === 0} on={w === word} onClick={onWord} />
            ))
          ) : (
            <span className="font-devanagari text-xs text-muted-foreground">{chunk.chunk}</span>
          )}
        </div>
        <Step label="Previous word" onClick={onStep.back}>
          <ChevronLeftIcon aria-hidden />
        </Step>
        <Step label="Next word" onClick={onStep.on}>
          <ChevronRightIcon aria-hidden />
        </Step>
      </div>
      <div key={`${chunk.chunk}-${word.id}`} className="animate-surface">
        <WordDetails word={word} onPick={onAnalysis} />
      </div>
      {chunk.readings.length > 1 ? (
        <section aria-label="Ways to split it" className="flex flex-col gap-1.5 border-t pt-2.5">
          <p className="text-[11px] text-muted-foreground">
            Ways to split <span className="font-devanagari text-foreground/80">{chunk.chunk}</span>
          </p>
          <SplitChoices view={chunk} onSelect={onSplit} />
        </section>
      ) : null}
    </div>
  );
}

function Step({
  label,
  onClick,
  children
}: {
  label: string;
  onClick?: () => void;
  children: ReactNode;
}) {
  return (
    <Button
      variant="ghost"
      size="icon-sm"
      aria-label={label}
      title={label}
      disabled={!onClick}
      onClick={onClick}
      className="text-muted-foreground"
    >
      {children}
    </Button>
  );
}

/** One of the chunk's words: अशोच्यान् + अन्वशोचः + त्वम्. */
function WordTab({
  word: w,
  first,
  on,
  onClick
}: {
  word: Word;
  first: boolean;
  on: boolean;
  onClick: (word: number) => void;
}) {
  return (
    <span className="inline-flex items-center gap-1">
      {first ? null : <span className="text-xs text-muted-foreground/60">+</span>}
      <button
        type="button"
        aria-pressed={on}
        onClick={() => onClick(w.index)}
        className={cn(
          'inline-flex items-center gap-1.5 rounded-lg px-2 py-0.5 font-devanagari text-[15px] leading-relaxed ring-1 transition-colors focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none',
          on
            ? 'bg-primary/12 font-semibold ring-primary/40'
            : 'text-foreground/80 ring-border/70 hover:bg-muted'
        )}
      >
        <span
          className={cn(
            'size-1.5 rounded-full',
            w.analysis ? KIND[w.analysis.kind].dot : 'bg-muted-foreground/50'
          )}
          aria-hidden
        />
        {w.part.text}
      </button>
    </span>
  );
}
