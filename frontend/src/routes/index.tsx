import { useEffect, useState, type ReactNode } from 'react';
import { Link, createFileRoute, useNavigate } from '@tanstack/react-router';
import { useQuery } from '@tanstack/react-query';
import {
  ArrowRightIcon,
  BookOpenTextIcon,
  LibraryBigIcon,
  ScanTextIcon,
  ScrollTextIcon,
  SearchXIcon,
  SparklesIcon,
  SproutIcon,
  TableIcon,
  type LucideIcon
} from 'lucide-react';
import { searchString } from '@/lib/search-params';
import { dictionariesQuery, searchQuery } from '@/lib/api/client';
import type {
  Dictionary,
  DictionaryHits,
  FormAnalysis,
  SearchMode,
  SearchResponse
} from '@/lib/api/types';
import {
  isEveryPrimary,
  resolveSelectedSlugs,
  selectAllPrimary,
  setSearchPrefs,
  useSearchPrefs,
  type SearchPrefs
} from '@/lib/search-prefs';
import { SearchBar } from '@/components/dict/search-bar';
import { DictionaryGroupCard } from '@/components/dict/entry';
import { FormParadigmDialog, ParadigmSourceBadge } from '@/components/dict/paradigm';
import { selectionLabel } from '@/components/dict/filter';
import { KIND_ACCENT } from '@/components/dict/kind';
import { GrammarTerm, TermInfoIcon } from '@/components/grammar/term-info';
import { Button } from '@/components/ui/button';
import { Skeleton } from '@/components/ui/skeleton';
import {
  Empty,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle
} from '@/components/ui/empty';
import { GrammarCard } from '@/components/vidyut/grammar-card';
import { cn } from '@/lib/utils';

interface SearchSearch {
  q?: string;
  mode?: SearchMode;
}

export const Route = createFileRoute('/')({
  validateSearch: (search: Record<string, unknown>): SearchSearch => ({
    q: searchString(search.q),
    mode: search.mode === 'en' ? 'en' : search.mode === 'sa' ? 'sa' : undefined
  }),
  component: SearchPage
});

function SearchPage() {
  const search = Route.useSearch();
  const navigate = useNavigate();
  const q = (search.q ?? '').trim();
  const mode: SearchMode = search.mode ?? 'sa';
  const prefs = useSearchPrefs();

  const dictsQuery = useQuery(dictionariesQuery());
  const dictionaries = dictsQuery.data ?? [];
  // Until the list loads, send the stored slugs as is (the API ignores unknown ones).
  const selected = dictsQuery.data
    ? resolveSelectedSlugs(prefs, dictsQuery.data)
    : prefs.dicts === 'all'
      ? []
      : prefs.dicts;
  const isAll = prefs.dicts === 'all' || isEveryPrimary(selected, dictionaries);

  const result = useQuery({
    ...searchQuery({
      q,
      mode,
      // Always named: without `dicts` the API also searches sūtra commentaries and dhātu works.
      dicts: selected.join(',') || undefined,
      forms: prefs.forms
    }),
    // 'all' needs the list to know which works are dictionaries (unless it failed to load).
    enabled: q.length > 0 && (selected.length > 0 || dictsQuery.isError)
  });

  const go = (next: { q: string; mode: SearchMode }) =>
    void navigate({
      to: '/',
      search: { q: next.q || undefined, mode: next.mode === 'sa' ? undefined : next.mode }
    });

  const bar = (
    <SearchBar
      value={{ q: search.q ?? '', mode }}
      dictionaries={dictionaries}
      selected={selected}
      prefs={prefs}
      autoFocus={q.length === 0}
      onSubmit={go}
    />
  );

  if (q.length === 0) {
    return <Landing bar={bar} dictionaries={dictsQuery.data} selected={selected} />;
  }

  return (
    <div className="grid gap-5 lg:grid-cols-[13rem_minmax(0,1fr)] lg:gap-x-10">
      <div className="relative z-[35] lg:col-start-2">{bar}</div>
      {result.isPending ? (
        <ResultsSkeleton />
      ) : result.isError ? (
        <div className="lg:col-start-2">
          <QueryError message={result.error.message} onRetry={() => void result.refetch()} />
        </div>
      ) : (
        <Results
          q={q}
          mode={mode}
          data={result.data}
          prefs={prefs}
          isAll={isAll}
          onSearchAll={() => selectAllPrimary(selected, dictionaries)}
          onPick={(chip) => go({ q: chip, mode: 'sa' })}
        />
      )}
    </div>
  );
}

