import { useState, type ReactNode } from 'react';
import { Link, createFileRoute } from '@tanstack/react-router';
import { useQuery } from '@tanstack/react-query';
import { ChevronDownIcon, LibraryIcon, SproutIcon, TablePropertiesIcon } from 'lucide-react';
import { dhatuQuery, paradigmsQuery } from '@/lib/api/client';
import type { Dhatu, DictEntries } from '@/lib/api/types';
import { GANA_INFO, lookupGrammarTerm } from '@/lib/grammar-terms';
import {
  vSiteRootQuery,
  type DhatuArgs,
  type PrayogaId,
  type RootInfo,
  type SanadiId
} from '@/lib/vidyut/api';
import { SANADI_LABEL, devaNum } from '@/lib/vidyut/labels';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Collapsible, CollapsibleContent, CollapsibleTrigger } from '@/components/ui/collapsible';
import { Skeleton } from '@/components/ui/skeleton';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs';
import { Empty, EmptyDescription, EmptyHeader, EmptyTitle } from '@/components/ui/empty';
import { EntryHeadword, EntrySenses } from '@/components/dict/entry';
import { InflectionSection } from '@/components/dict/paradigm';
import { GrammarTerm, NewTabRouteIcon, TermInfoIcon } from '@/components/grammar/term-info';
import { LoadingBlock } from '@/components/vidyut/controls';
import { DerivationProvider } from '@/components/vidyut/derivation';
import {
  DhatuConjugations,
  DhatuControlsBar,
  DhatuKrdantas,
  dhatuNote
} from '@/components/vidyut/dhatu-forms';

export const Route = createFileRoute('/dhatu/$id')({
  component: DhatuDetailPage
});

function DhatuDetailPage() {
  const { id } = Route.useParams();
  const dhatuId = Number(id);
  const valid = Number.isInteger(dhatuId) && dhatuId > 0;
  const detail = useQuery({ ...dhatuQuery(dhatuId), enabled: valid });

  if (!valid) {
    return (
      <Empty>
        <EmptyHeader>
          <EmptyTitle>Invalid dhātu</EmptyTitle>
          <EmptyDescription>“{id}” is not a valid dhātu id.</EmptyDescription>
        </EmptyHeader>
        <Link to="/dhatu" search={{}}>
          <Button variant="outline" size="sm">
            All dhātus
          </Button>
        </Link>
      </Empty>
    );
  }

  if (detail.isPending) {
    return (
      <div className="flex flex-col gap-3" aria-label="Loading dhātu">
        <Skeleton className="h-10 w-48" />
        <Skeleton className="h-32" />
      </div>
    );
  }

  if (detail.isError) {
    return (
      <Empty>
        <EmptyHeader>
          <EmptyTitle>Dhātu not found</EmptyTitle>
          <EmptyDescription>{detail.error.message}</EmptyDescription>
        </EmptyHeader>
        <Link to="/dhatu" search={{}}>
          <Button variant="outline" size="sm">
            All dhātus
          </Button>
        </Link>
      </Empty>
    );
  }

  // Keyed: another root starts with its own forms, without the last one's upasargas.
  return <DhatuPage key={dhatuId} dhatu={detail.data.dhatu} works={detail.data.works} />;
}

type FormsTab = 'tin' | 'krt' | 'heritage';

/** What the forms are made with: kept here so the link to the Vidyut tool opens the same view. */
interface FormsView {
  tab: FormsTab;
  prayoga: PrayogaId;
  sanadi: SanadiId[];
  upa: string[];
}

function DhatuPage({ dhatu, works }: { dhatu: Dhatu; works: DictEntries[] }) {
  const match = useQuery(vSiteRootQuery(dhatu.id));
  const [view, setView] = useState<FormsView>({
    tab: 'tin',
    prayoga: 'kartari',
    sanadi: [],
    upa: []
  });
  return (
    <DerivationProvider>
      <div className="flex flex-col gap-6">
        <div className="flex flex-col gap-3">
          <nav aria-label="Breadcrumb" className="text-sm text-muted-foreground">
            <Link to="/dhatu" search={{}} className="hover:text-foreground hover:underline">
              Dhātus
            </Link>
            <span aria-hidden> / </span>
            <span className="tabular-nums">{dhatu.number}</span>
          </nav>
          <Hero
            dhatu={dhatu}
            action={
              match.data ? (
                <NewTabRouteIcon
                  to="/vidyut/dhatu"
                  search={{
                    code: match.data.code,
                    sanadi: view.sanadi.length ? view.sanadi : undefined,
                    upa: view.upa.length ? view.upa : undefined,
                    prayoga: view.prayoga === 'kartari' ? undefined : view.prayoga,
                    tab: view.tab === 'krt' ? 'krt' : undefined
                  }}
                  preload={false}
                  label="Open full Vidyut Dhātu workspace in new tab"
                />
              ) : null
            }
          />
        </div>
        {match.isPending ? (
          <LoadingBlock rows={4} label="Loading forms" />
        ) : match.data ? (
          <FormsWorkspace
            dhatu={dhatu}
            root={match.data}
            view={view}
            onChange={(patch) => setView((v) => ({ ...v, ...patch }))}
          />
        ) : (
          // The gaṇasūtras are not roots: Vidyut has nothing for them.
          <InflectionSection query={dhatu.root} />
        )}
        <DhatuWorks works={works} />
      </div>
    </DerivationProvider>
  );
}

