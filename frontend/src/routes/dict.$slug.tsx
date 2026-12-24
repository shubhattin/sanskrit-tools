import { useState, type ReactNode } from 'react';
import { Link, createFileRoute, useNavigate } from '@tanstack/react-router';
import { searchInt, searchString } from '@/lib/search-params';
import { useQuery } from '@tanstack/react-query';
import { ArrowLeftIcon, ArrowRightIcon, ChevronRightIcon, SearchIcon } from 'lucide-react';
import { browseQuery, dictionariesQuery, entryQuery } from '@/lib/api/client';
import type { BrowseItem, Dictionary } from '@/lib/api/types';
import { Button } from '@/components/ui/button';
import { Collapsible, CollapsibleContent, CollapsibleTrigger } from '@/components/ui/collapsible';
import { InputGroup, InputGroupAddon, InputGroupInput } from '@/components/ui/input-group';
import { Skeleton } from '@/components/ui/skeleton';
import { Empty, EmptyDescription, EmptyHeader, EmptyTitle } from '@/components/ui/empty';
import { EntrySenses, SutraDhatuLinks } from '@/components/dict/entry';
import { DataList } from '@/components/dict/entry-data';
import { DirectionTag } from '@/components/dict/filter';
import { KIND_ACCENT } from '@/components/dict/kind';
import { NewTabRouteIcon } from '@/components/grammar/term-info';
import { useLipiInput } from '@/components/lipi/typing';
import { cn } from '@/lib/utils';

export const Route = createFileRoute('/dict/$slug')({
  validateSearch: (search: Record<string, unknown>): { seq?: number; q?: string } => ({
    seq: searchInt(search.seq),
    q: searchString(search.q)
  }),
  component: DictBrowsePage
});

/** Entries before / after the one the window is centred on. */
const BEFORE = 15;
const AFTER = 30;

function JumpForm({
  initial,
  onJump
}: {
  initial: string | undefined;
  onJump: (q: string) => void;
}) {
  const [jump, setJump] = useState(initial ?? '');
  // Sync the jump input when the URL q changes. Render-time adjustment.
  const [synced, setSynced] = useState(initial);
  if (initial !== synced) {
    setSynced(initial);
    setJump(initial ?? '');
  }
  const { props: lipiProps } = useLipiInput(jump, setJump, true);
  return (
    <form
      role="search"
      aria-label="Jump to headword"
      className="w-full max-w-md"
      onSubmit={(e) => {
        e.preventDefault();
        onJump(jump.trim());
      }}
    >
      <InputGroup className="h-10 rounded-xl bg-card">
        <InputGroupAddon>
          <SearchIcon aria-hidden />
        </InputGroupAddon>
        <InputGroupInput
          {...lipiProps}
          placeholder="Jump to headword…"
          aria-label="Jump to headword"
          autoComplete="off"
          spellCheck={false}
          className="font-devanagari"
        />
      </InputGroup>
    </form>
  );
}

/** The entries shown and the pages around them. */
function Pager({
  items,
  count,
  onGo
}: {
  items: BrowseItem[];
  count: number;
  onGo: (seq: number) => void;
}) {
  const first = items[0]?.seq ?? 0;
  const last = items.at(-1)?.seq ?? 0;
  const at = (seq: number) => (seq + 1).toLocaleString('en-IN');
  return (
    <div className="flex items-center justify-between gap-2">
      {/* The next window starts right after this one, the previous one ends right before it. */}
      <Button
        variant="ghost"
        size="sm"
        disabled={first <= 0}
        onClick={() => onGo(first - 1 - AFTER)}
      >
        <ArrowLeftIcon aria-hidden /> Earlier
      </Button>
      <span className="text-xs text-muted-foreground tabular-nums">
        {at(first)} – {at(last)} <span className="max-sm:hidden">of {at(count - 1)}</span>
      </span>
      <Button
        variant="ghost"
        size="sm"
        disabled={last + 1 >= count}
        onClick={() => onGo(last + 1 + BEFORE)}
      >
        Later <ArrowRightIcon aria-hidden />
      </Button>
    </div>
  );
}

/** Name, language, size and description of the work (a skeleton until the list loads). */
function DictHeader({
  dictionary: d,
  children
}: {
  dictionary: Dictionary | undefined;
  children: ReactNode;
}) {
  return (
    <section className="hero-card flex flex-col gap-5 rounded-3xl p-5 sm:p-8">
      <div className="flex flex-col gap-2">
        <div className="flex min-h-6 flex-wrap items-center gap-2 text-sm text-muted-foreground">
          {d ? (
            <>
              <span
                className={cn(
                  'rounded-md px-1.5 py-0.5 font-devanagari text-xs font-bold ring-1',
                  KIND_ACCENT[d.kind].badge
                )}
              >
                {d.short_name}
              </span>
              <DirectionTag dictionary={d} always />
              <span className="tabular-nums">{d.entry_count.toLocaleString('en-IN')} entries</span>
            </>
          ) : null}
        </div>
        <h1 className="text-2xl font-bold tracking-tight text-balance sm:text-3xl">
          {d?.name ?? <Skeleton className="inline-block h-8 w-64 max-w-full" />}
        </h1>
        {d?.description ? (
          <p className="max-w-3xl text-sm leading-relaxed text-pretty text-muted-foreground">
            {d.description}
          </p>
        ) : null}
      </div>
      {children}
    </section>
  );
}