/* ───────────────────────────── Landing ───────────────────────────── */

const EXAMPLES: { q: string; mode?: 'en' }[] = [
  { q: 'अग्नि' },
  { q: 'धर्म' },
  { q: 'गच्छति' },
  { q: 'water', mode: 'en' },
  { q: 'victory', mode: 'en' }
];

function Landing({
  bar,
  dictionaries,
  selected
}: {
  bar: ReactNode;
  dictionaries: Dictionary[] | undefined;
  selected: string[];
}) {
  return (
    <div className="flex flex-col gap-12 pb-4 sm:gap-16">
      {/* Above the cards below: the suggestions hang out of this section. */}
      <section className="relative isolate z-20 flex flex-col items-center pt-11 text-center sm:pt-16">
        <VarnamalaArch />
        <h1
          lang="sa"
          className="hero-title deva-display animate-in pt-[0.28em] text-6xl duration-700 fade-in-0 slide-in-from-bottom-2 sm:text-7xl lg:text-8xl"
        >
          शब्दकोशः
        </h1>
        <p className="mt-1 max-w-xl text-base text-balance text-foreground/80">
          Sanskrit dictionaries, sūtras, verbal roots and grammar in one place.
        </p>
        <LibraryStats dictionaries={dictionaries} />
        <div className="relative z-[35] mt-7 w-full max-w-3xl text-left">{bar}</div>
        <ul
          aria-label="Example searches"
          className="mt-4 flex flex-wrap items-center justify-center gap-1.5"
        >
          {EXAMPLES.map(({ q, mode }) => (
            <li key={q}>
              <Link
                to="/"
                search={{ q, mode }}
                preload={false}
                className="inline-flex h-8 items-center rounded-full px-3 font-devanagari text-sm text-muted-foreground ring-1 ring-border transition-colors ring-inset hover:bg-primary/8 hover:text-primary hover:ring-primary/40 focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none"
              >
                {q}
              </Link>
            </li>
          ))}
        </ul>
      </section>
      <Workspace dictionaries={dictionaries} selected={selected} />
    </div>
  );
}

/** `42 works · 5 languages · 912k entries`, counted from the list. */
function LibraryStats({ dictionaries }: { dictionaries: Dictionary[] | undefined }) {
  const languages = new Set(dictionaries?.flatMap((d) => [d.src_lang, d.tgt_lang]));
  const entries = dictionaries?.reduce((n, d) => n + d.entry_count, 0) ?? 0;
  return (
    // Its height is kept while the list loads.
    <p className="mt-2 min-h-5 text-sm text-muted-foreground tabular-nums">
      {dictionaries?.length ? (
        <span className="animate-in duration-500 fade-in-0">
          {dictionaries.length} works · {languages.size} languages · {Math.floor(entries / 1000)}k
          entries
        </span>
      ) : null}
    </p>
  );
}

/** अ to ह. */
const VARNAMALA = [
  'अ',
  'आ',
  'इ',
  'ई',
  'उ',
  'ऊ',
  'ऋ',
  'ॠ',
  'ऌ',
  'ए',
  'ऐ',
  'ओ',
  'औ',
  'अं',
  'अः',
  ...'कखगघङचछजझञटठडढणतथदधनपफबभमयरलवशषसह'
];