/* ───────────────────────────── Hero ───────────────────────────── */

function Hero({ dhatu, action }: { dhatu: Dhatu; action: ReactNode }) {
  const gana = GANA_INFO[dhatu.gana - 1];
  const note = dhatuNote(dhatu.extra);
  return (
    <header className="hero-card relative flex flex-col gap-4 rounded-2xl p-5 sm:p-7">
      {action ? <div className="absolute top-3 right-3">{action}</div> : null}
      <div className="flex flex-col gap-3 pr-10">
        <Badge variant="secondary" className="tabular-nums">
          {dhatu.number}
        </Badge>
        <div className="flex flex-wrap items-baseline gap-x-4 gap-y-1">
          <h1 className="deva-display min-w-0 text-4xl wrap-anywhere sm:text-5xl">
            {dhatu.upadesha}
          </h1>
          <p className="font-devanagari text-xl text-muted-foreground">
            {dhatu.root === dhatu.upadesha ? null : (
              <span className="font-semibold text-foreground/85">{dhatu.root}</span>
            )}
            {dhatu.artha ? (
              <>
                {dhatu.root === dhatu.upadesha ? null : <span aria-hidden> · </span>}
                {dhatu.artha}
              </>
            ) : null}
          </p>
        </div>
      </div>
      {note.en || note.hi ? (
        <div className="flex max-w-3xl flex-col gap-0.5 leading-relaxed">
          {note.en ? <p className="text-base">{note.en}</p> : null}
          {note.hi ? (
            <p lang="hi" className="font-devanagari text-[15px] text-muted-foreground">
              {note.hi}
            </p>
          ) : null}
        </div>
      ) : null}
      <dl className="flex flex-wrap items-center gap-2">
        {gana ? (
          <Fact name="Gaṇa">
            <GrammarTerm term={gana.sa} label={`${devaNum(gana.gana)} · ${gana.sa}`} />
          </Fact>
        ) : null}
        {dhatu.pada ? (
          <Fact name="Pada">
            <GrammarTerm term={dhatu.pada} label={lookupGrammarTerm(dhatu.pada)?.sa} />
          </Fact>
        ) : null}
        {dhatu.it ? (
          <Fact name="Iṭ">
            <GrammarTerm term={dhatu.it} />
          </Fact>
        ) : null}
        {note.terms.map((t) => (
          <Fact key={t} name={t === 'गणसूत्रम्' ? 'Kind' : 'Karma'}>
            <GrammarTerm term={t} />
          </Fact>
        ))}
        {note.refs.length > 0 ? (
          <div className="px-1 text-xs text-muted-foreground tabular-nums">
            <dt className="sr-only">In the Kaumudīs</dt>
            <dd title="Sūtra number in the Siddhāntakaumudī (SK) and Laghusiddhāntakaumudī (LSK)">
              {note.refs.join(' · ')}
            </dd>
          </div>
        ) : null}
      </dl>
    </header>
  );
}

function Fact({ name, children }: { name: string; children: ReactNode }) {
  return (
    <div className="flex items-baseline gap-1.5 rounded-lg border bg-card/70 px-2.5 py-1 text-sm">
      <dt className="text-xs text-muted-foreground">{name}</dt>
      <dd className="font-devanagari font-medium">{children}</dd>
    </div>
  );
}

/* ───────────────────────────── Forms ───────────────────────────── */

const TAB_TERM: Record<FormsTab, string> = {
  tin: 'तिङन्तम्',
  krt: 'कृदन्तम्',
  heritage: 'धातुरूपाणि'
};

