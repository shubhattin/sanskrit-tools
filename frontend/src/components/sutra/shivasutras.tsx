import { useQuery } from '@tanstack/react-query';
import { ChevronRightIcon } from 'lucide-react';
import { Collapsible, CollapsibleContent, CollapsibleTrigger } from '@/components/ui/collapsible';
import { ErrorNote, LoadingBlock } from '@/components/vidyut/controls';
import { shivasutrasQuery, type Shivasutra } from '@/lib/ashtadhyayi';
import { devaNum } from '@/lib/vidyut/labels';
import { AshtaText } from './ashta-text';
import { ChantButton, ChantError, useChant, type Chant } from './chant';

const clip = (num: number) => ({ adhyaya: 0, pada: 0, num });

/** The 14 Māheśvara sūtras: chant, Kāśikā and Vyākhyā. */
export function Shivasutras() {
  const q = useQuery(shivasutrasQuery());
  const chant = useChant();
  if (q.isPending) return <LoadingBlock rows={7} label="Loading the Śivasūtras" />;
  if (q.isError) return <ErrorNote error={q.error} />;
  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
        <ChantButton chant={chant} clip={clip(0)} name="the 14 Śivasūtras">
          Chant all 14
        </ChantButton>
        <p className="max-w-xl text-sm text-muted-foreground">
          The sounds of Sanskrit in the order Pāṇini’s grammar uses. The last consonant of each
          sūtra (in amber) is only a marker: a sound with a later marker names all the sounds
          between them, a pratyāhāra.
        </p>
        <ChantError chant={chant} clip={clip(0)} />
      </div>
      <ol className="grid grid-cols-1 items-start gap-2 lg:grid-cols-2">
        {q.data.map((s) => (
          <li key={s.id}>
            <ShivasutraCard s={s} chant={chant} />
          </li>
        ))}
      </ol>
      <Credit />
    </div>
  );
}

function ShivasutraCard({ s, chant }: { s: Shivasutra; chant: Chant }) {
  const c = clip(Number(s.id));
  return (
    <article className="flex flex-col gap-2 rounded-xl border bg-card p-3 sm:p-4">
      <div className="flex items-center gap-3">
        <span className="w-6 shrink-0 text-center font-devanagari text-sm text-muted-foreground">
          {devaNum(Number(s.id))}
        </span>
        <h2 className="min-w-0 flex-1 font-devanagari text-2xl font-semibold">
          {/* The marker: the final consonant and its virāma. */}
          {s.sutra.slice(0, -2)}
          <span className="text-amber-600 dark:text-amber-400">{s.sutra.slice(-2)}</span>
        </h2>
        <ChantButton chant={chant} clip={c} name={s.sutra} />
      </div>
      <ChantError chant={chant} clip={c} />
      <div className="flex flex-col gap-1 border-t pt-2">
        <Explanation label="Kāśikā" deva="काशिका" text={s.kashika} />
        <Explanation label="Vyākhyā" deva="व्याख्या" text={s.vyakhya} />
      </div>
    </article>
  );
}

function Explanation({ label, deva, text }: { label: string; deva: string; text: string }) {
  if (!text.trim()) return null;
  return (
    <Collapsible>
      <CollapsibleTrigger className="group flex w-full items-center gap-1.5 rounded-md py-1 text-left text-sm font-medium text-muted-foreground hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none">
        <ChevronRightIcon
          className="size-4 shrink-0 transition-transform group-data-panel-open:rotate-90"
          aria-hidden
        />
        {label} <span className="font-devanagari text-xs">{deva}</span>
      </CollapsibleTrigger>
      <CollapsibleContent className="pt-1 pb-2 pl-5.5">
        <AshtaText text={text} />
      </CollapsibleContent>
    </Collapsible>
  );
}

export function Credit() {
  return (
    <p className="text-xs text-muted-foreground">
      Text and recordings from{' '}
      <a
        href="https://ashtadhyayi.com/"
        target="_blank"
        rel="noreferrer"
        className="font-medium text-foreground underline underline-offset-2"
      >
        ashtadhyayi.com
      </a>
      .
    </p>
  );
}
