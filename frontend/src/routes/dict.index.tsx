import { useMemo, useState, type ReactNode } from 'react';
import { Link, createFileRoute } from '@tanstack/react-router';
import { useQuery } from '@tanstack/react-query';
import { ArrowRightIcon, CheckIcon, ChevronRightIcon, PlusIcon, SearchIcon } from 'lucide-react';
import { dictionariesQuery } from '@/lib/api/client';
import type { Dictionary } from '@/lib/api/types';
import {
  isConcordance,
  isSearchableDictionary,
  resolveSelectedSlugs,
  toggleDict,
  useSearchPrefs,
  type SearchPrefs
} from '@/lib/search-prefs';
import {
  DictionaryInfo,
  DictionaryPresets,
  DirectionTag,
  FilterPill,
  LANG_GROUPS,
  langGroup,
  matchesFilter,
  selectionLabel,
  type LangGroup
} from '@/components/dict/filter';
import { DictionaryOrder, ResetOrderButton } from '@/components/dict/dictionary-order';
import { KIND_ACCENT } from '@/components/dict/kind';
import { NewTabRouteIcon } from '@/components/grammar/term-info';
import { Button } from '@/components/ui/button';
import { Collapsible, CollapsibleContent, CollapsibleTrigger } from '@/components/ui/collapsible';
import { Empty, EmptyDescription, EmptyHeader, EmptyTitle } from '@/components/ui/empty';
import { InputGroup, InputGroupAddon, InputGroupInput } from '@/components/ui/input-group';
import { Skeleton } from '@/components/ui/skeleton';
import { cn } from '@/lib/utils';

export const Route = createFileRoute('/dict/')({
  component: LibraryPage
});

type SectionId = 'lexicon' | 'thesaurus' | 'subject' | 'en-sa' | 'concordance';

const SECTIONS: { id: SectionId; title: string; hint: string }[] = [
  { id: 'lexicon', title: 'Lexicons', hint: 'General dictionaries of Sanskrit' },
  { id: 'thesaurus', title: 'Thesauri', hint: 'Synonyms and meanings by topic' },
  { id: 'subject', title: 'Subject dictionaries', hint: 'One field, period or kind of word' },
  { id: 'en-sa', title: 'English → Sanskrit', hint: 'Used in English mode' },
  { id: 'concordance', title: 'Concordances', hint: 'Indexes of Vedic and Purāṇic texts' }
];

/** Lexicons of one field: logic, Vedic ritual, prefixed verbs, Buddhist Sanskrit. */
const SUBJECT_LEXICONS = new Set([
  'nyayakosha',
  'ranade-vedic-rituals',
  'upasargarthachandrika',
  'bhsd'
]);

function sectionOf(d: Dictionary): SectionId {
  if (isConcordance(d)) return 'concordance';
  if (d.src_lang === 'en') return 'en-sa';
  if (SUBJECT_LEXICONS.has(d.slug)) return 'subject';
  return d.kind === 'thesaurus' ? 'thesaurus' : 'lexicon';
}

const LANG_ORDER = Object.keys(LANG_GROUPS) as LangGroup[];

function LibraryPage() {
  const dicts = useQuery(dictionariesQuery());
  const prefs = useSearchPrefs();
  const all = dicts.data;
  const works = useMemo(
    () => (all ?? []).filter(isSearchableDictionary).sort((a, b) => a.sort_order - b.sort_order),
    [all]
  );
  const selected = resolveSelectedSlugs(prefs, all);

  return (
    <div className="flex flex-col gap-6 sm:gap-8">
      <LibraryHero dictionaries={all} selected={selected} />
      {all && selected.length > 1 ? (
        <SearchOrder dictionaries={all} selected={selected} prefs={prefs} />
      ) : null}
      {dicts.isError ? (
        <Empty>
          <EmptyHeader>
            <EmptyTitle>Could not load the library</EmptyTitle>
            <EmptyDescription>{dicts.error.message}</EmptyDescription>
          </EmptyHeader>
          <Button variant="outline" size="sm" onClick={() => void dicts.refetch()}>
            Retry
          </Button>
        </Empty>
      ) : all ? (
        <Catalog all={all} works={works} selected={selected} />
      ) : (
        <CardGrid>
          {Array.from({ length: 9 }).map((_, i) => (
            <Skeleton key={i} className="h-40 rounded-2xl" />
          ))}
        </CardGrid>
      )}
    </div>
  );
}

function LibraryHero({
  dictionaries,
  selected
}: {
  dictionaries: Dictionary[] | undefined;
  selected: string[];
}) {
  return (
    <section className="hero-card flex flex-col gap-5 rounded-3xl p-5 sm:p-8">
      <div className="flex flex-col gap-1">
        <p lang="sa" className="font-devanagari text-lg font-semibold text-primary">
          कोशाः
        </p>
        <h1 className="text-3xl font-bold tracking-tight sm:text-4xl">Kośas</h1>
        <p className="mt-1 max-w-2xl text-sm leading-relaxed text-pretty text-muted-foreground sm:text-base">
          Choose the works your searches look in, or open one and read it in book order.
        </p>
      </div>
      <div className="flex flex-wrap items-center justify-between gap-x-6 gap-y-3 border-t border-border/70 pt-4">
        <p className="flex min-h-6 items-center gap-2 text-sm" role="status">
          {dictionaries ? (
            <>
              <span className="size-2 rounded-full bg-primary" aria-hidden />
              <span>
                Searching{' '}
                <strong className="font-semibold">{selectionLabel(selected, dictionaries)}</strong>
              </span>
            </>
          ) : (
            <Skeleton className="h-4 w-40" />
          )}
        </p>
        <DictionaryPresets dictionaries={dictionaries ?? []} selected={selected} long />
      </div>
    </section>
  );
}

