// What one word is, for a panel: its base form, its grammar in plain words, its meaning here, and
// the dictionaries on it. Tables and derivation open on top of the panel, never in its place.
import { useState } from 'react';
import { ChevronDownIcon, GitBranchIcon } from 'lucide-react';
import { GrammarTerm } from '@/components/grammar/term-info';
import { Button } from '@/components/ui/button';
import type { PadaInfo } from '@/lib/vidyut/api';
import { useChedaPrefs } from '@/lib/vidyut/cheda-store';
import { padaFeatures, padaTags, showsOrigin } from '@/lib/vidyut/labels';
import type { Word } from '@/lib/vidyut/reading';
import { cn } from '@/lib/utils';
import { AiDot } from './ai';
import { DerivationProvider, useOpenDerivation } from './derivation';
import { DictionaryPanel } from './dictionary-panel';
import { FormsButton } from './forms-popover';
import { KIND } from './kinds';

/** Languages whose readers know the Hindi names of the cases better than the English ones. */
const HINDI_NAMES = new Set(['hi', 'mr', 'ne']);

export function WordDetails({
  word: w,
  onPick
}: {
  word: Word;
  /** Takes another analysis for the word; without it the others are only listed. */
  onPick?: (key: string) => void;
}) {
  // Its own provider: the derivation sheet is then a child of the panel, which stays open under it.
  return (
    <DerivationProvider>
      <div className="flex min-h-0 flex-col gap-3">
        <Heading word={w} />
        {w.analysis ? <Grammar analysis={w.analysis} /> : <Unanalysed word={w} />}
        <Others word={w} onPick={onPick} />
        <div
          className="h-px bg-linear-to-r from-transparent via-border to-transparent"
          aria-hidden
        />
        <DictionaryPanel key={`${w.id}-${w.analysis?.key}`} part={w.part} analysis={w.analysis} />
      </div>
    </DerivationProvider>
  );
}

function Heading({ word: w }: { word: Word }) {
  const open = useOpenDerivation();
  const a = w.analysis;
  const kind = a ? KIND[a.kind] : null;
  return (
    <div className="flex items-start justify-between gap-2">
      <div className="min-w-0">
        <p className="flex flex-wrap items-baseline gap-x-2.5 font-devanagari">
          <span className="text-2xl leading-snug font-bold">{w.part.text}</span>
          {w.gloss ? <span className="text-[15px] leading-snug text-iris">{w.gloss}</span> : null}
          {w.byAi ? <AiDot title="Chosen by AI from what the whole text says" /> : null}
        </p>
        {a ? (
          <p className="mt-0.5 flex flex-wrap items-baseline gap-x-1.5 font-devanagari text-[15px]">
            <span className="font-sans text-xs text-muted-foreground">
              {a.kind === 'tinanta' ? 'root' : 'base'}
            </span>
            <span className={cn('font-semibold', kind!.text)}>{a.lemma}</span>
            {showsOrigin(a) ? (
              <span className="text-xs text-muted-foreground">
                ← {a.dhatu} + <GrammarTerm term={a.krt!} />
              </span>
            ) : null}
          </p>
        ) : null}
      </div>
      {a ? (
        <div className="-mt-0.5 -mr-1 flex shrink-0 items-center">
          <FormsButton key={a.key} analysis={a} form={w.part.text} />
          {a.word ? (
            <Button
              variant="ghost"
              size="icon-sm"
              aria-label="How it is derived"
              title="How it is derived, rule by rule"
              className="text-muted-foreground/60 hover:text-primary"
              onClick={() =>
                open({
                  spec: a.word!,
                  form: w.part.text,
                  context: `${a.lemma} · ${padaTags(a) || kind!.label}`
                })
              }
            >
              <GitBranchIcon aria-hidden />
            </Button>
          ) : null}
        </div>
      ) : null}
    </div>
  );
}

/** The features side by side: the Sanskrit name, what it means, each explained on click. */
function Grammar({ analysis: a }: { analysis: PadaInfo }) {
  const { lang } = useChedaPrefs();
  const hindi = HINDI_NAMES.has(lang);
  const features = padaFeatures(a);
  return (
    <div className="flex flex-col gap-1">
      <dl className="flex flex-wrap gap-1.5">
        {features.map((f, i) => (
          <div
            key={f.term}
            className={cn(
              'min-w-0 flex-1 basis-24 rounded-xl px-2.5 py-1.5 ring-1',
              i === 0 ? KIND[a.kind].tile : 'bg-muted/50 ring-border/70'
            )}
          >
            <dt className="font-devanagari text-sm leading-snug font-semibold">
              <GrammarTerm term={f.term} label={f.sa} className="no-underline" />
            </dt>
            <dd
              className={cn(
                'text-xs leading-snug text-muted-foreground',
                hindi && 'font-devanagari'
              )}
            >
              {hindi ? f.hi : f.en}
            </dd>
          </div>
        ))}
      </dl>
      {a.kind !== 'avyaya' ? (
        <p className="px-0.5 font-devanagari text-[11px] text-muted-foreground/80">{padaTags(a)}</p>
      ) : null}
    </div>
  );
}

function Unanalysed({ word: w }: { word: Word }) {
  return (
    <p className="text-xs text-muted-foreground">
      {w.part.dictionary
        ? 'A dictionary headword the grammar does not generate (an indeclinable, a name, a phrase).'
        : 'Neither the dictionaries nor the grammar know this form: likely not the intended split.'}
    </p>
  );
}

/** What else the form can be. */
function Others({ word: w, onPick }: { word: Word; onPick?: (key: string) => void }) {
  const [open, setOpen] = useState(false);
  // Homonymous roots give the same form again and again: each stem and place once.
  const place = (a: PadaInfo) => `${a.lemma} ${padaTags(a)}`;
  const seen = new Set(w.analysis ? [place(w.analysis)] : []);
  const others = w.part.analyses.filter((a) => {
    if (seen.has(place(a))) return false;
    seen.add(place(a));
    return true;
  });
  if (!others.length) return null;
  return (
    <div className="-mt-1 flex flex-col gap-1">
      <button
        type="button"
        aria-expanded={open}
        onClick={() => setOpen((o) => !o)}
        className="inline-flex items-center gap-1 self-start rounded-md text-xs text-muted-foreground transition-colors hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none"
      >
        <ChevronDownIcon
          className={cn('size-3.5 transition-transform', !open && '-rotate-90')}
          aria-hidden
        />
        It could also be {others.length} other {others.length > 1 ? 'forms' : 'form'}
      </button>
      {open ? (
        <ul className="animate-surface flex max-h-28 flex-wrap gap-1 overflow-y-auto">
          {others.map((a) => {
            const text = (
              <>
                <span
                  className={cn('size-1.5 shrink-0 rounded-full', KIND[a.kind].dot)}
                  aria-hidden
                />
                <span className="font-semibold">{a.lemma}</span>
                <span className="text-muted-foreground">
                  {a.kind === 'avyaya' ? KIND.avyaya.label : padaTags(a)}
                </span>
              </>
            );
            const cls =
              'inline-flex items-center gap-1.5 rounded-lg border px-2 py-0.5 font-devanagari text-xs';
            return (
              <li key={a.key}>
                {onPick ? (
                  <button
                    type="button"
                    title="Read it as this"
                    onClick={() => onPick(a.key)}
                    className={cn(
                      cls,
                      'transition-colors hover:border-primary/50 hover:bg-primary/8 focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none'
                    )}
                  >
                    {text}
                  </button>
                ) : (
                  <span className={cls}>{text}</span>
                )}
              </li>
            );
          })}
        </ul>
      ) : null}
    </div>
  );
}