/** The varṇamālā as an arch over the title, अ on the left to ह on the right, in a soft light. */
function VarnamalaArch() {
  return (
    <div
      aria-hidden
      className="pointer-events-none absolute -inset-x-3 -top-5 -z-10 h-[32rem] overflow-hidden [mask-image:linear-gradient(to_bottom,black_60%,transparent)] sm:-inset-x-6 sm:-top-8"
    >
      <div className="absolute -top-24 left-1/2 size-[42rem] -translate-x-[62%] bg-[radial-gradient(closest-side,oklch(from_var(--primary)_l_c_h/0.13),transparent)]" />
      <div className="absolute -top-16 left-1/2 size-[34rem] -translate-x-[22%] bg-[radial-gradient(closest-side,oklch(from_var(--saffron)_l_c_h/0.13),transparent)]" />
      <svg
        viewBox="-400 -400 800 400"
        className="absolute top-2 left-1/2 h-[25rem] w-[50rem] -translate-x-1/2 [mask-image:linear-gradient(to_bottom,black_20%,transparent_88%)] fill-primary font-devanagari opacity-45"
      >
        <g className="fill-none stroke-primary/40" strokeWidth="1">
          <circle r="396" />
          <circle r="358" />
        </g>
        {VARNAMALA.map((letter, i) => (
          <text
            key={letter}
            transform={`rotate(${-90 + ((i + 0.5) * 180) / VARNAMALA.length}) translate(0 -369)`}
            textAnchor="middle"
            fontSize="17"
          >
            {letter}
          </text>
        ))}
      </svg>
    </div>
  );
}

const WORKSPACE: {
  to: '/dict' | '/sutra' | '/dhatu' | '/vidyut';
  title: string;
  deva: string;
  text: string;
  icon: LucideIcon;
  tile: string;
}[] = [
  {
    to: '/dict',
    title: 'Dictionary Library',
    deva: 'कोशसङ्ग्रहः',
    text: 'Browse every dictionary in book order and choose the ones to search.',
    icon: LibraryBigIcon,
    tile: 'bg-primary/10 text-primary ring-primary/20'
  },
  {
    to: '/sutra',
    title: 'Aṣṭādhyāyī',
    deva: 'अष्टाध्यायी',
    text: '3,983 sūtras with traditional commentaries, chant, Śivasūtras and pratyāhāras.',
    icon: ScrollTextIcon,
    tile: 'bg-sky-500/10 text-sky-700 ring-sky-500/20 dark:text-sky-300'
  },
  {
    to: '/dhatu',
    title: 'Dhātupāṭha',
    deva: 'धातुपाठः',
    text: '2,259 verbal roots with their conjugations, kṛdantas and the dhātu works.',
    icon: SproutIcon,
    tile: 'bg-saffron/12 text-saffron ring-saffron/25'
  },
  {
    to: '/vidyut',
    title: 'Grammar & Reading Tools',
    deva: 'व्याकरणम्',
    text: 'Read a verse word by word, join and split sandhi, find a meter, derive any form.',
    icon: ScanTextIcon,
    tile: 'bg-iris/10 text-iris ring-iris/20'
  }
];

function Workspace({
  dictionaries,
  selected
}: {
  dictionaries: Dictionary[] | undefined;
  selected: string[];
}) {
  return (
    <ul className="grid grid-cols-1 gap-3 sm:grid-cols-2 sm:gap-4 lg:grid-cols-4">
      {WORKSPACE.map((c) => (
        <li
          key={c.to}
          className="card-interactive group relative isolate flex gap-4 rounded-2xl border bg-card/85 p-4 has-[a:focus-visible]:ring-2 has-[a:focus-visible]:ring-ring sm:flex-col sm:p-5"
        >
          <span
            className={cn(
              'grid size-11 shrink-0 place-items-center rounded-xl ring-1 transition-transform duration-300 ring-inset group-hover:scale-105',
              c.tile
            )}
          >
            <c.icon className="size-5" aria-hidden />
          </span>
          <div className="flex min-w-0 flex-1 flex-col">
            <h2 className="flex items-center gap-1 text-base leading-snug font-semibold">
              {/* The link covers the card; the ⓘ below stays above it. */}
              <Link to={c.to} search={{}} className="outline-none after:absolute after:inset-0">
                {c.title}
              </Link>
              <ArrowRightIcon
                className="size-4 -translate-x-1 text-primary opacity-0 transition-[opacity,translate] group-hover:translate-x-0 group-hover:opacity-100"
                aria-hidden
              />
            </h2>
            <div className="flex min-h-6 items-center gap-0.5 text-sm text-muted-foreground">
              <span lang="sa" className="font-devanagari">
                {c.deva}
              </span>
              <TermInfoIcon term={c.deva} side="bottom" className="relative z-10" />
            </div>
            <p className="mt-1.5 text-sm leading-relaxed text-pretty text-muted-foreground">
              {c.text}
            </p>
            {c.to === '/dict' ? (
              <p className="mt-2 flex min-h-5 items-center gap-1.5 text-xs font-medium text-primary sm:mt-auto sm:pt-3">
                {dictionaries ? (
                  <>
                    <span className="size-1.5 rounded-full bg-primary" aria-hidden />
                    <span>Searching {selectionLabel(selected, dictionaries)}</span>
                  </>
                ) : null}
              </p>
            ) : null}
          </div>
        </li>
      ))}
    </ul>
  );
}

