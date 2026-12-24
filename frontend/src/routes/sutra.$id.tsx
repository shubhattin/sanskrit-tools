import { useState, type ReactNode } from 'react';
import { Link, createFileRoute } from '@tanstack/react-router';
import { useQuery } from '@tanstack/react-query';
import { ArrowLeftIcon, ArrowRightIcon } from 'lucide-react';
import { sutraQuery } from '@/lib/api/client';
import type { ChantClip } from '@/lib/ashtadhyayi';
import { buttonVariants } from '@/components/ui/button';
import { Skeleton } from '@/components/ui/skeleton';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs';
import { Empty, EmptyDescription, EmptyHeader, EmptyTitle } from '@/components/ui/empty';
import { ChantButton, ChantError, useChant } from '@/components/sutra/chant';
import { EntrySenses } from '@/components/dict/entry';
import { GrammarTerm, NewTabRouteIcon, TermInfoIcon } from '@/components/grammar/term-info';
import type { DictEntries, Entry, Sutra } from '@/lib/api/types';
import { lookupGrammarTerm } from '@/lib/grammar-terms';
import { cn } from '@/lib/utils';

export const Route = createFileRoute('/sutra/$id')({
  component: SutraDetailPage
});

function SutraDetailPage() {
  const { id } = Route.useParams();
  const detail = useQuery(sutraQuery(id));
  // The commentary being read stays open from one sūtra to the next.
  const [picked, setPicked] = useState<string | null>(null);

  if (detail.isPending) {
    return (
      <div className="flex flex-col gap-5" role="status" aria-label="Loading sūtra">
        <Skeleton className="h-5 w-32" />
        <Skeleton className="h-64 rounded-3xl" />
        <Skeleton className="h-48 rounded-2xl" />
      </div>
    );
  }

  if (detail.isError) {
    return (
      <Empty>
        <EmptyHeader>
          <EmptyTitle>Sūtra not found</EmptyTitle>
          <EmptyDescription>{detail.error.message}</EmptyDescription>
        </EmptyHeader>
        <Link
          to="/sutra"
          search={{}}
          className={buttonVariants({ variant: 'outline', size: 'sm' })}
        >
          All sūtras
        </Link>
      </Empty>
    );
  }

  const { sutra, prev, next, commentaries } = detail.data;
  const slugs = commentaries.map((c) => c.dictionary.slug);
  const open = picked && slugs.includes(picked) ? picked : slugs[0];
  return (
    <div className="flex flex-col gap-6">
      <nav aria-label="Breadcrumb" className="text-sm text-muted-foreground">
        <Link
          to="/sutra"
          search={{}}
          className="underline-offset-4 hover:text-foreground hover:underline"
        >
          Sūtras
        </Link>
        <span aria-hidden> / </span>
        <span className="tabular-nums">{sutra.id}</span>
      </nav>
      <SutraHero sutra={sutra} prev={prev ?? null} next={next ?? null} />
      {commentaries.length === 0 ? (
        <Empty>
          <EmptyHeader>
            <EmptyTitle>No commentaries indexed</EmptyTitle>
            <EmptyDescription>No commentary entries reference this sūtra yet.</EmptyDescription>
          </EmptyHeader>
        </Empty>
      ) : (
        <section aria-labelledby="commentaries">
          <h2 id="commentaries" className="mb-3 flex items-center gap-1 text-lg font-semibold">
            Commentaries
            <TermInfoIcon term="व्याख्या" />
          </h2>
          <Tabs value={open} onValueChange={(v) => setPicked(String(v))} className="w-full gap-4">
            <TabsList className="max-w-full flex-wrap justify-start gap-1.5 rounded-none bg-transparent p-0 group-data-horizontal/tabs:h-auto">
              {commentaries.map((c) => (
                <TabsTrigger
                  key={c.dictionary.slug}
                  value={c.dictionary.slug}
                  title={c.dictionary.name}
                  className="h-8 flex-none rounded-full border-border bg-card/60 px-3 text-muted-foreground hover:border-primary/40 data-active:border-primary/40 data-active:bg-primary/12 data-active:text-primary dark:data-active:border-primary/40 dark:data-active:bg-primary/15 dark:data-active:text-primary"
                >
                  {c.dictionary.short_name}
                  <span className="text-xs tabular-nums opacity-65">{c.entries.length}</span>
                </TabsTrigger>
              ))}
            </TabsList>
            {commentaries.map((c) => (
              <TabsContent key={c.dictionary.slug} value={c.dictionary.slug}>
                <Commentary work={c} sutra={sutra.text} />
              </TabsContent>
            ))}
          </Tabs>
        </section>
      )}
    </div>
  );
}

