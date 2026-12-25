// Cross-references opened in place: a sūtra, a root, a dictionary entry or a declension in a side
// sheet, with the full page one click away in a new tab. Nothing here leaves the current page.
// Each is a view (`useEntryView` …) that the sheets here, and the agent's popovers and dialogs
// (`components/agent/preview/`), lay out in their own frame.
//
// Import rule: `entry.tsx`, `ashta-text.tsx` and `vidyut/derivation.tsx` may import this file, so it
// must not import them (statically): the senses are rendered here, and the vidyut table, which
// pulls in the derivation sheet, is loaded when a declension is first opened.
import { Suspense, lazy, useState, type MouseEvent, type ReactNode } from 'react';
import { useRouter } from '@tanstack/react-router';
import { useQuery } from '@tanstack/react-query';
import { ChevronDownIcon } from 'lucide-react';
import { dhatuQuery, entryQuery, sutraQuery } from '@/lib/api/client';
import type { DictEntries } from '@/lib/api/types';
import type { ChantClip } from '@/lib/ashtadhyayi';
import { GANA_INFO, lookupGrammarTerm } from '@/lib/grammar-terms';
import { subantaQuery, type LingaId, type StemArgs } from '@/lib/vidyut/api';
import { LINGAS, LINGA_LABEL, VACANAS, VIBHAKTIS } from '@/lib/vidyut/labels';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import {
  Sheet,
  SheetContent,
  SheetDescription,
  SheetHeader,
  SheetTitle
} from '@/components/ui/sheet';
import { Skeleton } from '@/components/ui/skeleton';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs';
import { GrammarTerm, NewTabRouteIcon, TermInfoIcon } from '@/components/grammar/term-info';
import { ChantButton, ChantError, useChant } from '@/components/sutra/chant';
import { ErrorNote, LoadingBlock, Segmented } from '@/components/vidyut/controls';
import { cn } from '@/lib/utils';
import { DataList } from './entry-data';
import { DirectionTag } from './filter';
import { KIND_ACCENT } from './kind';
import { SenseHtml } from './sense';

const FormsTable = lazy(() =>
  import('@/components/vidyut/forms-table').then((m) => ({ default: m.FormsTable }))
);
const DerivationProvider = lazy(() =>
  import('@/components/vidyut/derivation').then((m) => ({ default: m.DerivationProvider }))
);

interface QuickSheetProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
}

/** The last non-null value: callers clear theirs on close, while the sheet still slides out. */
export function useLast<T>(value: T | null): T | null {
  const [last, setLast] = useState(value);
  if (value !== null && value !== last) setLast(value);
  return value ?? last;
}

/**
 * What a quick view shows, whatever holds it: the side sheets here, or a popover or dialog (the
 * agent's previews).
 */
export interface QuickView {
  /** Numbers and badges, on the line above the title. */
  badges?: ReactNode;
  /** The rest of that line. */
  description?: ReactNode;
  title: ReactNode;
  /** Under the title: facts, a chant, a gender picker. */
  below?: ReactNode;
  /** The full page, in a new tab. */
  page?: ReactNode;
  body: ReactNode;
}

/** Word links inside the text (`a[data-q]`) run a search: in a new tab, not over this page. */
export function useSearchInNewTab() {
  const router = useRouter();
  return (e: MouseEvent<HTMLElement>) => {
    const q = (e.target as HTMLElement).closest('a[data-q]')?.getAttribute('data-q');
    if (!q) return;
    e.preventDefault();
    e.stopPropagation();
    const { href } = router.buildLocation({ to: '/', search: { q, mode: 'sa' } });
    window.open(href, '_blank', 'noopener,noreferrer');
  };
}

/* ───────────────────────────── Shell ───────────────────────────── */