/* ───────────────────────────── Results ───────────────────────────── */

function ResultsSkeleton() {
  return (
    <>
      <div className="hidden flex-col gap-2 lg:col-start-1 lg:row-span-2 lg:row-start-1 lg:flex">
        {Array.from({ length: 5 }).map((_, i) => (
          <Skeleton key={i} className="h-7 rounded-lg" />
        ))}
      </div>
      <div className="flex flex-col gap-4 lg:col-start-2" aria-label="Loading results">
        <Skeleton className="h-5 w-56" />
        <Skeleton className="h-64 rounded-2xl" />
        <Skeleton className="h-48 rounded-2xl" />
      </div>
    </>
  );
}

function QueryError({ message, onRetry }: { message: string; onRetry: () => void }) {
  return (
    <Empty>
      <EmptyHeader>
        <EmptyMedia variant="icon">
          <SearchXIcon aria-hidden />
        </EmptyMedia>
        <EmptyTitle>Search failed</EmptyTitle>
        <EmptyDescription>{message}</EmptyDescription>
      </EmptyHeader>
      <Button variant="outline" size="sm" onClick={onRetry}>
        Retry
      </Button>
    </Empty>
  );
}

function Results({
  q,
  mode,
  data,
  prefs,
  isAll,
  onSearchAll,
  onPick
}: {
  q: string;
  mode: SearchMode;
  data: SearchResponse;
  prefs: SearchPrefs;
  isAll: boolean;
  onSearchAll: () => void;
  onPick: (chip: string) => void;
}) {
  const groups = data.groups as DictionaryHits[];
  const totalHits = groups.reduce((n, g) => n + g.total, 0);
  const nothingFound = groups.length === 0 && data.forms.length === 0;
  const active = useActiveSection(groups.map((g) => `dict-${g.dictionary.slug}`));

  return (
    <>
      <aside
        aria-label="Dictionaries with hits"
        className="hidden lg:col-start-1 lg:row-span-2 lg:row-start-1 lg:block"
      >
        {groups.length > 0 ? (
          <nav className="sticky top-20 flex max-h-[calc(100dvh-6rem)] flex-col overflow-y-auto">
            <p className="pb-2 pl-3.5 text-xs font-medium text-muted-foreground">Found in</p>
            {groups.map((g) => (
              <SectionLink
                key={g.dictionary.slug}
                g={g}
                active={active === `dict-${g.dictionary.slug}`}
              />
            ))}
          </nav>
        ) : null}
      </aside>

      <div className="flex min-w-0 flex-col gap-4 lg:col-start-2">
        <div
          className="flex flex-wrap items-center gap-x-3 gap-y-1 text-sm text-muted-foreground"
          role="status"
        >
          {totalHits > 0 ? (
            <span>
              <strong className="text-foreground tabular-nums">{totalHits}</strong>{' '}
              {totalHits === 1 ? 'hit' : 'hits'} in{' '}
              <strong className="text-foreground tabular-nums">{groups.length}</strong>{' '}
              {groups.length === 1 ? 'work' : 'works'} for{' '}
              <span className="font-devanagari font-semibold text-foreground">{q}</span>
              {mode === 'en' ? ' in English' : null}
            </span>
          ) : (
            <span>
              No dictionary entries for{' '}
              <span className="font-devanagari font-semibold text-foreground">{q}</span>
            </span>
          )}
          {data.slp1.length > 0 ? (
            <span className="font-mono text-xs opacity-75" title="In SLP1 transliteration">
              {data.slp1.join(' · ')}
            </span>
          ) : null}
        </div>

        {groups.length > 1 ? <MobileSectionStrip groups={groups} active={active} /> : null}

        {data.forms.length > 0 ? (
          <FormsCard forms={data.forms as FormAnalysis[]} />
        ) : mode === 'sa' ? (
          <GrammarCard q={q} onPick={onPick} />
        ) : null}

        {nothingFound ? (
          <Empty className="rounded-2xl border border-dashed">
            <EmptyHeader>
              <EmptyMedia variant="icon">
                <BookOpenTextIcon aria-hidden />
              </EmptyMedia>
              <EmptyTitle>No entries found</EmptyTitle>
              <EmptyDescription>
                Try another spelling (Devanagari, IAST or SLP1), widen the dictionaries, or switch
                to English mode.
              </EmptyDescription>
            </EmptyHeader>
            {data.did_you_mean.length > 0 ? (
              <div className="flex flex-wrap items-center justify-center gap-2">
                <span className="text-sm text-muted-foreground">Did you mean</span>
                {data.did_you_mean.map((chip) => (
                  <Button
                    key={chip}
                    variant="outline"
                    size="sm"
                    className="rounded-full font-devanagari"
                    onClick={() => onPick(chip)}
                  >
                    {chip}
                  </Button>
                ))}
              </div>
            ) : null}
            <div className="flex flex-wrap justify-center gap-2">
              {mode === 'sa' && !prefs.forms ? (
                <Button
                  size="sm"
                  variant="secondary"
                  onClick={() => setSearchPrefs({ forms: true })}
                >
                  <SparklesIcon aria-hidden /> Look up inflected forms
                </Button>
              ) : null}
              {!isAll ? (
                <Button size="sm" variant="secondary" onClick={onSearchAll}>
                  <LibraryBigIcon aria-hidden /> Search all dictionaries
                </Button>
              ) : null}
            </div>
          </Empty>
        ) : (
          <div className="animate-surface flex flex-col gap-5">
            {groups.map((g) => (
              <DictionaryGroupCard
                key={g.dictionary.slug}
                dictionary={g.dictionary}
                entries={g.entries}
                total={g.total}
              />
            ))}
          </div>
        )}
      </div>
    </>
  );
}

