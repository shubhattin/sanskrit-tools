import { useDeferredValue, useState } from 'react';
import { createFileRoute, useNavigate } from '@tanstack/react-router';
import { useQuery } from '@tanstack/react-query';
import { BookOpenIcon, SearchIcon } from 'lucide-react';
import { DhatuQuickSheet } from '@/components/dict/quick-view';
import { GrammarTerm, NewTabRouteIcon, TermInfoIcon } from '@/components/grammar/term-info';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs';
import { DevaInput, ErrorNote, LoadingBlock, Segmented } from '@/components/vidyut/controls';
import {
  DhatuConjugations,
  DhatuControlsBar,
  DhatuKrdantas
} from '@/components/vidyut/dhatu-forms';
import { FormSuggestions } from '@/components/vidyut/words';
import { searchString } from '@/lib/search-params';
import {
  vRootQuery,
  vRootsQuery,
  type DhatuArgs,
  type PrayogaId,
  type RootInfo,
  type SanadiId
} from '@/lib/vidyut/api';
import { GANAS, PRAYOGAS, SANADIS, UPASARGAS, devaNum } from '@/lib/vidyut/labels';

type Tab = 'tin' | 'krt';

interface DhatuSearch {
  code?: string;
  sanadi?: SanadiId[];
  upa?: string[];
  prayoga?: PrayogaId;
  tab?: Tab;
}

const SANADI_IDS = new Set(SANADIS.map((s) => s.id));
const UPA_SET = new Set<string>(UPASARGAS);

function list(v: unknown): unknown[] {
  return Array.isArray(v) ? v : typeof v === 'string' && v ? v.split(',') : [];
}

export const Route = createFileRoute('/vidyut/dhatu')({
  validateSearch: (s: Record<string, unknown>): DhatuSearch => {
    const sanadi = list(s.sanadi).filter((x): x is SanadiId => SANADI_IDS.has(x as SanadiId));
    const upa = list(s.upa).filter((x): x is string => typeof x === 'string' && UPA_SET.has(x));
    const prayoga = PRAYOGAS.find((p) => p.id === s.prayoga)?.id;
    return {
      code: searchString(s.code),
      sanadi: sanadi.length ? sanadi : undefined,
      upa: upa.length ? upa : undefined,
      prayoga: prayoga && prayoga !== 'kartari' ? prayoga : undefined,
      tab: s.tab === 'krt' ? 'krt' : undefined
    };
  },
  component: DhatuTool
});

function DhatuTool() {
  const search = Route.useSearch();
  const navigate = useNavigate({ from: Route.fullPath });
  const set = (patch: Partial<DhatuSearch>) =>
    void navigate({ search: (prev) => ({ ...prev, ...patch }), replace: false });

  return (
    <div className="flex flex-col gap-4">
      <RootPicker
        hasRoot={!!search.code}
        onPick={(r) => set({ code: r.code, sanadi: undefined, upa: undefined })}
      />
      {search.code ? (
        <RootWorkspace
          code={search.code}
          sanadi={search.sanadi ?? []}
          upa={search.upa ?? []}
          prayoga={search.prayoga ?? 'kartari'}
          tab={search.tab ?? 'tin'}
          set={set}
        />
      ) : null}
    </div>
  );
}

// ---- root search ------------------------------------------------------------------------------

function RootPicker({ hasRoot, onPick }: { hasRoot: boolean; onPick: (r: RootInfo) => void }) {
  const [text, setText] = useState('');
  const [gana, setGana] = useState(0);
  const q = useDeferredValue(text.trim());
  const browsing = !hasRoot || q.length > 0 || gana > 0;
  const roots = useQuery({ ...vRootsQuery(q, gana || undefined), enabled: browsing });

  return (
    <div className="flex flex-col gap-2">
      <div className="flex flex-col gap-2 sm:flex-row">
        <DevaInput
          value={text}
          onChange={setText}
          label="Find a root"
          placeholder={hasRoot ? 'Another root… (भू, एध्, 1.1)' : 'Find a root: भू, गम्, एध्, 1.1…'}
          icon={<SearchIcon aria-hidden />}
          className="sm:max-w-md"
          autoFocus={!hasRoot}
        />
        <div className="flex items-center gap-0.5">
          <Segmented
            size="sm"
            label="Gaṇa"
            value={String(gana)}
            onChange={(v) => setGana(Number(v))}
            options={[
              { id: '0', label: 'All' },
              ...GANAS.map((g, i) => ({
                id: String(i + 1),
                label: <span className="font-devanagari">{devaNum(i + 1)}</span>,
                hint: g
              }))
            ]}
          />
          <TermInfoIcon term={gana ? GANAS[gana - 1]! : 'गणः'} side="bottom" />
        </div>
      </div>
      {q ? (
        <FormSuggestions
          text={q}
          tool="dhatu"
          onPick={() => {
            setText('');
            setGana(0);
          }}
        />
      ) : null}
      {browsing ? (
        roots.isPending ? (
          <LoadingBlock rows={2} label="Searching roots" />
        ) : roots.isError ? (
          <ErrorNote error={roots.error} />
        ) : roots.data.length === 0 ? (
          <p className="text-sm text-muted-foreground">No root found.</p>
        ) : (
          <ul className="grid max-h-80 grid-cols-1 gap-1.5 overflow-y-auto rounded-xl p-1 sm:grid-cols-2 lg:grid-cols-3">
            {roots.data.map((r) => (
              <li key={r.code}>
                <button
                  type="button"
                  onClick={() => {
                    setText('');
                    setGana(0);
                    onPick(r);
                  }}
                  className="card-interactive flex w-full items-baseline gap-2 rounded-xl border bg-card px-3 py-2 text-left"
                >
                  <span className="font-devanagari text-base font-semibold">{r.aupadeshika}</span>
                  <span className="font-devanagari text-sm text-muted-foreground">
                    {r.roots.join(' / ')} · {r.artha}
                  </span>
                  <span className="ml-auto font-mono text-[11px] text-muted-foreground tabular-nums">
                    {r.code}
                  </span>
                </button>
              </li>
            ))}
          </ul>
        )
      ) : null}
    </div>
  );
}