/** The works in search as a ranking: results everywhere on the site follow it. */
function SearchOrder({
  dictionaries,
  selected,
  prefs
}: {
  dictionaries: Dictionary[];
  selected: string[];
  prefs: SearchPrefs;
}) {
  return (
    <section
      aria-labelledby="library-order"
      className="overflow-hidden rounded-2xl border bg-card/85"
    >
      <div className="flex min-h-14 items-center justify-between gap-3 border-b px-4 py-2.5">
        <div>
          <h2 id="library-order" className="text-sm font-semibold">
            Search order
          </h2>
          <p className="text-xs text-muted-foreground">
            Results come in this order. Drag a work, or use its arrows.
          </p>
        </div>
        <ResetOrderButton prefs={prefs} />
      </div>
      <DictionaryOrder dictionaries={dictionaries} selected={selected} className="max-h-80 p-2" />
    </section>
  );
}

function Catalog({
  all,
  works,
  selected
}: {
  all: Dictionary[];
  works: Dictionary[];
  selected: string[];
}) {
  const [text, setText] = useState('');
  const [lang, setLang] = useState<LangGroup | null>(null);
  const [indexesOpen, setIndexesOpen] = useState(false);
  const filtering = text.trim().length > 0 || lang !== null;
  const langs = LANG_ORDER.filter((id) => works.some((d) => langGroup(d) === id));
  const shown = works.filter(
    (d) => (lang === null || langGroup(d) === lang) && matchesFilter(d, text)
  );

  const cards = (list: Dictionary[]) => (
    <CardGrid>
      {list.map((d) => (
        <DictionaryCard
          key={d.slug}
          d={d}
          on={selected.includes(d.slug)}
          last={selected.length === 1 && selected[0] === d.slug}
          onToggle={() => toggleDict(d.slug, selected, all)}
        />
      ))}
    </CardGrid>
  );

  return (
    <>
      <div className="flex flex-col gap-3 lg:flex-row lg:items-center">
        <InputGroup className="h-10 rounded-xl bg-card lg:max-w-xs">
          <InputGroupAddon>
            <SearchIcon aria-hidden />
          </InputGroupAddon>
          <InputGroupInput
            type="search"
            value={text}
            onChange={(e) => setText(e.target.value)}
            placeholder="Find a dictionary…"
            aria-label="Find a dictionary"
            autoComplete="off"
            spellCheck={false}
          />
        </InputGroup>
        <div role="group" aria-label="Language" className="flex flex-wrap gap-1.5">
          <FilterPill on={lang === null} onClick={() => setLang(null)}>
            All
          </FilterPill>
          {langs.map((id) => (
            <FilterPill
              key={id}
              on={lang === id}
              title={LANG_GROUPS[id].title}
              onClick={() => setLang(lang === id ? null : id)}
            >
              {LANG_GROUPS[id].label}
            </FilterPill>
          ))}
        </div>
      </div>

      {shown.length === 0 ? (
        <Empty className="rounded-2xl border border-dashed py-12">
          <EmptyHeader>
            <EmptyTitle>No dictionary matches</EmptyTitle>
            <EmptyDescription>Try part of its name, or another language.</EmptyDescription>
          </EmptyHeader>
          <Button
            variant="outline"
            size="sm"
            onClick={() => {
              setText('');
              setLang(null);
            }}
          >
            Show all
          </Button>
        </Empty>
      ) : (
        <div className="flex flex-col gap-10">
          {SECTIONS.map(({ id, title, hint }) => {
            const list = shown.filter((d) => sectionOf(d) === id);
            if (list.length === 0) return null;
            if (id !== 'concordance')
              return (
                <section key={id} aria-labelledby={`library-${id}`}>
                  <div className="mb-3 flex flex-wrap items-baseline gap-x-3">
                    <h2 id={`library-${id}`} className="text-lg font-semibold">
                      {title}
                    </h2>
                    <p className="text-sm text-muted-foreground">{hint}</p>
                  </div>
                  {cards(list)}
                </section>
              );
            const on = list.filter((d) => selected.includes(d.slug)).length;
            return (
              <Collapsible
                key={id}
                // A filter that matches one shows it without a click.
                open={indexesOpen || filtering}
                onOpenChange={setIndexesOpen}
              >
                <h2>
                  <CollapsibleTrigger className="group -ml-1.5 flex flex-wrap items-baseline gap-x-3 rounded-lg px-1.5 py-1 text-left focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none">
                    <span className="flex items-center gap-1.5 text-lg font-semibold">
                      <ChevronRightIcon
                        className="size-4 transition-transform group-data-panel-open:rotate-90"
                        aria-hidden
                      />
                      {title}
                    </span>
                    <span className="text-sm text-muted-foreground">
                      {hint}
                      {on > 0 ? ` · ${on} in search` : null}
                    </span>
                  </CollapsibleTrigger>
                </h2>
                <CollapsibleContent className="pt-3">{cards(list)}</CollapsibleContent>
              </Collapsible>
            );
          })}
        </div>
      )}
      <Elsewhere hasGanapatha={all.some((d) => d.slug === 'ganapatha')} />
    </>
  );
}