/** Which result section is currently at the top of the viewport. */
function useActiveSection(ids: string[]): string | null {
  const key = ids.join(',');
  const [active, setActive] = useState<string | null>(null);
  useEffect(() => {
    const list = key ? key.split(',') : [];
    if (list.length === 0) return;
    const visible = new Map<string, boolean>();
    const obs = new IntersectionObserver(
      (records) => {
        for (const r of records) visible.set(r.target.id, r.isIntersecting);
        const first = list.find((id) => visible.get(id));
        if (first) setActive(first);
      },
      { rootMargin: '-120px 0px -55% 0px' }
    );
    for (const id of list) {
      const el = document.getElementById(id);
      if (el) obs.observe(el);
    }
    return () => obs.disconnect();
  }, [key]);
  return active;
}

function SectionLink({ g, active }: { g: DictionaryHits; active: boolean }) {
  return (
    <a
      href={`#dict-${g.dictionary.slug}`}
      aria-current={active ? 'location' : undefined}
      className={cn(
        'flex items-center gap-2 border-l-2 py-1.5 pr-1 pl-3 text-sm transition-colors focus-visible:bg-primary/8 focus-visible:outline-none',
        active
          ? 'border-primary font-medium text-foreground'
          : 'border-border text-muted-foreground hover:border-primary/40 hover:text-foreground'
      )}
      title={g.dictionary.name}
    >
      <span className="min-w-0 flex-1 truncate leading-relaxed">{g.dictionary.short_name}</span>
      <span className="text-xs text-muted-foreground tabular-nums">{g.total}</span>
    </a>
  );
}