function SutraHero({
  sutra,
  prev,
  next
}: {
  sutra: Sutra;
  prev: string | null;
  next: string | null;
}) {
  return (
    <section className="hero-card rounded-3xl p-3 pb-8 text-center sm:p-4 sm:pb-10">
      <div className="grid grid-cols-[1fr_auto_1fr] items-center gap-2">
        <SutraStep id={prev} label="Previous sūtra" className="justify-self-start">
          <ArrowLeftIcon aria-hidden />
          <span className="tabular-nums">{prev}</span>
        </SutraStep>
        <span className="rounded-full bg-primary/12 px-3 py-1 text-sm font-semibold text-primary tabular-nums">
          {sutra.id}
        </span>
        <SutraStep id={next} label="Next sūtra" className="justify-self-end">
          <span className="tabular-nums">{next}</span>
          <ArrowRightIcon aria-hidden />
        </SutraStep>
      </div>
      {/* Keyed: moving to another sūtra replays the entrance and stops the chant. */}
      <div key={sutra.id} className="animate-surface mt-6 flex flex-col items-center gap-3 px-2">
        <h1 lang="sa" className="deva-display text-3xl sm:text-5xl">
          {sutra.text}
        </h1>
        <p className="flex flex-wrap items-center justify-center gap-x-2 text-sm text-muted-foreground">
          <GrammarTerm term="अध्यायः" label={`Adhyāya ${sutra.adhyaya}`} side="bottom" />
          <span aria-hidden>·</span>
          <GrammarTerm term="पादः" label={`Pāda ${sutra.pada}`} side="bottom" />
          <span aria-hidden>·</span>
          <GrammarTerm term="सूत्रम्" label={`Sūtra ${sutra.num}`} side="bottom" />
        </p>
        <SutraChant
          clip={{ adhyaya: sutra.adhyaya, pada: sutra.pada, num: sutra.num }}
          text={sutra.text}
        />
      </div>
    </section>
  );
}

function SutraStep({
  id,
  label,
  className,
  children
}: {
  /** Null at either end of the Aṣṭādhyāyī. */
  id: string | null;
  label: string;
  className: string;
  children: ReactNode;
}) {
  if (!id) return <span />;
  return (
    <Link
      to="/sutra/$id"
      params={{ id }}
      resetScroll={false}
      aria-label={`${label}: ${id}`}
      className={cn(
        buttonVariants({ variant: 'ghost' }),
        'rounded-full text-muted-foreground hover:bg-primary/8 hover:text-primary dark:hover:bg-primary/12',
        className
      )}
    >
      {children}
    </Link>
  );
}

/** One work on the sūtra. */
function Commentary({
  work: { dictionary, entries },
  sutra
}: {
  work: DictEntries;
  sutra: string;
}) {
  // Most works have one entry, headed by the sūtra itself: that is on the page already.
  const only = entries.length === 1 && entries[0]!.headword === sutra ? entries[0]! : null;
  const terms = dictionary.slug === 'sutrartha-en' ? labelsIn(entries) : [];
  return (
    <div className="animate-surface rounded-2xl border bg-card shadow-(--elevation-1)">
      <header className="flex min-h-12 flex-wrap items-center gap-x-1 gap-y-0.5 border-b px-4 py-2 sm:px-6">
        <h3 className="text-sm font-medium text-muted-foreground">{dictionary.name}</h3>
        <TermInfoIcon term={dictionary.short_name} />
        {only ? <EntryTab id={only.id} className="ml-auto" /> : null}
      </header>
      <div className="flex flex-col gap-6 px-4 py-4 sm:px-6 sm:py-5">
        {entries.map((entry) => (
          <article key={entry.id} className="flex flex-col gap-1.5">
            {only ? null : (
              <h4 className="flex items-center gap-1 font-devanagari text-lg font-semibold">
                {entry.headword}
                <EntryTab id={entry.id} />
              </h4>
            )}
            <EntrySenses senses={entry.senses} />
          </article>
        ))}
      </div>
      {terms.length > 0 ? (
        <p className="flex flex-wrap items-baseline gap-x-3 gap-y-1 border-t px-4 py-3 text-sm text-muted-foreground sm:px-6">
          <span className="text-xs">What the labels mean</span>
          {terms.map((term) => (
            <GrammarTerm key={term} term={term} className="font-devanagari" />
          ))}
        </p>
      ) : null}
    </div>
  );
}

function EntryTab({ id, className }: { id: number; className?: string }) {
  return (
    <NewTabRouteIcon
      to="/entry/$id"
      params={{ id: String(id) }}
      preload={false}
      label="Open full entry in new tab"
      className={className}
    />
  );
}

/** The glossary terms an analysis of the sūtra uses: its bold labels and the kind of sūtra. */
function labelsIn(entries: Pick<Entry, 'senses'>[]): string[] {
  const html = entries.flatMap((e) => e.senses).join('');
  const labels = [...html.matchAll(/<b>([^<]+)<\/b>/g)].map((m) => m[1]!);
  const kinds = /<b>सूत्रप्रकारः<\/b>([^<]*)/.exec(html)?.[1]?.split(/[,·()]/) ?? [];
  const terms = [...labels, ...kinds].map((t) => t.trim()).filter((t) => lookupGrammarTerm(t));
  return [...new Set(terms)];
}

function SutraChant({ clip, text }: { clip: ChantClip; text: string }) {
  const chant = useChant();
  return (
    <div className="mt-1 flex flex-col items-center gap-1.5">
      <ChantButton
        chant={chant}
        clip={clip}
        name={text}
        className="border-primary/30 bg-card/70 text-primary hover:border-primary/50 hover:bg-primary/10 hover:text-primary dark:border-primary/30 dark:bg-card/70 dark:hover:bg-primary/15"
      >
        Listen
      </ChantButton>
      <ChantError chant={chant} clip={clip} />
    </div>
  );
}
