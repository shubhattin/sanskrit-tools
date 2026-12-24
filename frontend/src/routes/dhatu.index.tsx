import { useState } from 'react';
import { Link, createFileRoute, useNavigate } from '@tanstack/react-router';
import { searchInt, searchString } from '@/lib/search-params';
import { useQuery } from '@tanstack/react-query';
import { LeafIcon, SearchIcon } from 'lucide-react';
import { dhatusQuery } from '@/lib/api/client';
import type { Dhatu } from '@/lib/api/types';
import { GANA_INFO, lookupGrammarTerm } from '@/lib/grammar-terms';
import { devaNum } from '@/lib/vidyut/labels';
import { Button } from '@/components/ui/button';
import { Badge } from '@/components/ui/badge';
import { InputGroup, InputGroupAddon, InputGroupInput } from '@/components/ui/input-group';
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue
} from '@/components/ui/select';
import { Skeleton } from '@/components/ui/skeleton';
import {
  Empty,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle
} from '@/components/ui/empty';
import { DhatuHeadword } from '@/components/dict/entry';
import { TermInfoIcon } from '@/components/grammar/term-info';
import { dhatuNote } from '@/components/vidyut/dhatu-forms';

export const Route = createFileRoute('/dhatu/')({
  validateSearch: (search: Record<string, unknown>): { q?: string; gana?: number } => ({
    q: searchString(search.q),
    gana: (() => {
      const g = searchInt(search.gana);
      return g && g >= 1 && g <= 10 ? g : undefined;
    })()
  }),
  component: DhatuListPage
});

/** Base UI Select renders the label of the selected value from `items`. */
const GANA_ITEMS: Record<string, string> = {
  all: 'All gaṇas',
  ...Object.fromEntries(GANA_INFO.map((g) => [String(g.gana), `${devaNum(g.gana)} · ${g.sa}`]))
};

function DhatuListPage() {
  const search = Route.useSearch();
  const navigate = useNavigate();
  const [text, setText] = useState(search.q ?? '');
  const list = useQuery(dhatusQuery({ q: search.q || undefined, gana: search.gana }));

  const set = (patch: { q?: string; gana?: number }) =>
    void navigate({
      to: '/dhatu',
      search: {
        q: patch.q !== undefined ? patch.q || undefined : search.q,
        gana: patch.gana !== undefined ? patch.gana || undefined : search.gana
      }
    });

  return (
    <div className="flex flex-col gap-4">
      <header className="flex flex-col gap-0.5">
        <h1 className="flex flex-wrap items-center gap-x-2.5 text-2xl font-bold sm:text-3xl">
          <span className="font-devanagari">धातुपाठः</span>
          <span className="text-lg font-medium text-muted-foreground">Dhātupāṭha</span>
          <TermInfoIcon term="धातुपाठः" side="bottom" />
        </h1>
        <p className="text-sm text-muted-foreground">
          Pāṇini’s list of verbal roots, each with its forms, derivations and commentaries
        </p>
      </header>
      <div className="flex max-w-2xl flex-col gap-2 sm:flex-row sm:items-center">
        <form
          role="search"
          className="min-w-0 flex-1"
          onSubmit={(e) => {
            e.preventDefault();
            set({ q: text.trim() });
          }}
        >
          <InputGroup className="h-11 rounded-xl">
            <InputGroupAddon>
              <SearchIcon aria-hidden />
            </InputGroupAddon>
            <InputGroupInput
              value={text}
              onChange={(e) => setText(e.currentTarget.value)}
              placeholder="Search dhātus…"
              aria-label="Search dhātus"
              autoComplete="off"
              spellCheck={false}
              className="font-devanagari text-base"
            />
          </InputGroup>
        </form>
        <div className="flex items-center gap-0.5">
          <Select
            items={GANA_ITEMS}
            value={search.gana ? String(search.gana) : 'all'}
            onValueChange={(v) => set({ gana: !v || v === 'all' ? 0 : Number(v) })}
          >
            <SelectTrigger
              className="w-52 rounded-xl font-devanagari data-[size=default]:h-11"
              aria-label="Filter by gaṇa"
            >
              <SelectValue placeholder="Gaṇa" />
            </SelectTrigger>
            <SelectContent>
              {Object.entries(GANA_ITEMS).map(([value, label]) => (
                <SelectItem key={value} value={value} className="font-devanagari">
                  {label}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
          <TermInfoIcon term={search.gana ? GANA_INFO[search.gana - 1]!.sa : 'गणः'} side="bottom" />
        </div>
      </div>
      {list.isPending ? (
        <div
          className="grid grid-cols-1 gap-3 md:grid-cols-2 xl:grid-cols-3"
          role="status"
          aria-label="Loading dhātus"
        >
          {Array.from({ length: 12 }).map((_, i) => (
            <Skeleton key={i} className="h-28 rounded-xl" />
          ))}
        </div>
      ) : list.isError ? (
        <Empty>
          <EmptyHeader>
            <EmptyTitle>Could not load dhātus</EmptyTitle>
            <EmptyDescription>{list.error.message}</EmptyDescription>
          </EmptyHeader>
          <Button variant="outline" size="sm" onClick={() => void list.refetch()}>
            Retry
          </Button>
        </Empty>
      ) : list.data.length === 0 ? (
        <Empty>
          <EmptyHeader>
            <EmptyMedia variant="icon">
              <LeafIcon aria-hidden />
            </EmptyMedia>
            <EmptyTitle>No dhātus found</EmptyTitle>
          </EmptyHeader>
        </Empty>
      ) : (
        <>
          <p className="text-sm text-muted-foreground tabular-nums" role="status">
            {list.data.length} dhātus
          </p>
          <ol className="grid grid-cols-1 gap-3 md:grid-cols-2 xl:grid-cols-3">
            {list.data.map((d) => (
              <li key={d.id} className="min-w-0">
                <RootCard dhatu={d} />
              </li>
            ))}
          </ol>
        </>
      )}
    </div>
  );
}

function RootCard({ dhatu: d }: { dhatu: Dhatu }) {
  const gana = GANA_INFO[d.gana - 1];
  const pada = d.pada ? lookupGrammarTerm(d.pada) : undefined;
  const { en } = dhatuNote(d.extra);
  return (
    <Link
      to="/dhatu/$id"
      params={{ id: String(d.id) }}
      className="card-interactive flex h-full flex-col gap-1 rounded-xl border bg-card p-4"
    >
      <span className="flex items-baseline gap-2">
        <DhatuHeadword text={d.upadesha} className="min-w-0 text-xl font-bold wrap-anywhere" />
        <span className="min-w-0 truncate font-devanagari text-sm text-muted-foreground">
          {[d.root === d.upadesha ? null : d.root, d.artha].filter(Boolean).join(' · ')}
        </span>
        <span className="ml-auto shrink-0 font-mono text-[11px] text-muted-foreground tabular-nums">
          {d.number}
        </span>
      </span>
      {en ? <span className="line-clamp-1 text-sm text-foreground/75">{en}</span> : null}
      <span className="mt-auto flex flex-wrap gap-1.5 pt-1.5">
        {gana ? (
          <Badge variant="secondary" className="font-devanagari" title={gana.en}>
            {gana.sa}
          </Badge>
        ) : null}
        {pada ? (
          <Badge variant="outline" className="font-devanagari" title={pada.en}>
            {pada.sa}
          </Badge>
        ) : null}
      </span>
    </Link>
  );
}
