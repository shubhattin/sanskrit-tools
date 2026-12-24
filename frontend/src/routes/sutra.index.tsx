import { useDeferredValue, useEffect, useMemo, useState } from 'react';
import { Link, createFileRoute, useNavigate } from '@tanstack/react-router';
import { useQuery } from '@tanstack/react-query';
import { BookOpenTextIcon } from 'lucide-react';
import { searchString } from '@/lib/search-params';
import { allSutrasQuery } from '@/lib/api/client';
import type { Sutra } from '@/lib/api/types';
import { matchKey, useTextCandidates } from '@/lib/sutra-match';
import { asciiDigits } from '@/lib/translit';
import { Button } from '@/components/ui/button';
import { Skeleton } from '@/components/ui/skeleton';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs';
import {
  Empty,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle
} from '@/components/ui/empty';
import { FilterPill } from '@/components/dict/filter';
import { GrammarTerm } from '@/components/grammar/term-info';
import { SutraFilterInput } from '@/components/sutra/filter-input';
import { Pratyaharas } from '@/components/sutra/pratyaharas';
import { Shivasutras } from '@/components/sutra/shivasutras';

/** Absent: the sūtras themselves. */
type Tab = 'shivasutra' | 'pratyahara';

interface SutraSearch {
  q?: string;
  tab?: Tab;
}

export const Route = createFileRoute('/sutra/')({
  validateSearch: (search: Record<string, unknown>): SutraSearch => ({
    q: searchString(search.q),
    tab: search.tab === 'shivasutra' || search.tab === 'pratyahara' ? search.tab : undefined
  }),
  component: SutraPage
});

const PAGE = 150;

/** `1`, `1.1`, `1.1.1`, `1.1.001` (optionally with a trailing dot). */
const NUMBER_TOKEN = /^(\d)(?:\.(\d)(?:\.(\d{1,3}))?)?\.?$/;

interface ParsedQuery {
  number: { adhyaya: number; pada?: number; num?: number } | null;
  /** Non-number part of the query, as typed. */
  text: string;
}

/** Split the number part (Devanagari digits allowed) from the text part. */
function parseQuery(raw: string): ParsedQuery {
  let number: ParsedQuery['number'] = null;
  const rest: string[] = [];
  for (const token of asciiDigits(raw).trim().split(/\s+/).filter(Boolean)) {
    const m: RegExpExecArray | null = number ? null : NUMBER_TOKEN.exec(token);
    if (m) {
      number = {
        adhyaya: Number(m[1]),
        pada: m[2] ? Number(m[2]) : undefined,
        num: m[3] ? Number(m[3]) : undefined
      };
    } else rest.push(token);
  }
  return { number, text: rest.join(' ') };
}

function filterSutras(all: Sutra[], parsed: ParsedQuery, keys: string[]): Sutra[] {
  const n = parsed.number;
  let rows = n
    ? all.filter(
        (s) =>
          s.adhyaya === n.adhyaya &&
          (n.pada === undefined || s.pada === n.pada) &&
          (n.num === undefined || s.num === n.num)
      )
    : all;
  if (keys.length > 0) {
    const scored: { s: Sutra; starts: boolean }[] = [];
    for (const s of rows) {
      const k = matchKey(s.text);
      const hit = keys.find((q) => k.includes(q));
      if (hit) scored.push({ s, starts: k.startsWith(hit) });
    }
    // Sūtras starting with the query first, then book order (stable sort).
    rows = scored.sort((a, b) => Number(b.starts) - Number(a.starts)).map((x) => x.s);
  }
  return rows;
}

/** What each tab is about: its Devanagari name, explained on click beside the tabs. */
const TABS = [
  { value: 'sutras', label: 'Sūtras', term: 'अष्टाध्यायी' },
  { value: 'shivasutra', label: 'Śivasūtras', term: 'शिवसूत्राणि' },
  { value: 'pratyahara', label: 'Pratyāhāras', term: 'प्रत्याहारः' }
] as const;