function MobileSectionStrip({
  groups,
  active
}: {
  groups: DictionaryHits[];
  active: string | null;
}) {
  return (
    <nav
      aria-label="Jump to dictionary"
      className="sticky top-14 z-30 -mx-3 border-b border-border/60 bg-background/80 px-3 py-2 backdrop-blur-xl lg:hidden"
    >
      <div className="flex [scrollbar-width:none] gap-1.5 overflow-x-auto">
        {groups.map((g) => {
          const on = active === `dict-${g.dictionary.slug}`;
          return (
            <a
              key={g.dictionary.slug}
              href={`#dict-${g.dictionary.slug}`}
              className={cn(
                'flex shrink-0 items-center gap-1.5 rounded-full border px-2.5 py-1 text-xs transition-colors',
                on
                  ? 'border-primary/50 bg-primary/10 text-foreground'
                  : 'bg-card text-muted-foreground'
              )}
            >
              <span
                className={cn('size-1.5 rounded-full', KIND_ACCENT[g.dictionary.kind].dot)}
                aria-hidden
              />
              <span className="font-devanagari font-medium">{g.dictionary.short_name}</span>
              <span className="tabular-nums opacity-70">{g.total}</span>
            </a>
          );
        })}
      </div>
    </nav>
  );
}

function FormsCard({ forms }: { forms: FormAnalysis[] }) {
  const [openForm, setOpenForm] = useState<FormAnalysis | null>(null);
  const navigate = useNavigate();
  const goLemma = (lemma: string) => void navigate({ to: '/', search: { q: lemma } });
  return (
    <section className="animate-surface rounded-2xl border bg-card px-4 py-3.5 shadow-(--elevation-1) sm:px-6">
      <h2 className="mb-2 flex items-center gap-2 text-sm font-medium text-muted-foreground">
        <SparklesIcon className="size-3.5 text-iris" aria-hidden /> Inflected form
      </h2>
      <ul className="flex flex-col divide-y divide-border/60">
        {forms.map((f, i) => (
          <li
            key={`${f.form}-${f.lemma}-${i}`}
            className="flex flex-wrap items-center gap-x-2 gap-y-1.5 py-2 text-sm first:pt-0 last:pb-0"
          >
            <span className="font-devanagari text-lg font-semibold">{f.form}</span>
            <ArrowRightIcon className="size-4 text-muted-foreground" aria-hidden />
            <button
              type="button"
              className="font-devanagari text-lg font-semibold text-primary underline-offset-4 hover:underline"
              onClick={() => goLemma(f.lemma)}
            >
              {f.lemma}
            </button>
            {f.root ? (
              <span className="text-xs text-muted-foreground">
                from{' '}
                <button
                  type="button"
                  className="font-devanagari text-sm font-semibold text-primary underline-offset-4 hover:underline"
                  onClick={() => goLemma(f.root!)}
                >
                  {f.root}
                </button>
              </span>
            ) : null}
            <Analysis text={f.analysis} />
            <ParadigmSourceBadge source={f.source} />
            {f.paradigm_ids.length > 0 ? (
              <Button
                variant="outline"
                size="xs"
                className="ml-auto rounded-full"
                onClick={() => setOpenForm(f)}
              >
                <TableIcon aria-hidden /> Table
              </Button>
            ) : null}
          </li>
        ))}
      </ul>
      {openForm ? (
        <FormParadigmDialog
          key={openForm.paradigm_ids.join(',')}
          form={openForm}
          open={openForm !== null}
          onOpenChange={(v) => {
            if (!v) setOpenForm(null);
          }}
        />
      ) : null}
    </section>
  );
}

/** `नपुंसकम् · प्रथमा · एकः; …` with every term explained on click. */
function Analysis({ text }: { text: string }) {
  return (
    <span className="flex flex-wrap gap-x-3 gap-y-1 font-devanagari text-sm text-muted-foreground">
      {text.split('; ').map((reading, i) => (
        <span key={reading} className={cn(i > 0 && 'border-l pl-3')}>
          {reading.split(' · ').map((term, j) => (
            <span key={term}>
              {j > 0 ? ' · ' : null}
              <GrammarTerm term={term} />
            </span>
          ))}
        </span>
      ))}
    </span>
  );
}