// ---- selected root ----------------------------------------------------------------------------

const TAB_TERM: Record<Tab, string> = { tin: 'तिङन्तम्', krt: 'कृदन्तम्' };

function RootWorkspace({
  code,
  sanadi,
  upa,
  prayoga,
  tab,
  set
}: {
  code: string;
  sanadi: SanadiId[];
  upa: string[];
  prayoga: PrayogaId;
  tab: Tab;
  set: (patch: Partial<DhatuSearch>) => void;
}) {
  const root = useQuery(vRootQuery(code));
  const dhatu: DhatuArgs = { code, sanadi, upasargas: upa };

  if (root.isPending) return <LoadingBlock rows={3} label="Loading root" />;
  if (root.isError) return <ErrorNote error={root.error} />;
  const { root: r, dhatu_id: dhatuId } = root.data;
  const gana = GANAS[r.gana - 1]!;

  return (
    <>
      <section
        aria-label={`Root ${r.aupadeshika}`}
        className="hero-card flex flex-col gap-4 rounded-2xl p-4 sm:p-5"
      >
        <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
          <h2 className="deva-display text-3xl sm:text-4xl">{r.aupadeshika}</h2>
          <span className="font-devanagari text-lg text-muted-foreground">
            {r.roots.join(' / ')} · {r.artha}
          </span>
          <Badge variant="secondary" className="h-6 font-devanagari">
            <GrammarTerm term={gana} label={`${devaNum(r.gana)} · ${gana}`} side="bottom" />
          </Badge>
          <span className="font-mono text-xs text-muted-foreground tabular-nums">{r.code}</span>
          {dhatuId ? <DhatuWorks key={dhatuId} dhatuId={dhatuId} /> : null}
        </div>
        <DhatuControlsBar
          sanadi={sanadi}
          upa={upa}
          onSanadi={(next) => set({ sanadi: next.length ? next : undefined })}
          onUpa={(next) => set({ upa: next.length ? next : undefined })}
          className="border-t pt-3"
        />
      </section>

      <Tabs value={tab} onValueChange={(v) => set({ tab: v === 'krt' ? 'krt' : undefined })}>
        <div className="flex items-center gap-1">
          <TabsList>
            <TabsTrigger value="tin" className="px-3">
              Conjugation <span className="font-devanagari text-xs">तिङन्तम्</span>
            </TabsTrigger>
            <TabsTrigger value="krt" className="px-3">
              Kṛdanta <span className="font-devanagari text-xs">कृदन्तम्</span>
            </TabsTrigger>
          </TabsList>
          <TermInfoIcon term={TAB_TERM[tab]} />
        </div>
        <TabsContent value="tin" className="animate-surface pt-2">
          <DhatuConjugations
            dhatu={dhatu}
            prayoga={prayoga}
            onPrayoga={(p) => set({ prayoga: p === 'kartari' ? undefined : p })}
          />
        </TabsContent>
        <TabsContent value="krt" className="animate-surface pt-2">
          <DhatuKrdantas dhatu={dhatu} />
        </TabsContent>
      </Tabs>
    </>
  );
}

/** The site's page of this root (meaning, dhātu works) in a sheet, or in a new tab. */
function DhatuWorks({ dhatuId }: { dhatuId: number }) {
  const [open, setOpen] = useState(false);
  return (
    <div className="ml-auto flex items-center gap-0.5">
      <Button variant="outline" size="sm" onClick={() => setOpen(true)}>
        <BookOpenIcon aria-hidden /> Dhātu works
      </Button>
      <NewTabRouteIcon
        to="/dhatu/$id"
        params={{ id: String(dhatuId) }}
        preload={false}
        label="Open dhātu page in new tab"
      />
      <DhatuQuickSheet dhatuId={dhatuId} open={open} onOpenChange={setOpen} />
    </div>
  );
}
