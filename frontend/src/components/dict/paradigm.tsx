import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import { Link } from '@tanstack/react-router';
import { useQueries, useQuery } from '@tanstack/react-query';
import { ExternalLinkIcon, SearchIcon, XIcon } from 'lucide-react';
import { paradigmQuery, paradigmsQuery, sutrasQuery } from '@/lib/api/client';
import {
  PARADIGM_SOURCE_LABELS,
  type FormAnalysis,
  type Paradigm,
  type ParadigmNote,
  type ParadigmSource,
  type ParadigmSummary,
  type ParadigmTable
} from '@/lib/api/types';
import { lookupGrammarTerm } from '@/lib/grammar-terms';
import { matchKey, useTextCandidates } from '@/lib/sutra-match';
import { GrammarTerm, NewTabRouteIcon, TermInfoIcon } from '@/components/grammar/term-info';
import { useLipiInput } from '@/components/lipi/typing';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent } from '@/components/ui/card';
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle
} from '@/components/ui/dialog';
import { InputGroup, InputGroupAddon, InputGroupInput } from '@/components/ui/input-group';
import { Skeleton } from '@/components/ui/skeleton';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs';
import { cn } from '@/lib/utils';
import { SutraQuickSheet } from './quick-view';
import { SenseHtml } from './sense';

/** Whose table it is. The curated Pāṇinian ones stand out in the primary green. */
export function ParadigmSourceBadge({
  source,
  brief = false
}: {
  source: ParadigmSource;
  /** `Heritage` alone, where the kind of table is plain from what stands beside it. */
  brief?: boolean;
}) {
  if (source === 'ashtadhyayi_shabda')
    return (
      <Badge
        variant="outline"
        className="border-primary/25 bg-primary/10 text-primary"
        title="Curated declension of ashtadhyayi.com"
      >
        {PARADIGM_SOURCE_LABELS[source]}
      </Badge>
    );
  return (
    <Badge variant="secondary" title="Sanskrit Heritage inflection tables">
      {brief ? 'Heritage' : `Heritage · ${PARADIGM_SOURCE_LABELS[source]}`}
    </Badge>
  );
}

type GridTableT = Extract<ParadigmTable, { rows: unknown }>;
type ListTableT = Extract<ParadigmTable, { list: unknown }>;

function isGridTable(t: ParadigmTable): t is GridTableT {
  return 'rows' in t;
}

/** Cell numbers parallel to `tables`: grid → rows of cell numbers; list → item numbers. */
type TableNums = { kind: 'grid'; rows: number[][] } | { kind: 'list'; items: number[] };

function numberTables(tables: ParadigmTable[]): TableNums[] {
  let n = 0;
  return tables.map((t) => {
    if (isGridTable(t)) {
      return { kind: 'grid', rows: t.rows.map((r) => r.cells.map(() => n++)) };
    }
    return { kind: 'list', items: t.list.map(() => n++) };
  });
}

const HIGHLIGHT_CELL = 'bg-primary/15 ring-1 ring-primary/50 ring-inset';

/**
 * Renders one grid table (declension row-labels × cols, conjugation puruṣa × vacana).
 * `corner` is the top-left header cell (declension label); pass null when the
 * label is shown as a caption instead (conjugation voices).
 */