function QuickSheet({
  open,
  onOpenChange,
  view,
  className
}: QuickSheetProps & { view: QuickView; className?: string }) {
  const onClickCapture = useSearchInNewTab();
  return (
    <Sheet open={open} onOpenChange={onOpenChange}>
      <SheetContent side="right" headerActions={view.page} className={cn('gap-0', className)}>
        <SheetHeader className="gap-2 border-b bg-linear-to-br from-primary/10 via-transparent to-saffron/10 p-4 pr-12 sm:p-6 sm:pr-12">
          {view.badges || view.description ? (
            <div className="flex min-h-6 flex-wrap items-center gap-2">
              {view.badges}
              {view.description ? (
                <SheetDescription className="text-xs" render={<div />}>
                  {view.description}
                </SheetDescription>
              ) : null}
            </div>
          ) : null}
          <SheetTitle className="deva-display text-2xl sm:text-3xl">{view.title}</SheetTitle>
          {view.below}
        </SheetHeader>
        <div
          onClickCapture={onClickCapture}
          className="min-h-0 flex-1 overflow-y-auto overscroll-contain p-4 sm:p-6"
        >
          {view.body}
        </div>
      </SheetContent>
    </Sheet>
  );
}

function ReadingSkeleton({ label }: { label: string }) {
  return (
    <div className="flex flex-col gap-3" role="status" aria-label={label}>
      <Skeleton className="h-8 w-2/3 rounded-lg" />
      <Skeleton className="h-28 rounded-xl" />
      <Skeleton className="h-40 rounded-xl" />
    </div>
  );
}

/** Entries longer than this (HTML chars) start clipped when others follow them. */
const CLIP_CHARS = 1400;

/** An entry's senses. `clip` folds a long one so the entries below it stay within reach. */
export function Senses({ senses, clip = false }: { senses: string[]; clip?: boolean }) {
  const [expanded, setExpanded] = useState(false);
  const foldable = clip && senses.reduce((n, s) => n + s.length, 0) > CLIP_CHARS;
  return (
    <div>
      <div
        className={cn(
          foldable &&
            !expanded &&
            'max-h-72 overflow-hidden [mask-image:linear-gradient(to_bottom,black_70%,transparent)]'
        )}
      >
        {senses.length === 1 ? (
          <SenseHtml html={senses[0]!} />
        ) : (
          <ol className="space-y-1.5">
            {senses.map((html, i) => (
              <li key={i} className="flex gap-2.5">
                <span className="mt-[0.45rem] shrink-0 text-xs text-muted-foreground tabular-nums">
                  {i + 1}.
                </span>
                <SenseHtml html={html} className="min-w-0 flex-1" />
              </li>
            ))}
          </ol>
        )}
      </div>
      {foldable ? (
        <Button
          variant="ghost"
          size="sm"
          className="mt-1"
          onClick={() => setExpanded((v) => !v)}
          aria-expanded={expanded}
        >
          {expanded ? 'Show less' : 'Show all'}
          <ChevronDownIcon
            className={cn('transition-transform', expanded && 'rotate-180')}
            aria-hidden
          />
        </Button>
      ) : null}
    </div>
  );
}

/** One tab per commentary / dhātu work. `title` is the sheet's own heading, not repeated below. */
function Works({ works, title, empty }: { works: DictEntries[]; title: string; empty: string }) {
  if (works.length === 0) return <p className="text-sm text-muted-foreground">{empty}</p>;
  return (
    <Tabs defaultValue={works[0]!.dictionary.slug} className="gap-4">
      <TabsList className="max-w-full flex-wrap justify-start gap-0.5 rounded-xl group-data-horizontal/tabs:h-auto">
        {works.map(({ dictionary: d }) => (
          <TabsTrigger
            key={d.slug}
            value={d.slug}
            title={d.name}
            className="h-7 flex-none px-2.5 font-devanagari"
          >
            {d.short_name}
          </TabsTrigger>
        ))}
      </TabsList>
      {works.map(({ dictionary: d, entries }) => (
        <TabsContent key={d.slug} value={d.slug} className="animate-surface flex flex-col gap-4">
          <p className="text-xs font-medium text-muted-foreground">{d.name}</p>
          {entries.map((entry) => (
            <article key={entry.id} className="flex flex-col gap-1">
              {entries.length > 1 || entry.headword !== title ? (
                <div className="flex items-center gap-1">
                  <h3 className="font-devanagari text-lg font-semibold">{entry.headword}</h3>
                  <NewTabRouteIcon
                    to="/entry/$id"
                    params={{ id: String(entry.id) }}
                    label="Open entry in new tab"
                    preload={false}
                  />
                </div>
              ) : null}
              <Senses senses={entry.senses} clip={entries.length > 1} />
            </article>
          ))}
        </TabsContent>
      ))}
    </Tabs>
  );
}

/* ───────────────────────────── Sūtra ───────────────────────────── */