function FormsWorkspace({
  dhatu,
  root,
  view,
  onChange
}: {
  dhatu: Dhatu;
  root: RootInfo;
  view: FormsView;
  onChange: (patch: Partial<FormsView>) => void;
}) {
  const heritage = useQuery(paradigmsQuery(dhatu.root));
  const args: DhatuArgs = { code: root.code, sanadi: view.sanadi, upasargas: view.upa };
  const trigger = 'h-8 flex-none gap-1.5 px-3';
  return (
    <section aria-label="Forms">
      <Tabs
        value={view.tab}
        onValueChange={(v) => onChange({ tab: v as FormsTab })}
        className="gap-4"
      >
        <Collapsible className="flex flex-col gap-3">
          <div className="flex flex-wrap items-center gap-x-1 gap-y-2">
            <TabsList className="max-w-full flex-wrap justify-start gap-0.5 rounded-xl group-data-horizontal/tabs:h-auto">
              <TabsTrigger value="tin" className={trigger}>
                <SproutIcon className="max-sm:hidden" aria-hidden />
                <span className="font-devanagari">तिङन्तम्</span>
                <span className="text-xs font-normal max-sm:hidden">Conjugation</span>
              </TabsTrigger>
              <TabsTrigger value="krt" className={trigger}>
                <TablePropertiesIcon className="max-sm:hidden" aria-hidden />
                <span className="font-devanagari">कृदन्तम्</span>
                <span className="text-xs font-normal max-sm:hidden">Kṛdanta</span>
              </TabsTrigger>
              {heritage.data?.length ? (
                <TabsTrigger value="heritage" className={trigger}>
                  <LibraryIcon className="max-sm:hidden" aria-hidden />
                  Heritage
                </TabsTrigger>
              ) : null}
            </TabsList>
            <TermInfoIcon term={TAB_TERM[view.tab]} />
            {view.tab === 'heritage' ? null : <DeriveToggle view={view} />}
          </div>
          {view.tab === 'heritage' ? null : (
            <CollapsibleContent>
              <DhatuControlsBar
                sanadi={view.sanadi}
                upa={view.upa}
                onSanadi={(sanadi) => onChange({ sanadi })}
                onUpa={(upa) => onChange({ upa })}
                className="animate-surface rounded-xl border bg-card px-4 py-3"
              />
            </CollapsibleContent>
          )}
        </Collapsible>
        <TabsContent value="tin" className="animate-surface">
          <DhatuConjugations
            dhatu={args}
            prayoga={view.prayoga}
            onPrayoga={(prayoga) => onChange({ prayoga })}
          />
        </TabsContent>
        <TabsContent value="krt" className="animate-surface">
          <DhatuKrdantas dhatu={args} />
        </TabsContent>
        <TabsContent value="heritage" className="animate-surface">
          <InflectionSection query={dhatu.root} embedded />
        </TabsContent>
      </Tabs>
    </section>
  );
}

/** Folds the sanādi / upasarga strip; names what is chosen while it is folded. */
function DeriveToggle({ view }: { view: FormsView }) {
  const chosen = [...view.upa, ...view.sanadi.map((s) => SANADI_LABEL[s])];
  return (
    <CollapsibleTrigger
      render={<Button variant="ghost" size="sm" className="group/derive ml-auto" />}
    >
      {chosen.length > 0 ? (
        <span className="font-devanagari text-primary">{chosen.join(' + ')}</span>
      ) : (
        <span className="text-muted-foreground">Sanādi &amp; upasarga</span>
      )}
      <ChevronDownIcon
        className="transition-transform group-data-panel-open/derive:rotate-180"
        aria-hidden
      />
    </CollapsibleTrigger>
  );
}

/* ───────────────────────────── Dhātu works ───────────────────────────── */

function DhatuWorks({ works }: { works: DictEntries[] }) {
  if (works.length === 0) return null;
  return (
    <section aria-labelledby="dhatu-works" className="flex flex-col gap-3">
      <div className="flex items-baseline gap-x-2">
        <h2 id="dhatu-works" className="font-devanagari text-xl font-bold">
          धातुवृत्तयः
        </h2>
        <span className="text-sm text-muted-foreground">Works on this root</span>
        <TermInfoIcon term="धातुवृत्तयः" className="self-center" />
      </div>
      <Tabs defaultValue={works[0]!.dictionary.slug} className="gap-3">
        <TabsList className="max-w-full flex-wrap justify-start gap-0.5 rounded-xl group-data-horizontal/tabs:h-auto">
          {works.map(({ dictionary: d, entries }) => (
            <TabsTrigger
              key={d.slug}
              value={d.slug}
              title={d.name}
              className="h-8 flex-none px-3 font-devanagari"
            >
              {d.short_name}
              <span className="font-sans text-xs font-normal text-muted-foreground tabular-nums">
                · {entries.length}
              </span>
            </TabsTrigger>
          ))}
        </TabsList>
        {works.map(({ dictionary: d, entries }) => (
          <TabsContent key={d.slug} value={d.slug} className="animate-surface">
            <div className="overflow-hidden rounded-2xl border bg-card shadow-sm">
              <p className="border-b bg-muted/40 px-4 py-2 text-xs font-medium text-muted-foreground sm:px-6">
                {d.name}
              </p>
              <div className="divide-y">
                {entries.map((entry) => (
                  <article key={entry.id} className="flex flex-col gap-1.5 px-4 py-4 sm:px-6">
                    <div className="flex items-center gap-1">
                      <h3 className="text-xl font-semibold">
                        <EntryHeadword headword={entry.headword} />
                      </h3>
                      <NewTabRouteIcon
                        to="/entry/$id"
                        params={{ id: String(entry.id) }}
                        preload={false}
                        label="Open entry in new tab"
                      />
                    </div>
                    <EntrySenses senses={entry.senses} />
                  </article>
                ))}
              </div>
            </div>
          </TabsContent>
        ))}
      </Tabs>
    </section>
  );
}