function SutraPage() {
  const { tab } = Route.useSearch();
  const navigate = useNavigate({ from: Route.fullPath });
  const current = TABS.find((t) => t.value === tab) ?? TABS[0];
  return (
    <div className="flex flex-col gap-5">
      <header>
        <h1 className="text-3xl font-bold tracking-tight sm:text-4xl">Aṣṭādhyāyī</h1>
        <p className="mt-1 text-sm text-muted-foreground sm:text-base">
          Pāṇini’s grammar of Sanskrit: every sūtra with its commentaries and chant.
        </p>
      </header>
      <Tabs
        value={current.value}
        onValueChange={(t) =>
          void navigate({
            search: (prev) => ({ ...prev, tab: t === 'sutras' ? undefined : (t as Tab) })
          })
        }
        className="gap-5"
      >
        <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
          <TabsList className="rounded-xl group-data-horizontal/tabs:h-9">
            {TABS.map((t) => (
              <TabsTrigger key={t.value} value={t.value} className="px-3">
                {t.label}
              </TabsTrigger>
            ))}
          </TabsList>
          {/* Beside the tabs, never in one: a tab is a button already. */}
          <GrammarTerm
            key={current.term}
            term={current.term}
            side="bottom"
            showIcon
            className="animate-surface font-devanagari text-base font-medium text-muted-foreground"
          />
        </div>
        <TabsContent value="sutras" className="animate-surface">
          <SutraList />
        </TabsContent>
        <TabsContent value="shivasutra" className="animate-surface">
          <Shivasutras />
        </TabsContent>
        <TabsContent value="pratyahara" className="animate-surface">
          <Pratyaharas />
        </TabsContent>
      </Tabs>
    </div>
  );
}

/** Adhyāya and pāda as pills: they write the number part of the filter (`6`, `6.1`). */
function BookFilter({ text, onChange }: { text: string; onChange: (next: string) => void }) {
  const { number, text: words } = parseQuery(text);
  const pick = (part: string) => onChange([part, words].filter(Boolean).join(' '));
  const adhyaya = number?.adhyaya;
  return (
    <div className="flex flex-wrap items-center gap-x-5 gap-y-2">
      <div role="group" aria-label="Adhyāya" className="flex flex-wrap items-center gap-1">
        <GrammarTerm
          term="अध्यायः"
          label="Adhyāya"
          className="mr-1.5 text-xs text-muted-foreground"
        />
        {[1, 2, 3, 4, 5, 6, 7, 8].map((n) => (
          <FilterPill
            key={n}
            on={adhyaya === n}
            aria-label={`Adhyāya ${n}`}
            className="min-w-7 justify-center px-2 tabular-nums"
            onClick={() => pick(adhyaya === n ? '' : String(n))}
          >
            {n}
          </FilterPill>
        ))}
      </div>
      {adhyaya ? (
        <div
          role="group"
          aria-label="Pāda"
          className="animate-surface flex flex-wrap items-center gap-1"
        >
          <GrammarTerm term="पादः" label="Pāda" className="mr-1.5 text-xs text-muted-foreground" />
          {[1, 2, 3, 4].map((n) => (
            <FilterPill
              key={n}
              on={number.pada === n}
              aria-label={`Pāda ${n}`}
              className="min-w-7 justify-center px-2 tabular-nums"
              onClick={() => pick(number.pada === n ? `${adhyaya}` : `${adhyaya}.${n}`)}
            >
              {n}
            </FilterPill>
          ))}
        </div>
      ) : null}
    </div>
  );
}