/** A headword that unfolds its entry in place, so the reader stays in the book. */
function EntryRow({
  item,
  slug,
  defaultOpen
}: {
  item: BrowseItem;
  slug: string;
  defaultOpen: boolean;
}) {
  return (
    <Collapsible render={<li />} defaultOpen={defaultOpen} className="group/row">
      <div className="flex items-center gap-1 pr-2 transition-colors hover:bg-primary/4 sm:pr-4">
        <CollapsibleTrigger className="group flex min-w-0 flex-1 items-center gap-2.5 py-2 pl-3 text-left focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none focus-visible:ring-inset sm:pl-5">
          <ChevronRightIcon
            className="size-4 shrink-0 text-muted-foreground/70 transition-transform group-data-panel-open:rotate-90"
            aria-hidden
          />
          <span className="min-w-0 flex-1 font-devanagari text-lg leading-relaxed font-medium group-data-panel-open:text-primary">
            {item.headword}
          </span>
          <span className="text-xs text-muted-foreground/80 tabular-nums">
            {(item.seq + 1).toLocaleString('en-IN')}
          </span>
        </CollapsibleTrigger>
        <NewTabRouteIcon
          to="/entry/$id"
          params={{ id: String(item.id) }}
          preload={false}
          label="Open entry in new tab"
        />
      </div>
      <CollapsibleContent>
        <EntryBody id={item.id} slug={slug} />
      </CollapsibleContent>
    </Collapsible>
  );
}

function EntryBody({ id, slug }: { id: number; slug: string }) {
  const q = useQuery(entryQuery(id));
  return (
    <div className="pr-4 pb-5 pl-9.5 sm:pr-8 sm:pl-11.5">
      {q.isError ? (
        <p className="text-sm text-muted-foreground">{q.error.message}</p>
      ) : q.data ? (
        <div className="animate-surface flex flex-col gap-2">
          <EntrySenses senses={q.data.entry.senses} />
          <DataList slug={slug} data={q.data.entry.data} />
          <SutraDhatuLinks entry={q.data.entry} />
        </div>
      ) : (
        <div className="flex flex-col gap-2" role="status" aria-label="Loading entry">
          <Skeleton className="h-4 w-full max-w-xl" />
          <Skeleton className="h-4 w-2/3 max-w-md" />
        </div>
      )}
    </div>
  );
}

function DictBrowsePage() {
  const { slug } = Route.useParams();
  const search = Route.useSearch();
  const navigate = useNavigate();

  const center = Number.isFinite(search.seq) ? (search.seq as number) : 0;

  const browse = useQuery(
    browseQuery(
      search.q
        ? { slug, q: search.q, before: 5, after: AFTER }
        : { slug, seq: Math.max(0, center), before: BEFORE, after: AFTER }
    )
  );

  const goSeq = (seq: number) =>
    void navigate({
      to: '/dict/$slug',
      params: { slug },
      search: { seq: Math.max(0, seq), q: undefined }
    });

  const items = browse.data?.items ?? [];
  // From the list, not the window: a failed jump keeps the title and the jump form.
  const dicts = useQuery(dictionariesQuery());
  const dictionary = browse.data?.dictionary ?? dicts.data?.find((d) => d.slug === slug);

  const count = dictionary?.entry_count ?? 0;

  return (
    <div className="flex flex-col gap-5">
      <nav aria-label="Breadcrumb" className="text-sm text-muted-foreground">
        <Link to="/dict" className="underline-offset-4 hover:text-foreground hover:underline">
          Library
        </Link>
        <span aria-hidden> / </span>
        <span className="font-devanagari">{dictionary?.short_name ?? slug}</span>
      </nav>

      <DictHeader dictionary={dictionary}>
        {/* Headwords are looked up by their Sanskrit keys, which English ones do not have. */}
        {dictionary?.src_lang === 'en' ? (
          <Link
            to="/"
            search={{ mode: 'en' }}
            className="inline-flex items-center gap-1.5 self-start text-sm font-medium text-primary underline-offset-4 hover:underline"
          >
            <SearchIcon className="size-4" aria-hidden /> Look up an English word
          </Link>
        ) : (
          <JumpForm
            initial={search.q}
            onJump={(q) =>
              void navigate({
                to: '/dict/$slug',
                params: { slug },
                search: q ? { q, seq: undefined } : { seq: 0, q: undefined }
              })
            }
          />
        )}
      </DictHeader>

      {browse.isPending ? (
        <Skeleton className="h-[32rem] rounded-2xl" role="status" aria-label="Loading entries" />
      ) : browse.isError ? (
        <Empty>
          <EmptyHeader>
            <EmptyTitle>Could not load dictionary</EmptyTitle>
            <EmptyDescription>{browse.error.message}</EmptyDescription>
          </EmptyHeader>
          <Button variant="outline" size="sm" onClick={() => void browse.refetch()}>
            Retry
          </Button>
        </Empty>
      ) : (
        <section aria-label="Entries in book order" className="surface-raised rounded-2xl">
          {search.q ? (
            <p className="px-4 pt-3 text-sm text-muted-foreground sm:px-6" role="status">
              Closest to{' '}
              <span className="font-devanagari font-semibold text-foreground">{search.q}</span>, in
              book order
            </p>
          ) : null}
          <div className="border-b px-2 py-2 sm:px-4">
            <Pager items={items} count={count} onGo={goSeq} />
          </div>
          <ol className="flex flex-col divide-y divide-border/60">
            {items.map((item) => (
              <EntryRow
                // Keyed by the jump too: the entry jumped to starts open.
                key={`${search.q ?? ''}|${item.id}`}
                item={item}
                slug={slug}
                defaultOpen={Boolean(search.q) && item.seq === browse.data.center}
              />
            ))}
          </ol>
          <div className="border-t px-2 py-2 sm:px-4">
            <Pager items={items} count={count} onGo={goSeq} />
          </div>
        </section>
      )}
    </div>
  );
}