/** Where the works that are not dictionaries are. */
function Elsewhere({ hasGanapatha }: { hasGanapatha: boolean }) {
  const link = 'font-medium text-foreground underline underline-offset-4 hover:text-primary';
  return (
    <p className="border-t pt-5 text-sm leading-relaxed text-muted-foreground">
      Commentaries are read sūtra by sūtra under{' '}
      <Link to="/sutra" search={{}} className={link}>
        Sūtras
      </Link>
      , the works on verbal roots under{' '}
      <Link to="/dhatu" search={{}} className={link}>
        Dhātus
      </Link>
      {hasGanapatha ? (
        <>
          . The word lists Pāṇini refers to are in the{' '}
          <Link to="/dict/$slug" params={{ slug: 'ganapatha' }} search={{}} className={link}>
            Gaṇapāṭha
          </Link>
        </>
      ) : null}
      .
    </p>
  );
}

function CardGrid({ children }: { children: ReactNode }) {
  return <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-3">{children}</div>;
}

function DictionaryCard({
  d,
  on,
  last,
  onToggle
}: {
  d: Dictionary;
  on: boolean;
  /** The only selected work: it can't be switched off. */
  last: boolean;
  onToggle: () => void;
}) {
  return (
    <article
      className={cn(
        'card-interactive group relative isolate flex flex-col rounded-2xl border bg-card p-4 has-[h3_a:focus-visible]:ring-2 has-[h3_a:focus-visible]:ring-ring',
        on && 'border-primary/45 bg-[color-mix(in_oklab,var(--card),var(--primary)_4%)]'
      )}
    >
      <div className="flex items-center gap-2">
        <span
          className={cn(
            'min-w-0 truncate rounded-md px-1.5 py-0.5 text-xs leading-relaxed font-bold ring-1 ring-inset',
            KIND_ACCENT[d.kind].badge
          )}
        >
          {d.short_name}
        </span>
        <DirectionTag dictionary={d} always />
        <span className="ml-auto shrink-0 text-xs text-muted-foreground tabular-nums">
          {d.entry_count.toLocaleString('en-IN')}
          <span className="sr-only"> entries</span>
        </span>
      </div>
      <h3 className="mt-2.5 text-[15px] leading-snug font-semibold">
        {/* The link covers the card; the controls below stay above it. */}
        <Link
          to="/dict/$slug"
          params={{ slug: d.slug }}
          search={{}}
          className="outline-none after:absolute after:inset-0"
        >
          {d.name}
        </Link>
      </h3>
      {d.description ? (
        <p className="mt-1 line-clamp-2 text-sm leading-relaxed text-muted-foreground">
          {d.description}
        </p>
      ) : null}
      <div className="mt-auto flex items-center gap-0.5 pt-3.5">
        <button
          type="button"
          onClick={onToggle}
          disabled={last}
          aria-pressed={on}
          aria-label={`Search in ${d.name}`}
          title={last ? 'At least one dictionary stays selected' : undefined}
          className={cn(
            'relative z-10 -ml-0.5 inline-flex h-7 items-center gap-1.5 rounded-full pr-2.5 pl-1.5 text-xs font-medium transition-colors focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none disabled:cursor-not-allowed',
            on
              ? 'bg-primary/12 text-primary hover:bg-primary/18'
              : 'text-muted-foreground hover:bg-muted hover:text-foreground'
          )}
        >
          <span
            className={cn(
              'grid size-4 place-items-center rounded-full',
              on ? 'bg-primary text-primary-foreground' : 'ring-1 ring-current/50 ring-inset'
            )}
          >
            {on ? (
              <CheckIcon className="size-3" strokeWidth={3} aria-hidden />
            ) : (
              <PlusIcon className="size-3" aria-hidden />
            )}
          </span>
          {on ? 'In search' : 'Add to search'}
        </button>
        <span className="relative z-10 ml-auto flex items-center gap-0.5">
          <DictionaryInfo dictionary={d} side="bottom" />
          <NewTabRouteIcon
            to="/dict/$slug"
            params={{ slug: d.slug }}
            search={{}}
            preload={false}
            label="Browse in new tab"
          />
        </span>
        <span
          aria-hidden
          className="ml-1 flex items-center gap-1 text-xs font-medium text-muted-foreground transition-colors group-hover:text-primary"
        >
          Browse
          <ArrowRightIcon className="size-3.5 transition-transform group-hover:translate-x-0.5" />
        </span>
      </div>
    </article>
  );
}