function SutraList() {
  const search = Route.useSearch();
  const navigate = useNavigate();
  const [text, setText] = useState(search.q ?? '');
  const [shown, setShown] = useState(PAGE);

  const all = useQuery(allSutrasQuery());
  const deferred = useDeferredValue(text);
  const parsed = useMemo(() => parseQuery(deferred), [deferred]);
  const { keys, pending } = useTextCandidates(parsed.text);
  const results = useMemo(
    () => (all.data ? filterSutras(all.data, parsed, keys) : []),
    [all.data, parsed, keys]
  );

  // Reset paging when the query changes (render-time adjustment).
  const [pagedFor, setPagedFor] = useState(deferred);
  if (pagedFor !== deferred) {
    setPagedFor(deferred);
    setShown(PAGE);
  }

  // Keep ?q= in sync (replace, debounced) so the filter survives reloads / sharing.
  useEffect(() => {
    const t = setTimeout(() => {
      const q = text.trim() || undefined;
      if (q !== (search.q || undefined))
        void navigate({ to: '/sutra', search: { q }, replace: true });
    }, 400);
    return () => clearTimeout(t);
  }, [text, search.q, navigate]);

  const filtering = parsed.text.length > 0 || parsed.number !== null;

  return (
    <div className="flex flex-col gap-4">
      <SutraFilterInput
        value={text}
        onChange={setText}
        label="Filter sūtras"
        placeholder="Number (1.1, १.१) or text (vRddhi, vṛddhi, वृद्धि)…"
        typingPlaceholder="vRddhi, १.१, 1.1.3…"
        pending={pending}
      />
      <BookFilter text={text} onChange={setText} />

      {all.isPending ? (
        <div
          className="grid grid-cols-1 gap-2 md:grid-cols-2 xl:grid-cols-3"
          aria-label="Loading sutras"
        >
          {Array.from({ length: 12 }).map((_, i) => (
            <Skeleton key={i} className="h-14 rounded-xl" />
          ))}
        </div>
      ) : all.isError ? (
        <Empty>
          <EmptyHeader>
            <EmptyTitle>Could not load sūtras</EmptyTitle>
            <EmptyDescription>{all.error.message}</EmptyDescription>
          </EmptyHeader>
          <Button variant="outline" size="sm" onClick={() => void all.refetch()}>
            Retry
          </Button>
        </Empty>
      ) : results.length === 0 && !pending ? (
        <Empty>
          <EmptyHeader>
            <EmptyMedia variant="icon">
              <BookOpenTextIcon aria-hidden />
            </EmptyMedia>
            <EmptyTitle>No sūtras found</EmptyTitle>
            <EmptyDescription>
              Try a number like 1.1.1, Devanagari, or lipilekhika Latin (vRddhi, iko yaN).
            </EmptyDescription>
          </EmptyHeader>
        </Empty>
      ) : (
        <>
          <p className="text-sm text-muted-foreground tabular-nums" role="status">
            {filtering
              ? `${results.length} of ${all.data.length} sūtras`
              : `${all.data.length} sūtras`}
            {keys.length > 0 && /[A-Za-z]/.test(parsed.text) ? (
              <span className="ml-2 font-devanagari">· {keys.join(' / ')}</span>
            ) : null}
          </p>
          <ol className="grid grid-cols-1 gap-2 md:grid-cols-2 xl:grid-cols-3">
            {results.slice(0, shown).map((s) => (
              <li key={s.id}>
                <Link
                  to="/sutra/$id"
                  params={{ id: s.id }}
                  className="card-interactive flex h-full items-baseline gap-3 rounded-xl border bg-card px-4 py-3"
                >
                  <span className="shrink-0 text-xs text-muted-foreground tabular-nums">
                    {s.id}
                  </span>
                  <span className="min-w-0 font-devanagari text-lg wrap-anywhere">{s.text}</span>
                </Link>
              </li>
            ))}
          </ol>
          {results.length > shown ? (
            <Button
              variant="outline"
              className="self-center rounded-full"
              onClick={() => setShown((n) => n + PAGE * 2)}
            >
              Show more ({results.length - shown} left)
            </Button>
          ) : null}
        </>
      )}
    </div>
  );
}