/** A sūtra with its chant and commentaries. `id` stays set while its holder closes. */
export function useSutraView(id: string | null, enabled: boolean): QuickView {
  const q = useQuery({ ...sutraQuery(id ?? ''), enabled: enabled && id !== null });
  const sutra = q.data?.sutra;
  return {
    page: id ? (
      <NewTabRouteIcon
        to="/sutra/$id"
        params={{ id }}
        label="Open sūtra page in new tab"
        preload={false}
      />
    ) : null,
    badges: (
      <Badge variant="secondary" className="tabular-nums">
        {id}
      </Badge>
    ),
    description: sutra ? (
      <>
        <GrammarTerm term="अध्यायः" label={`Adhyāya ${sutra.adhyaya}`} side="bottom" />
        {' · '}
        <GrammarTerm term="पादः" label={`Pāda ${sutra.pada}`} side="bottom" />
        {' · '}
        <GrammarTerm term="सूत्रम्" label={`Sūtra ${sutra.num}`} side="bottom" />
      </>
    ) : null,
    title: sutra?.text ?? <span className="font-sans text-base">Sūtra {id}</span>,
    below: sutra ? (
      // Keyed: another sūtra stops the chant.
      <SheetChant
        key={sutra.id}
        clip={{ adhyaya: sutra.adhyaya, pada: sutra.pada, num: sutra.num }}
        text={sutra.text}
      />
    ) : null,
    body: q.isError ? (
      <ErrorNote error={q.error} />
    ) : q.data ? (
      <Works
        key={q.data.sutra.id}
        works={q.data.commentaries}
        title={q.data.sutra.text}
        empty="No commentary on this sūtra is indexed yet."
      />
    ) : (
      <ReadingSkeleton label="Loading sūtra" />
    )
  };
}

export function SutraQuickSheet({
  sutraId,
  open,
  onOpenChange
}: QuickSheetProps & {
  /** `6.1.077` */
  sutraId: string | null;
}) {
  const id = useLast(sutraId);
  const view = useSutraView(id, open);
  return (
    <QuickSheet
      open={open && id !== null}
      onOpenChange={onOpenChange}
      className="sm:max-w-2xl"
      view={view}
    />
  );
}

function SheetChant({ clip, text }: { clip: ChantClip; text: string }) {
  const chant = useChant();
  return (
    <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
      <ChantButton chant={chant} clip={clip} name={text}>
        Listen
      </ChantButton>
      <ChantError chant={chant} clip={clip} />
    </div>
  );
}

/* ───────────────────────────── Dhātu ───────────────────────────── */

/** A root of the Dhātupāṭha with its class, voice, iṭ and the works on it. */
export function useDhatuView(id: number | null, enabled: boolean): QuickView {
  const q = useQuery({ ...dhatuQuery(id ?? 0), enabled: enabled && id !== null });
  const dhatu = q.data?.dhatu;
  const gana = dhatu ? GANA_INFO[dhatu.gana - 1] : undefined;
  return {
    page:
      id !== null ? (
        <NewTabRouteIcon
          to="/dhatu/$id"
          params={{ id: String(id) }}
          label="Open dhātu page in new tab"
          preload={false}
        />
      ) : null,
    badges: dhatu ? (
      <Badge variant="secondary" className="tabular-nums">
        {dhatu.number}
      </Badge>
    ) : null,
    description: 'Dhātu · verbal root',
    title: dhatu ? (
      <>
        {dhatu.upadesha}{' '}
        <span className="text-lg font-medium text-muted-foreground">{dhatu.artha}</span>
      </>
    ) : (
      <span className="font-sans text-base">Dhātu</span>
    ),
    below: dhatu ? (
      <>
        <dl className="flex flex-wrap items-center gap-2">
          <Fact name="Root">
            <span className="font-devanagari">{dhatu.root}</span>
          </Fact>
          {gana ? (
            <Fact name="Gaṇa">
              <GrammarTerm
                term={gana.sa}
                side="bottom"
                label={
                  <>
                    <span className="tabular-nums">{gana.gana}</span>{' '}
                    <span className="font-devanagari">{gana.sa}</span>
                  </>
                }
              />
            </Fact>
          ) : null}
          {dhatu.pada ? (
            <Fact name="Pada">
              <GrammarTerm
                term={dhatu.pada}
                label={lookupGrammarTerm(dhatu.pada)?.sa}
                side="bottom"
                className="font-devanagari"
              />
            </Fact>
          ) : null}
          {dhatu.it ? (
            <Fact name="Iṭ">
              <GrammarTerm term={dhatu.it} side="bottom" className="font-devanagari" />
            </Fact>
          ) : null}
        </dl>
        {dhatu.extra ? (
          <p className="font-devanagari text-sm leading-relaxed text-muted-foreground">
            {dhatu.extra}
          </p>
        ) : null}
      </>
    ) : null,
    body: q.isError ? (
      <ErrorNote error={q.error} />
    ) : q.data ? (
      <Works
        key={q.data.dhatu.id}
        works={q.data.works}
        title={q.data.dhatu.upadesha}
        empty="No work on this root is indexed yet."
      />
    ) : (
      <ReadingSkeleton label="Loading dhātu" />
    )
  };
}