function GridTable({
  table,
  nums,
  highlight,
  corner,
  firstNum,
  firstRefCb
}: {
  table: GridTableT;
  nums: Extract<TableNums, { kind: 'grid' }>;
  highlight: Set<number>;
  corner: string | null;
  firstNum: number | null;
  firstRefCb: (el: HTMLElement | null) => void;
}) {
  return (
    <div className="overflow-x-auto rounded-xl border bg-card">
      <table className="table-grammar">
        <thead>
          <tr>
            <th scope="col" aria-label={corner ?? 'Form'}>
              {corner ? <GrammarTerm term={corner} /> : null}
            </th>
            {table.cols.map((c) => (
              <th key={c} scope="col">
                <GrammarTerm term={c} />
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {table.rows.map((row, ri) => (
            <tr key={ri}>
              <th scope="row">
                <GrammarTerm term={row.label} />
              </th>
              {row.cells.map((forms, ci) => {
                const num = nums.rows[ri]?.[ci] ?? -1;
                return (
                  <td
                    key={ci}
                    data-cell={num}
                    ref={num === firstNum ? firstRefCb : undefined}
                    className={cn(highlight.has(num) && HIGHLIGHT_CELL)}
                  >
                    {forms.length === 0 ? (
                      <span className="text-muted-foreground/60">—</span>
                    ) : (
                      <span className="flex flex-col gap-0.5">
                        {forms.map((f) => (
                          <span key={f}>{f}</span>
                        ))}
                      </span>
                    )}
                  </td>
                );
              })}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

function ListTable({
  table,
  nums,
  highlight,
  firstNum,
  firstRefCb
}: {
  table: ListTableT;
  nums: Extract<TableNums, { kind: 'list' }>;
  highlight: Set<number>;
  firstNum: number | null;
  firstRefCb: (el: HTMLElement | null) => void;
}) {
  return (
    <dl className="divide-y overflow-hidden rounded-xl border bg-card">
      {table.list.map((item, i) => {
        const num = nums.items[i] ?? -1;
        return (
          <div
            key={i}
            data-cell={num}
            ref={num === firstNum ? firstRefCb : undefined}
            className={cn(
              'flex flex-wrap items-center gap-x-3 gap-y-1 px-3.5 py-2',
              highlight.has(num) && HIGHLIGHT_CELL
            )}
          >
            <dt className="w-28 shrink-0 font-devanagari text-sm font-medium text-muted-foreground">
              <GrammarTerm term={item.label} />
            </dt>
            <dd className="min-w-0 flex-1 font-devanagari text-base">{item.text}</dd>
            <dd className="flex flex-wrap gap-1.5">
              {item.forms.map((f) => (
                <Link
                  key={f}
                  to="/"
                  search={{ q: f }}
                  target="_blank"
                  rel="noopener noreferrer"
                  preload={false}
                  title={`Search ${f} in a new tab`}
                  className="inline-flex items-center gap-1 rounded-md border bg-muted/40 px-2 py-0.5 font-devanagari text-sm text-foreground/85 transition-colors hover:border-primary/50 hover:text-primary focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none"
                >
                  {f}
                  <ExternalLinkIcon className="size-3 opacity-50" aria-hidden />
                </Link>
              ))}
            </dd>
          </div>
        );
      })}
    </dl>
  );
}

/** Tables of one conjugation `group` (one tab): sections per lakāra title. */
function ConjugationGroup({
  tables,
  indexes,
  nums,
  highlight,
  firstNum,
  firstRefCb
}: {
  tables: ParadigmTable[];
  indexes: number[];
  nums: TableNums[];
  highlight: Set<number>;
  firstNum: number | null;
  firstRefCb: (el: HTMLElement | null) => void;
}) {
  const sections = useMemo(() => {
    const out: { title: string | null; idx: number[] }[] = [];
    for (const i of indexes) {
      const title = tables[i]?.title ?? null;
      const last = out[out.length - 1];
      if (last && last.title === title) last.idx.push(i);
      else out.push({ title, idx: [i] });
    }
    return out;
  }, [tables, indexes]);

  return (
    <div className="flex flex-col gap-6">
      {sections.map((s, si) => {
        const gridIdx = s.idx.filter((i) => nums[i]?.kind === 'grid');
        const listIdx = s.idx.filter((i) => nums[i]?.kind === 'list');
        return (
          <section key={`${s.title ?? ''}-${si}`} aria-label={s.title ?? 'forms'}>
            {s.title ? (
              <h4 className="mb-2 font-devanagari text-lg font-semibold">
                <GrammarTerm term={s.title} />
              </h4>
            ) : null}
            {gridIdx.length > 0 ? (
              <div className="grid grid-cols-1 gap-3 md:grid-cols-2 xl:grid-cols-3">
                {gridIdx.map((i) => {
                  const t = tables[i];
                  const n = nums[i];
                  if (!t || !n || !isGridTable(t) || n.kind !== 'grid') return null;
                  return (
                    <figure key={i} className="flex min-w-0 flex-col gap-1">
                      {t.label ? (
                        <figcaption className="px-0.5 font-devanagari text-sm font-medium text-muted-foreground">
                          <GrammarTerm term={t.label} />
                        </figcaption>
                      ) : null}
                      <GridTable
                        table={t}
                        nums={n}
                        highlight={highlight}
                        corner={null}
                        firstNum={firstNum}
                        firstRefCb={firstRefCb}
                      />
                    </figure>
                  );
                })}
              </div>
            ) : null}
            {listIdx.map((i) => {
              const t = tables[i];
              const n = nums[i];
              if (!t || !n || isGridTable(t) || n.kind !== 'list') return null;
              return (
                <ListTable
                  key={i}
                  table={t}
                  nums={n}
                  highlight={highlight}
                  firstNum={firstNum}
                  firstRefCb={firstRefCb}
                />
              );
            })}
          </section>
        );
      })}
    </div>
  );
}

/* ───────────────────────────── Word note ───────────────────────────── */

/** The word's meanings, above its table. */
function NoteMeaning({ note }: { note: ParadigmNote }) {
  const glosses = [
    { lang: 'en', text: note.artha_en },
    { lang: 'hi', text: note.artha_hi }
  ].filter((g) => g.text);
  if (!note.artha && glosses.length === 0) return null;
  return (
    <div className="flex flex-col gap-0.5 px-0.5">
      {note.artha ? (
        <p lang="sa" className="font-devanagari text-[15px] leading-relaxed text-pretty">
          {note.artha}
        </p>
      ) : null}
      {glosses.map((g) => (
        <p
          key={g.lang}
          lang={g.lang}
          className={cn(
            'text-sm leading-relaxed text-pretty text-muted-foreground',
            g.lang === 'hi' && 'font-devanagari'
          )}
        >
          {g.text}
        </p>
      ))}
    </div>
  );
}

/** How the word is formed, what its forms depend on and where the Kaumudīs treat it. */
function NoteDetails({ note }: { note: ParadigmNote }) {
  const { vyutpatti, notes, info, rules, sk, lsk } = note;
  if (!vyutpatti && !notes && !info && !rules?.length && !sk?.length && !lsk?.length) return null;
  return (
    <dl className="flex flex-col gap-3 border-t px-0.5 pt-3">
      {rules?.length ? (
        <NoteRow name="Rules">
          <NoteRules rules={rules} />
        </NoteRow>
      ) : null}
      {vyutpatti ? (
        <NoteRow name="Etymology">
          <SenseHtml html={vyutpatti} className="font-devanagari" />
        </NoteRow>
      ) : null}
      {notes ? (
        <NoteRow name="Notes">
          <SenseHtml html={notes} className="font-devanagari" />
        </NoteRow>
      ) : null}
      {info ? (
        <NoteRow name="Stem class">
          <SenseHtml html={info} className="font-devanagari" />
        </NoteRow>
      ) : null}
      {sk?.length ? <KaumudiRow name="Siddhāntakaumudī" numbers={sk} /> : null}
      {lsk?.length ? <KaumudiRow name="Laghukaumudī" numbers={lsk} /> : null}
    </dl>
  );
}

function NoteRow({ name, children }: { name: string; children: ReactNode }) {
  return (
    <div className="grid gap-x-4 gap-y-0.5 sm:grid-cols-[8rem_minmax(0,1fr)]">
      <dt className="text-xs leading-6 font-medium text-muted-foreground">{name}</dt>
      <dd className="min-w-0">{children}</dd>
    </div>
  );
}

function KaumudiRow({ name, numbers }: { name: string; numbers: number[] }) {
  return (
    <NoteRow name={name}>
      <span className="text-sm leading-6 tabular-nums">{numbers.join(', ')}</span>
    </NoteRow>
  );
}

/**
 * The rules by name. One that is a sūtra word for word opens it in a sheet; the rest are saṃjñās
 * and names of the declension's special cases (`घि`, `आबन्त`), shown as text.
 */
function NoteRules({ rules }: { rules: string[] }) {
  const [sutraId, setSutraId] = useState<string | null>(null);
  const found = useQueries({ queries: rules.map((r) => sutrasQuery(r)) });
  return (
    <>
      <ul className="flex flex-wrap gap-x-2 gap-y-1.5">
        {rules.map((rule, i) => {
          const sutra = found[i]?.data?.find((s) => matchKey(s.text) === matchKey(rule));
          return (
            <li key={rule} className="max-w-full">
              {sutra ? (
                <button
                  type="button"
                  onClick={() => setSutraId(sutra.id)}
                  title="Read the sūtra and its commentaries"
                  className="inline-flex max-w-full flex-wrap items-baseline gap-x-1.5 rounded-md border border-primary/30 bg-primary/5 px-2 py-0.5 text-left font-devanagari text-sm text-primary transition-colors hover:border-primary/60 hover:bg-primary/15 focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none"
                >
                  {sutra.text}
                  <span className="font-sans text-xs tabular-nums opacity-80">
                    {sutra.adhyaya}.{sutra.pada}.{sutra.num}
                  </span>
                </button>
              ) : (
                <span className="inline-block max-w-full rounded-md border px-2 py-0.5 font-devanagari text-sm text-foreground/85">
                  {rule}
                </span>
              )}
            </li>
          );
        })}
      </ul>
      <SutraQuickSheet
        sutraId={sutraId}
        open={sutraId !== null}
        onOpenChange={(open) => !open && setSutraId(null)}
      />
    </>
  );
}

/**
 * Renders a full paradigm. `highlight` lists cell numbers (running counter
 * from 0 over tables: grid cells row-major, list items) to emphasize; the
 * first highlighted cell scrolls into view and its tab opens initially.
 */
export function ParadigmView({
  paradigm,
  highlight = [],
  scrollBody = false
}: {
  paradigm: Paradigm;
  highlight?: number[];
  /** Inside a fixed-height dialog: keeps the group tab bar pinned while only the tables scroll. */
  scrollBody?: boolean;
}) {
  const tables = paradigm.tables;
  const nums = useMemo(() => numberTables(tables), [tables]);
  const highlightSet = useMemo(() => new Set(highlight), [highlight]);
  const firstNum = useMemo(
    () => (highlight.length > 0 ? Math.min(...highlight) : null),
    [highlight]
  );
  const firstRef = useRef<HTMLElement | null>(null);
  const firstRefCb = useCallback((el: HTMLElement | null) => {
    firstRef.current = el;
  }, []);

  // Groups in order of first appearance; null group renders as 'रूपाणि'.
  const groups = useMemo(() => {
    const out: { key: string; label: string; idx: number[] }[] = [];
    tables.forEach((t, i) => {
      const key = t.group ?? '';
      const last = out[out.length - 1];
      if (last && last.key === key) last.idx.push(i);
      else out.push({ key, label: t.group ?? 'रूपाणि', idx: [i] });
    });
    return out;
  }, [tables]);

  // Tab holding the first highlighted cell, else the first tab.
  const defaultTab = useMemo(() => {
    if (firstNum !== null) {
      const g = groups.find((gr) =>
        gr.idx.some((i) => {
          const n = nums[i];
          if (!n) return false;
          return n.kind === 'grid'
            ? n.rows.some((r) => r.includes(firstNum))
            : n.items.includes(firstNum);
        })
      );
      if (g) return g.key;
    }
    return groups[0]?.key ?? '';
  }, [groups, nums, firstNum]);

  const [tab, setTab] = useState(defaultTab);
  useEffect(() => {
    setTab(defaultTab);
  }, [defaultTab]);

  useEffect(() => {
    firstRef.current?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
  }, [tab]);

  const highlightKey = highlight.join(',');
  useEffect(() => {
    firstRef.current?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [highlightKey]);

  if (tables.length === 0) {
    return <p className="text-sm text-muted-foreground">No tables in this paradigm.</p>;
  }

  if (groups.length <= 1) {
    const only = groups[0];
    if (!only) return null;
    const note = tables.find(isGridTable)?.note;
    const content = (
      <div className="flex flex-col gap-3">
        {note ? <NoteMeaning note={note} /> : null}
        {only.idx.map((i) => {
          const t = tables[i];
          const n = nums[i];
          if (!t || !n) return null;
          if (isGridTable(t) && n.kind === 'grid') {
            return (
              <GridTable
                key={i}
                table={t}
                nums={n}
                highlight={highlightSet}
                corner={t.label}
                firstNum={firstNum}
                firstRefCb={firstRefCb}
              />
            );
          }
          if (!isGridTable(t) && n.kind === 'list') {
            return (
              <ListTable
                key={i}
                table={t}
                nums={n}
                highlight={highlightSet}
                firstNum={firstNum}
                firstRefCb={firstRefCb}
              />
            );
          }
          return null;
        })}
        {note ? <NoteDetails note={note} /> : null}
      </div>
    );
    return scrollBody ? (
      <div className="-mx-1 min-h-0 flex-1 overflow-y-auto overscroll-contain px-1 pb-1">
        {content}
      </div>
    ) : (
      content
    );
  }

  return (
    <Tabs
      value={tab}
      onValueChange={setTab}
      className={cn('w-full', scrollBody && 'flex min-h-0 flex-1 flex-col gap-0')}
    >
      <div
        className={cn(
          'flex items-center gap-1',
          scrollBody && 'shrink-0 border-b border-border/60 pb-3'
        )}
      >
        <TabsList className="max-w-full flex-wrap justify-start group-data-horizontal/tabs:h-auto">
          {groups.map((g) => (
            <TabsTrigger key={g.key} value={g.key} className="h-7 flex-none px-3 font-devanagari">
              {g.label}
            </TabsTrigger>
          ))}
        </TabsList>
        <TermInfoIcon term={tab} />
      </div>
      {groups.map((g) => (
        <TabsContent
          key={g.key}
          value={g.key}
          className={cn(
            'animate-surface',
            scrollBody
              ? '-mx-1 mt-0 min-h-0 flex-1 overflow-y-auto overscroll-contain px-1 pt-3 pb-1'
              : 'mt-3'
          )}
        >
          <ConjugationGroup
            tables={tables}
            indexes={g.idx}
            nums={nums}
            highlight={highlightSet}
            firstNum={firstNum}
            firstRefCb={firstRefCb}
          />
        </TabsContent>
      ))}
    </Tabs>
  );
}

/* ───────────────────────────── Dialogs ───────────────────────────── */

/** Fixed dimensions so switching tabs, genders, or paradigms never resizes or jumps the dialog. */
const DIALOG_COMPACT =
  'flex h-[min(85dvh,38rem)] w-[min(36rem,calc(100vw-2rem))] max-w-none flex-col sm:max-w-[36rem] sm:p-6';
const DIALOG_WIDE =
  'flex h-[min(85dvh,48rem)] w-[min(68rem,calc(100vw-2rem))] max-w-none flex-col sm:max-w-[68rem] sm:p-6';

/** Beside the dialog's Close button: the same table as a page, in a new tab. */
function ParadigmTabIcon({ id, cell }: { id: number; cell?: number }) {
  return (
    <NewTabRouteIcon
      to="/paradigm/$id"
      params={{ id: String(id) }}
      search={cell !== undefined ? { cell } : {}}
      preload={false}
      label="Open full paradigm page in new tab"
    />
  );
}

/** What a paradigm is of: `पुमान्`, its kind, `from भू` (the root searched in a new tab). */
export function ParadigmFacts({ paradigm: p }: { paradigm: Paradigm }) {
  // Of `पुमान् · अधस्तात्` only the gender: the meaning stands above the table.
  const label =
    p.source === 'heritage_conj' && !p.label
      ? DERIVED_LABEL
      : p.source === 'ashtadhyayi_shabda' && p.label
        ? genderOf(p.label)
        : p.label;
  return (
    <>
      {label ? (
        <Badge variant="outline" className="h-6 font-devanagari text-foreground">
          <GrammarTerm term={label} label={paradigmName(label)} side="bottom" />
        </Badge>
      ) : null}
      <ParadigmSourceBadge source={p.source} />
      {p.root ? (
        <span className="inline-flex items-center text-sm text-muted-foreground">
          from <span className="ml-1.5 font-devanagari text-base text-foreground">{p.root}</span>
          <NewTabRouteIcon
            to="/"
            search={{ q: p.root }}
            preload={false}
            label={`Search ${p.root} in new tab`}
          />
        </span>
      ) : null}
    </>
  );
}

function ParadigmDialogBody({
  paradigmId,
  highlight
}: {
  paradigmId: number;
  highlight: number[];
}) {
  const query = useQuery(paradigmQuery(paradigmId));

  if (query.isPending) {
    return (
      <div className="flex flex-col gap-3" role="status" aria-label="Loading paradigm">
        <DialogTitle className="sr-only">Inflection table</DialogTitle>
        <Skeleton className="h-9 w-48 rounded-lg" />
        <Skeleton className="h-72 rounded-xl" />
      </div>
    );
  }

  if (query.isError) {
    return (
      <>
        <DialogTitle>Inflection table</DialogTitle>
        <p className="text-sm text-destructive">Failed to load table: {query.error.message}</p>
      </>
    );
  }

  const p = query.data;
  return (
    <div className="flex min-h-0 flex-1 flex-col gap-4">
      <DialogHeader className="shrink-0 gap-1.5">
        <DialogTitle className="deva-display text-2xl sm:text-3xl">{p.lemma}</DialogTitle>
        <DialogDescription className="flex flex-wrap items-center gap-2" render={<div />}>
          <ParadigmFacts paradigm={p} />
        </DialogDescription>
      </DialogHeader>
      <ParadigmView key={p.id} paradigm={p} highlight={highlight} scrollBody />
    </div>
  );
}

/** Switches a dialog between tables. A label not loaded yet is a skeleton. */
function TableChoice({
  choices,
  value,
  onChange
}: {
  choices: { id: number; label: string | null }[];
  value: number;
  onChange: (id: number) => void;
}) {
  return (
    <div role="group" className="flex shrink-0 flex-wrap gap-1.5 pr-16" aria-label="Choose table">
      {choices.map(({ id, label }) =>
        label === null ? (
          <Skeleton key={id} className="h-7 w-24 rounded-lg" />
        ) : (
          <Button
            key={id}
            variant={id === value ? 'default' : 'outline'}
            size="sm"
            className="max-w-full font-devanagari"
            aria-pressed={id === value}
            title={label}
            onClick={() => onChange(id)}
          >
            <span className="max-w-56 truncate">{label}</span>
          </Button>
        )
      )}
    </div>
  );
}

/** Dialog showing one paradigm table (no highlight). Used by inflection sections. */
export function ParadigmDialog({
  paradigmId,
  choices = [],
  onChoose,
  highlight = [],
  wide = false,
  open,
  onOpenChange
}: {
  paradigmId: number;
  /** Tables to switch between in the dialog, with `onChoose`. */
  choices?: ParadigmSummary[];
  onChoose?: (id: number) => void;
  highlight?: number[];
  /** Use the wider fixed layout for multi-table conjugation paradigms. */
  wide?: boolean;
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent
        className={wide ? DIALOG_WIDE : DIALOG_COMPACT}
        headerActions={<ParadigmTabIcon id={paradigmId} cell={highlight[0]} />}
      >
        {choices.length > 1 && onChoose ? (
          <TableChoice
            choices={choices.map((c) => ({ id: c.id, label: c.label ?? c.lemma }))}
            value={paradigmId}
            onChange={onChoose}
          />
        ) : null}
        <ParadigmDialogBody key={paradigmId} paradigmId={paradigmId} highlight={highlight} />
      </DialogContent>
    </Dialog>
  );
}

/** Dialog for a search-hit inflected form: switch between its paradigms, highlight its cells. */
export function FormParadigmDialog({
  form,
  open,
  onOpenChange
}: {
  form: FormAnalysis;
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  const [sel, setSel] = useState(0);

  const results = useQueries({
    queries: form.paradigm_ids.map((id) => paradigmQuery(id))
  });
  const selectedId = form.paradigm_ids[Math.min(sel, form.paradigm_ids.length - 1)] ?? -1;
  const highlight = form.cells[Math.min(sel, form.cells.length - 1)] ?? [];
  const wide = form.source === 'heritage_conj';

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent
        className={wide ? DIALOG_WIDE : DIALOG_COMPACT}
        headerActions={<ParadigmTabIcon id={selectedId} cell={highlight[0]} />}
      >
        {form.paradigm_ids.length > 1 ? (
          <TableChoice
            choices={form.paradigm_ids.map((id, i) => ({
              id,
              label: results[i]?.isPending ? null : (results[i]?.data?.label ?? `#${id}`)
            }))}
            value={selectedId}
            onChange={(id) => setSel(form.paradigm_ids.indexOf(id))}
          />
        ) : null}
        <ParadigmDialogBody key={selectedId} paradigmId={selectedId} highlight={highlight} />
      </DialogContent>
    </Dialog>
  );
}

/* ───────────────────────────── Stem families ───────────────────────────── */

const FEMININE = 'स्त्रीः';

const GENDERS: { label: string; short: string }[] = [
  { label: 'पुमान्', short: 'पुं' },
  { label: FEMININE, short: 'स्त्री' },
  { label: 'नपुंसकम्', short: 'नपुं' }
];

/** The gender of a declension's label: `पुमान् · अधस्तात्` → `पुमान्`, `त्रिषु` as it is. */
export function genderOf(label: string): string {
  return label.split(' · ')[0]!;
}

/** What follows the gender when a curated stem has several tables of one: `अधस्तात्`. */
function meaningOf(label: string): string {
  return label.split(' · ').slice(1).join(' · ');
}

/** A stem with its tables, the feminine one (`एधमाना`) under the base stem (`एधमान`). */
interface StemGroup {
  key: string;
  lemma: string;
  root: string | null;
  items: ParadigmSummary[];
}

/**
 * The base stems a feminine one can come from, likeliest first: `कृता` → कृत, `पचन्ती` → पचत्,
 * `कृतवती` → कृतवत्, `गामिनी` → गामिन्, and the perfect participles `बभूषी` → बभूवस्,
 * `चक्रुषी` → चकृवस्, where the sound before उषी changes before वस्.
 */
function baseStems(feminine: string): string[] {
  const cut = (suffix: string, ...ends: string[]) =>
    feminine.endsWith(suffix)
      ? ends.map((e) => feminine.slice(0, -suffix.length).normalize('NFC') + e)
      : [];
  return [
    ...cut('ा', ''),
    ...cut('न्ती', 'त्'),
    ...cut('ी', '्'),
    ...cut('्रुषी', 'ृवस्'),
    ...cut('्युषी', 'ीवस्', 'िवस्'),
    ...cut('मुषी', 'न्वस्', 'ण्वस्'),
    ...cut('नुषी', 'ण्वस्'),
    ...cut('सुषी', 'ष्वस्'),
    ...cut('ुषी', '्वस्', 'िवस्', 'ुवस्'),
    ...cut('ूषी', 'ूवस्', 'ुवस्')
  ];
}

/**
 * Summaries grouped by stem: same lemma first, then every feminine-only lemma folded into the base
 * stem it is formed from. Keeps the order of first appearance. Heritage lists some stems once per
 * homonymous root; a second table of the same gender is left out. Curated homonyms are different
 * words (their labels name the meaning): all of them stay.
 */
function groupStems(items: ParadigmSummary[]): StemGroup[] {
  const groups = new Map<string, StemGroup>();
  const keyOf = (root: string | null, lemma: string) => `${root ?? ''}|${lemma}`;
  for (const s of items) {
    const root = s.root ?? null;
    const key = keyOf(root, s.lemma);
    const g = groups.get(key);
    if (!g) groups.set(key, { key, lemma: s.lemma, root, items: [s] });
    else if (s.source === 'ashtadhyayi_shabda' || !g.items.some((x) => x.label === s.label))
      g.items.push(s);
  }
  const feminineOnly = (g: StemGroup) => g.items.every((s) => genderOf(s.label ?? '') === FEMININE);
  const folded = new Set<string>();
  for (const g of groups.values()) {
    if (!feminineOnly(g)) continue;
    const base = baseStems(g.lemma)
      .map((lemma) => groups.get(keyOf(g.root, lemma)))
      .find((b) => b && !feminineOnly(b));
    if (!base) continue;
    base.items.push(...g.items);
    folded.add(g.key);
  }
  const rank = (s: ParadigmSummary) => {
    const i = GENDERS.findIndex((x) => x.label === genderOf(s.label ?? ''));
    return i < 0 ? GENDERS.length : i;
  };
  return [...groups.values()]
    .filter((g) => !folded.has(g.key))
    .map((g) => ({ ...g, items: g.items.toSorted((a, b) => rank(a) - rank(b)) }));
}

/** A stem and its genders; each opens that table. */
function StemCard({
  group,
  showRoot,
  onOpen
}: {
  group: StemGroup;
  /** Name the root too, when the list mixes stems of several. */
  showRoot: boolean;
  onOpen: (id: number) => void;
}) {
  // Homonyms are told apart by meaning: the card takes the whole row to have room for it.
  const homonyms = group.items.some((s) => meaningOf(s.label ?? ''));
  return (
    <li
      className={cn(
        'flex items-center justify-between gap-2 rounded-xl border bg-card py-1.5 pr-1.5 pl-3.5 shadow-xs transition-colors hover:border-primary/35',
        homonyms && 'col-span-full flex-wrap'
      )}
    >
      <span className="min-w-0 font-devanagari text-base font-semibold wrap-anywhere">
        {group.lemma}
        {showRoot && group.root ? (
          <span className="ml-1.5 text-xs font-normal text-muted-foreground">{group.root}</span>
        ) : null}
      </span>
      <span
        role="group"
        aria-label={`Tables of ${group.lemma}`}
        className={cn(
          'flex gap-0.5 rounded-lg bg-muted/70 p-0.5',
          homonyms ? 'max-w-full min-w-0 flex-wrap' : 'shrink-0'
        )}
      >
        {group.items.map((s) => {
          const label = s.label ?? PARADIGM_SOURCE_LABELS[s.source];
          const gender = genderOf(label);
          const meaning = meaningOf(label);
          return (
            <button
              key={s.id}
              type="button"
              onClick={() => onOpen(s.id)}
              title={`${s.lemma} (${label})`}
              aria-label={`${s.lemma} (${label})`}
              className="h-7 max-w-full truncate rounded-md px-2 font-devanagari text-[13px] font-medium text-foreground/80 transition-colors hover:bg-background hover:text-primary hover:shadow-sm focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none"
            >
              {GENDERS.find((g) => g.label === gender)?.short ?? gender}
              {meaning ? (
                <span className="ml-1.5 font-normal text-muted-foreground">{meaning}</span>
              ) : null}
            </button>
          );
        })}
      </span>
    </li>
  );
}

function StemGrid({ groups, onOpen }: { groups: StemGroup[]; onOpen: (id: number) => void }) {
  const showRoot = new Set(groups.map((g) => g.root)).size > 1;
  return (
    <ul className="grid grid-cols-1 gap-2 sm:grid-cols-2 lg:grid-cols-3">
      {groups.map((g) => (
        <StemCard key={g.key} group={g} showRoot={showRoot} onOpen={onOpen} />
      ))}
    </ul>
  );
}

/* ───────────────────────────── Inflection section ───────────────────────────── */

const SECTION_TERM: Record<ParadigmSource, string> = {
  ashtadhyayi_shabda: 'सुबन्तम्',
  heritage_decl: 'सुबन्तम्',
  heritage_conj: 'तिङन्तम्',
  heritage_kridanta: 'कृदन्तम्'
};

function SubSection({
  source,
  note,
  children
}: {
  source: ParadigmSource;
  note?: ReactNode;
  children: ReactNode;
}) {
  return (
    <section aria-label={PARADIGM_SOURCE_LABELS[source]} className="flex flex-col gap-2">
      <div className="flex flex-wrap items-center gap-x-1">
        <h3 className="text-sm font-semibold">{PARADIGM_SOURCE_LABELS[source]}</h3>
        <TermInfoIcon term={SECTION_TERM[source]} />
        {note ? <span className="text-xs text-muted-foreground tabular-nums">{note}</span> : null}
      </div>
      {children}
    </section>
  );
}

/**
 * A conjugation without a gaṇa holds only the derived conjugations of the root (णिच्, सन्, यङ्);
 * the plain ones are in the tables of its gaṇas.
 */
const DERIVED_LABEL = 'सनाद्यन्तः';

/** `गणः १` → `गणः १ · भ्वादिः`; other labels as they are. Heritage's गणः ११ (denominatives) has no such name. */
function paradigmName(label: string) {
  const name = label.startsWith('गणः') ? lookupGrammarTerm(label)?.sa : undefined;
  return name ? `${label} · ${name}` : label;
}

function ConjugationButtons({
  items,
  onOpen
}: {
  items: ParadigmSummary[];
  onOpen: (id: number) => void;
}) {
  // The lemma only when it tells tables apart: normally all are of the root being read.
  const mixed = new Set(items.map((s) => s.lemma)).size > 1;
  const sorted = items.toSorted((a, b) => Number(!a.label) - Number(!b.label));
  return (
    <div className="flex flex-wrap gap-2">
      {sorted.map((s) => (
        <Button key={s.id} variant="outline" className="rounded-xl" onClick={() => onOpen(s.id)}>
          {mixed ? <span className="font-devanagari font-semibold">{s.lemma}</span> : null}
          {s.label ? (
            <span className="font-devanagari">{paradigmName(s.label)}</span>
          ) : (
            <>
              Derived stems
              <span className="font-devanagari text-xs text-muted-foreground">{DERIVED_LABEL}</span>
            </>
          )}
        </Button>
      ))}
    </div>
  );
}

/** Stem cards shown before "Show all"; longer lists also get a filter. */
const STEM_LIMIT = 12;

function KridantaStems({
  items,
  onOpen
}: {
  items: ParadigmSummary[];
  onOpen: (id: number) => void;
}) {
  const groups = useMemo(() => groupStems(items), [items]);
  const [expanded, setExpanded] = useState(false);
  const [text, setText] = useState('');
  const { keys } = useTextCandidates(text);
  const long = groups.length > STEM_LIMIT;
  const matches =
    keys.length === 0
      ? groups
      : groups.filter((g) =>
          g.items.some((s) => keys.some((k) => matchKey(s.lemma, true).includes(k)))
        );
  const shown = expanded || keys.length > 0 ? matches : matches.slice(0, STEM_LIMIT);

  return (
    <SubSection source="heritage_kridanta" note={`${groups.length} stems`}>
      {long ? <StemFilter value={text} onChange={setText} /> : null}
      {shown.length > 0 ? (
        <StemGrid groups={shown} onOpen={onOpen} />
      ) : (
        <p className="py-2 text-sm text-muted-foreground" role="status">
          No stem matches “{text.trim()}”.
        </p>
      )}
      {long && keys.length === 0 ? (
        <Button
          variant="ghost"
          size="sm"
          className="self-start"
          aria-expanded={expanded}
          onClick={() => setExpanded((v) => !v)}
        >
          {expanded ? 'Show fewer' : `Show all ${groups.length} stems`}
        </Button>
      ) : null}
    </SubSection>
  );
}

function StemFilter({ value, onChange }: { value: string; onChange: (v: string) => void }) {
  const { props, enabled } = useLipiInput(value, onChange, false);
  return (
    <InputGroup className="h-9 max-w-xs rounded-xl">
      <InputGroupAddon>
        <SearchIcon aria-hidden />
      </InputGroupAddon>
      <InputGroupInput
        {...props}
        placeholder={enabled ? 'एधमान…' : 'Filter stems…'}
        title="Latin text is matched as Devanagari too · Alt+X toggles Devanagari typing"
        aria-label="Filter kṛdanta stems"
        autoComplete="off"
        autoCapitalize="off"
        spellCheck={false}
        className="font-devanagari"
      />
      {value ? (
        <InputGroupAddon align="inline-end">
          <button
            type="button"
            aria-label="Clear filter"
            onClick={() => onChange('')}
            className="grid size-6 place-items-center rounded-full text-muted-foreground hover:bg-muted hover:text-foreground"
          >
            <XIcon className="size-3.5" aria-hidden />
          </button>
        </InputGroupAddon>
      ) : null}
    </InputGroup>
  );
}

/**
 * The inflection tables of a stem or root, by source, the curated ones first; each opens in a
 * dialog. `embedded` is for the Heritage tab of a dhātu: no card or heading, and Heritage's tables
 * only.
 */
export function InflectionSection({
  query,
  embedded = false
}: {
  query: string;
  embedded?: boolean;
}) {
  const q = query.trim();
  const result = useQuery({ ...paradigmsQuery(q), enabled: q.length > 0 });
  const [paradigmId, setParadigmId] = useState<number | null>(null);
  const [dialogOpen, setDialogOpen] = useState(false);
  const onOpen = (id: number) => {
    setParadigmId(id);
    setDialogOpen(true);
  };

  if (q.length === 0) return null;

  if (result.isPending) {
    const skeleton = (
      <div className="flex flex-col gap-2" role="status" aria-label="Loading inflection">
        <Skeleton className="h-4 w-24" />
        <Skeleton className="h-10 rounded-xl" />
      </div>
    );
    return embedded ? (
      skeleton
    ) : (
      <Card>
        <CardContent>{skeleton}</CardContent>
      </Card>
    );
  }

  if (result.isError) return null;

  const tables = embedded
    ? result.data.filter((s) => s.source !== 'ashtadhyayi_shabda')
    : result.data;
  if (tables.length === 0) return null;
  const of = (source: ParadigmSource) => tables.filter((s) => s.source === source);
  const curated = of('ashtadhyayi_shabda');
  const decl = of('heritage_decl');
  const conj = of('heritage_conj');
  const kridanta = of('heritage_kridanta');

  const body = (
    <div className="flex flex-col gap-5">
      {curated.length > 0 ? (
        <SubSection source="ashtadhyayi_shabda" note="Curated declension">
          <StemGrid groups={groupStems(curated)} onOpen={onOpen} />
        </SubSection>
      ) : null}
      {decl.length > 0 ? (
        <SubSection source="heritage_decl" note={curated.length > 0 ? 'Heritage' : undefined}>
          <StemGrid groups={groupStems(decl)} onOpen={onOpen} />
        </SubSection>
      ) : null}
      {conj.length > 0 ? (
        <SubSection source="heritage_conj">
          <ConjugationButtons items={conj} onOpen={onOpen} />
        </SubSection>
      ) : null}
      {kridanta.length > 0 ? (
        // Keyed: another word starts with an empty filter.
        <KridantaStems key={q} items={kridanta} onOpen={onOpen} />
      ) : null}
      {paradigmId !== null ? (
        <ParadigmDialog
          paradigmId={paradigmId}
          wide={tables.find((s) => s.id === paradigmId)?.source === 'heritage_conj'}
          open={dialogOpen}
          onOpenChange={setDialogOpen}
        />
      ) : null}
    </div>
  );

  if (embedded) return body;
  return (
    <Card>
      <CardContent className="flex flex-col gap-4">
        <h2 className="flex flex-wrap items-baseline gap-x-2 text-base font-semibold">
          Inflection
          <span className="text-xs font-normal text-muted-foreground">
            {[
              curated.length > 0 ? 'Aṣṭādhyāyī' : null,
              curated.length < tables.length ? 'Heritage' : null
            ]
              .filter(Boolean)
              .join(' · ')}{' '}
            tables
          </span>
        </h2>
        {body}
      </CardContent>
    </Card>
  );
}