export function DhatuQuickSheet({
  dhatuId,
  open,
  onOpenChange
}: QuickSheetProps & { dhatuId: number | null }) {
  const id = useLast(dhatuId);
  const view = useDhatuView(id, open);
  return (
    <QuickSheet
      open={open && id !== null}
      onOpenChange={onOpenChange}
      className="sm:max-w-2xl"
      view={view}
    />
  );
}

function Fact({ name, children }: { name: string; children: ReactNode }) {
  return (
    <div className="flex items-baseline gap-1.5 rounded-lg border bg-card/70 px-2.5 py-1 text-sm">
      <dt className="text-xs text-muted-foreground">{name}</dt>
      <dd className="font-medium">{children}</dd>
    </div>
  );
}

/* ───────────────────────────── Entry ───────────────────────────── */

/** One dictionary entry in full. */
export function useEntryView(id: number | null, enabled: boolean): QuickView {
  const q = useQuery({ ...entryQuery(id ?? 0), enabled: enabled && id !== null });
  const dictionary = q.data?.dictionary;
  return {
    page:
      id !== null ? (
        <NewTabRouteIcon
          to="/entry/$id"
          params={{ id: String(id) }}
          label="Open entry in new tab"
          preload={false}
        />
      ) : null,
    badges: dictionary ? (
      <>
        <span
          className={cn(
            'shrink-0 rounded-md px-1.5 py-0.5 font-devanagari text-xs font-bold ring-1',
            KIND_ACCENT[dictionary.kind].badge
          )}
        >
          {dictionary.short_name}
        </span>
        <DirectionTag dictionary={dictionary} />
      </>
    ) : null,
    description: dictionary?.name,
    title: q.data?.entry.headword ?? <span className="font-sans text-base">Entry</span>,
    body: q.isError ? (
      <ErrorNote error={q.error} />
    ) : q.data ? (
      <div className="animate-surface flex flex-col gap-4">
        <Senses senses={q.data.entry.senses} />
        <DataList
          slug={q.data.dictionary.slug}
          data={q.data.entry.data}
          className="border-t pt-3"
        />
      </div>
    ) : (
      <ReadingSkeleton label="Loading entry" />
    )
  };
}

export function EntryQuickSheet({
  entryId,
  open,
  onOpenChange
}: QuickSheetProps & { entryId: number | null }) {
  const id = useLast(entryId);
  const view = useEntryView(id, open);
  return (
    <QuickSheet
      open={open && id !== null}
      onOpenChange={onOpenChange}
      className="sm:max-w-xl"
      view={view}
    />
  );
}

/* ───────────────────────────── Declension ───────────────────────────── */

const ALL_LINGAS: LingaId[] = LINGAS.map((l) => l.id);

/** The genders on offer and the one shown. A picked gender counts only for the stem it was picked on. */
function useLingaChoice(
  stem: StemArgs | null,
  lingas: LingaId[] | undefined,
  defaultLinga: LingaId | undefined
) {
  const choices = lingas?.length ? lingas : ALL_LINGAS;
  const initial = defaultLinga && choices.includes(defaultLinga) ? defaultLinga : choices[0]!;
  const key = `${JSON.stringify(stem)}|${initial}`;
  const [picked, setPicked] = useState<{ key: string; linga: LingaId } | null>(null);
  return {
    choices,
    linga: picked?.key === key ? picked.linga : initial,
    pick: (linga: LingaId) => setPicked({ key, linga })
  };
}

/** The sheet's heading, and the stem as text for the Nāma page (which needs it for derived ones). */
function stemNames(stem: StemArgs | null, label?: string, stems?: string[]) {
  const typed = stem?.kind === 'basic' ? stem.stem : undefined;
  return {
    name: label ?? stems?.join(' / ') ?? typed ?? 'Declension',
    pageStem: typed ?? stems?.[0] ?? label
  };
}

export interface DeclensionArgs {
  stem: StemArgs | null;
  /** Heading; the stem as vidyut spells it by default. */
  label?: string;
  /** Gender shown first; else the first of `lingas`. */
  defaultLinga?: LingaId;
  /** Genders the stem has; all three by default. */
  lingas?: LingaId[];
}

/** The 8 × 3 declension of a stem, by gender; each form opens its prakriyā on top. */
export function useDeclensionView(
  { stem, label, defaultLinga, lingas }: DeclensionArgs,
  enabled: boolean
): QuickView {
  const { choices, linga, pick } = useLingaChoice(stem, lingas, defaultLinga);
  const q = useQuery({
    ...subantaQuery(stem ?? { kind: 'basic', stem: '' }, linga),
    enabled: enabled && stem !== null
  });
  const { name, pageStem } = stemNames(stem, label, q.data?.stems);
  return {
    page:
      stem && pageStem ? (
        <NewTabRouteIcon
          to="/vidyut/nama"
          search={{ stem: pageStem, linga, from: stem.kind === 'basic' ? undefined : stem }}
          label="Open declension in new tab"
          preload={false}
        />
      ) : null,
    description: 'Declension · click a form for its derivation',
    title: name,
    below: <LingaPicker choices={choices} value={linga} onChange={pick} />,
    body: q.isError ? (
      <ErrorNote error={q.error} />
    ) : q.data && stem ? (
      <DeclensionTable
        stem={stem}
        linga={linga}
        name={q.data.stems.join(' / ')}
        forms={q.data.forms}
      />
    ) : (
      <LoadingBlock rows={8} label="Declining" />
    )
  };
}

export function DeclensionQuickSheet({
  stem: stemProp,
  label,
  defaultLinga,
  lingas,
  open,
  onOpenChange
}: QuickSheetProps & DeclensionArgs) {
  const stem = useLast(stemProp);
  const view = useDeclensionView({ stem, label, defaultLinga, lingas }, open);
  return (
    <QuickSheet
      open={open && stem !== null}
      onOpenChange={onOpenChange}
      className="sm:max-w-2xl"
      view={view}
    />
  );
}

function LingaPicker({
  choices,
  value,
  onChange
}: {
  choices: LingaId[];
  value: LingaId;
  onChange: (l: LingaId) => void;
}) {
  return (
    <div className="flex flex-wrap items-center gap-1">
      {choices.length > 1 ? (
        <Segmented
          size="sm"
          label="Liṅga"
          value={value}
          onChange={onChange}
          options={choices.map((l) => ({
            id: l,
            label: <span className="font-devanagari">{LINGA_LABEL[l]}</span>
          }))}
        />
      ) : (
        <Badge variant="secondary" className="font-devanagari">
          {LINGA_LABEL[value]}
        </Badge>
      )}
      <TermInfoIcon term={LINGA_LABEL[value]} side="bottom" />
    </div>
  );
}

function DeclensionTable({
  stem,
  linga,
  name,
  forms
}: {
  stem: StemArgs;
  linga: LingaId;
  name: string;
  forms: string[][][];
}) {
  return (
    <Suspense fallback={<LoadingBlock rows={8} label="Declining" />}>
      {/* Its own provider: the sheet also opens on pages without one, and the derivation must be a
          child of this sheet to stack on it. */}
      <DerivationProvider>
        <FormsTable
          className="animate-surface"
          rows={VIBHAKTIS.map((v) => v.label)}
          cols={VACANAS.map((v) => v.label)}
          cells={forms}
          specFor={(ri, ci) => ({
            kind: 'subanta',
            stem,
            linga,
            vibhakti: VIBHAKTIS[ri]!.id,
            vacana: VACANAS[ci]!.id
          })}
          contextFor={(ri, ci) =>
            `${name} · ${LINGA_LABEL[linga]} · ${VIBHAKTIS[ri]!.label} ${VACANAS[ci]!.label}`
          }
        />
      </DerivationProvider>
    </Suspense>
  );
}
