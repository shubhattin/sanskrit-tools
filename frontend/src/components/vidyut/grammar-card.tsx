// Dictionary search: what an inflected word is. Vidyut's grammar and the inflection tables
// (Aṣṭādhyāyī, Heritage) read the word on their own; the card shows each stem or root once, and on
// each of its lines the readings with who gives them. A source that differs gets its own line.
// Everything opens in place: derivation, declension, table.
import { Fragment, useState, type ReactNode } from 'react';
import { useQuery } from '@tanstack/react-query';
import {
  ChevronDownIcon,
  GitBranchIcon,
  SparklesIcon,
  Table2Icon,
  TableIcon,
  UnfoldHorizontalIcon
} from 'lucide-react';
import { transliterateText } from '@/lib/translit';
import type { FormAnalysis } from '@/lib/api/types';
import { deriveQuery, padaQuery, type PadaInfo } from '@/lib/vidyut/api';
import { LAKARAS, LINGAS, PRAYOGAS, SANADIS, VIBHAKTIS, padaTags } from '@/lib/vidyut/labels';
import { FormParadigmDialog, ParadigmSourceBadge } from '@/components/dict/paradigm';
import { DeclensionQuickSheet } from '@/components/dict/quick-view';
import { GrammarTerm, NewTabRouteIcon } from '@/components/grammar/term-info';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger
} from '@/components/ui/dropdown-menu';
import { cn } from '@/lib/utils';
import { useOpenDerivation } from './derivation';
import { KIND } from './kinds';
import { formsLink } from './words';

/* ───────────────────────────── Readings ───────────────────────────── */

/** A reading as one term per axis (`पुं`, `प्रथमा`, `एक॰`); after `compact`, several per axis. */
type Axes = string[][];

const LINGA_TERMS = LINGAS.map((l) => l.short);
const VACANA_TERMS = ['एक॰', 'द्वि॰', 'बहु॰'];
const PURUSHA_TERMS = ['प्रथम॰', 'मध्यम॰', 'उत्तम॰'];
const TERM_ORDER = [
  ...LINGA_TERMS,
  ...VIBHAKTIS.map((v) => v.label),
  ...LAKARAS.map((l) => l.label),
  ...PURUSHA_TERMS,
  ...VACANA_TERMS,
  ...PRAYOGAS.map((p) => p.label)
];

/** The tables' names of genders and numbers. */
const TABLE_TERMS: Record<string, string[]> = {
  पुमान्: ['पुं'],
  स्त्रीः: ['स्त्री'],
  नपुंसकम्: ['नपुं'],
  त्रिषु: LINGA_TERMS,
  सर्वम्: LINGA_TERMS,
  एकः: ['एक॰'],
  एकवचनम्: ['एक॰'],
  द्वौ: ['द्वि॰'],
  द्विवचनम्: ['द्वि॰'],
  बहवः: ['बहु॰'],
  बहुवचनम्: ['बहु॰']
};

/** `पुमान् · प्रथमा · एकः; …` as readings; null when it is not all gender · case · number. */
function tableReadings(analysis: string): Axes | null {
  const out: Axes = [];
  for (const reading of analysis.split('; ')) {
    // Heritage on अहम्, त्वम्: `Any · सर्वम् · तृतीया · एकः`.
    const [gender, vibhakti, number, ...rest] = reading.replace(/^Any · /, '').split(' · ');
    const lingas = TABLE_TERMS[gender ?? ''];
    const vacana = TABLE_TERMS[number ?? '']?.[0];
    if (!lingas || !vibhakti || !vacana || rest.length > 0) return null;
    if (!VIBHAKTIS.some((v) => v.label === vibhakti)) return null;
    out.push(...lingas.map((l) => [l, vibhakti, vacana]));
  }
  return out;
}

/** Readings that differ on one axis only, joined: `पुं / स्त्री · प्रथमा / द्वितीया · बहु॰`. */
function compact(readings: Axes): string[][][] {
  let rows = readings.map((r) => r.map((term) => [term]));
  // Case or person first, then gender or lakāra, then the rest.
  for (const axis of [1, 0, 2, 3]) {
    const merged = new Map<string, string[][]>();
    for (const row of rows) {
      const terms = row[axis];
      const key = JSON.stringify(terms ? row.map((t, i) => (i === axis ? null : t)) : row);
      const same = merged.get(key);
      if (same && terms) same[axis] = [...new Set([...same[axis]!, ...terms])];
      else merged.set(key, [...row]);
    }
    rows = [...merged.values()];
  }
  const rank = (t: string) => TERM_ORDER.indexOf(t);
  return rows.map((row) => row.map((terms) => terms.toSorted((a, b) => rank(a) - rank(b))));
}

/* ───────────────────────────── Words ───────────────────────────── */

type Source = { from: 'vidyut'; analyses: PadaInfo[] } | { from: 'table'; form: FormAnalysis };

/** Readings and the sources that give them. */
interface Line {
  /** Gender · case · number, or lakāra · person · number · prayoga; null to show `text`. */
  readings: Axes | null;
  text?: string;
  /** How many readings it has; each source counts its own. */
  size: number;
  sources: { source: Source; count: number }[];
}

/** A stem or root the form comes from, with what each source says. */
interface Word {
  key: string;
  kind: PadaInfo['kind'];
  lemma: string;
  /** The root of a kṛdanta, and its suffix where vidyut names it. */
  root: string | null;
  krt: string | null;
  form: string | null;
  analyses: PadaInfo[];
  tables: FormAnalysis[];
}

const SANADI_LABELS = new Set(SANADIS.map((s) => s.label));

/** The bare root of vidyut's `सम् + गम् + णिच्`. */
function bareRoot(dhatu: string): string {
  const parts = dhatu.split(' + ').filter((p) => !SANADI_LABELS.has(p));
  return parts.at(-1) ?? dhatu;
}

/** The vidyut word a table's analysis is about: same stem (and root, for homonyms) or same root. */
function sameWord(words: Word[], f: FormAnalysis): Word | undefined {
  if (f.source === 'heritage_conj') {
    return (
      words.find((w) => w.kind === 'tinanta' && w.lemma === f.lemma) ??
      // गत्वा: listed by Heritage under its root.
      words.find(
        (w) =>
          w.kind === 'avyaya' &&
          w.root !== null &&
          bareRoot(w.root) === f.lemma &&
          f.analysis.includes('अव्यय')
      )
    );
  }
  const same = words.filter((w) => w.kind !== 'tinanta' && w.lemma === f.lemma);
  return (
    same.find((w) => (f.root ? w.root !== null && bareRoot(w.root) === f.root : !w.root)) ?? same[0]
  );
}

function collectWords(vidyut: PadaInfo[], tables: FormAnalysis[], q: string): Word[] {
  const words: Word[] = [];
  for (const a of vidyut) {
    const key = [a.kind, a.lemma, a.dhatu, a.krt].join('|');
    const known = words.find((w) => w.key === key);
    if (known) known.analyses.push(a);
    else
      words.push({
        key,
        kind: a.kind,
        lemma: a.lemma,
        root: a.krt ? (a.dhatu ?? null) : null,
        krt: a.krt ?? null,
        form: null,
        analyses: [a],
        tables: []
      });
  }
  for (const f of tables) {
    const known = sameWord(words, f);
    if (known) {
      known.tables.push(f);
      known.form ??= f.form;
      known.root ??= f.root ?? null;
    } else
      words.push({
        key: ['table', f.source === 'heritage_conj', f.lemma, f.root].join('|'),
        kind: f.source === 'heritage_conj' ? 'tinanta' : 'subanta',
        lemma: f.lemma,
        root: f.root ?? null,
        krt: null,
        form: f.form,
        analyses: [],
        tables: [f]
      });
  }
  // The word as its own stem says nothing new.
  const kept = words.filter(
    (w) => w.tables.length > 0 || w.kind === 'tinanta' || w.krt !== null || w.lemma !== q
  );
  // Words vidyut and a table agree on come first, then vidyut's order (likeliest first).
  const tier = (w: Word) => {
    if (w.analyses.length === 0) return w.tables[0]!.source === 'ashtadhyayi_shabda' ? 1 : 2;
    if (w.tables.length === 0) return 2;
    const best = w.kind === 'tinanta' || w.tables[0]!.source === 'ashtadhyayi_shabda';
    return best ? 0 : 1;
  };
  const rank = (w: Word) => {
    const v = w.analyses[0] ? vidyut.indexOf(w.analyses[0]) : Infinity;
    const t = w.tables[0] ? tables.indexOf(w.tables[0]) : Infinity;
    return Math.min(v, t);
  };
  return kept.toSorted((a, b) => tier(a) - tier(b) || rank(a) - rank(b));
}

/** Kvip nouns (राम् ← रम्): grammatical, hardly ever meant. */
const isRare = (w: Word) => w.tables.length === 0 && /^क्व[ि्]प्$/.test(w.krt ?? '');

/**
 * A word's lines. Sources whose readings are among another's share its line; what a source reads
 * differently stands on its own.
 */
function wordLines(w: Word): Line[] {
  const lines: Line[] = [];
  const nominal: { source: Source; readings: Axes }[] = [];
  const verbal = w.analyses.length > 0 && w.kind !== 'subanta';
  if (verbal) {
    const source: Source = { from: 'vidyut', analyses: w.analyses };
    const readings = w.analyses.map((a) => padaTags(a).split(' '));
    lines.push({ readings, size: readings.length, sources: [{ source, count: readings.length }] });
  } else if (w.analyses.length > 0) {
    nominal.push({
      source: { from: 'vidyut', analyses: w.analyses },
      readings: w.analyses.map((a) => padaTags(a).split(' '))
    });
  }
  for (const form of w.tables) {
    const readings = tableReadings(form.analysis);
    const source: Source = { from: 'table', form };
    if (readings) nominal.push({ source, readings });
    else
      lines.push({ readings: null, text: form.analysis, size: 0, sources: [{ source, count: 0 }] });
  }
  const text = (r: string[]) => r.join(' ');
  const sets: { set: Set<string>; line: Line }[] = [];
  for (const { source, readings } of nominal.toSorted(
    (a, b) => b.readings.length - a.readings.length
  )) {
    const own = new Set(readings.map(text));
    const home = sets.find(({ set }) => [...own].every((r) => set.has(r)));
    if (home) home.line.sources.push({ source, count: own.size });
    else {
      const line: Line = { readings, size: own.size, sources: [{ source, count: own.size }] };
      sets.push({ set: own, line });
      lines.push(line);
    }
  }
  const order = (s: Source) =>
    s.from === 'vidyut' ? 0 : s.form.source === 'ashtadhyayi_shabda' ? 1 : 2;
  for (const line of lines) line.sources.sort((a, b) => order(a.source) - order(b.source));
  // What more sources give first.
  return lines.toSorted((a, b) => b.sources.length - a.sources.length);
}

/* ───────────────────────────── Card ───────────────────────────── */

const DEVA_WORD = /^[ऀ-ॿ‌‍]+$/;

/** Romanized text without what plain typing leaves out: `adrākṣam`, `adraksham` → `adraksam`. */
function plainLatin(text: string): string {
  return text
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .toLowerCase()
    .replace(/sh/g, 's')
    .replace(/aa/g, 'a')
    .replace(/ii|ee/g, 'i')
    .replace(/uu|oo/g, 'u')
    .replace(/[^a-z]/g, '');
}

/**
 * The Devanagari spelling a Latin query was read as, when only vidyut knows the word: of the forms
 * it derives for the likeliest reading, the one that is spelled so (अद्राक्षम्, not अदर्शम्).
 */
function useReadForm(q: string, first: PadaInfo | undefined, enabled: boolean): string | null {
  const word = first?.word ?? null;
  const res = useQuery({
    ...deriveQuery(word ?? { kind: 'stem', stem: { kind: 'basic', stem: '' } }),
    enabled: enabled && word !== null
  });
  const texts = [...new Set(res.data?.map((d) => d.text) ?? [])];
  const latin = useQuery({
    queryKey: ['translit-iast', texts],
    queryFn: () => transliterateText(texts, 'Devanagari', 'IAST'),
    enabled: enabled && texts.length > 0,
    staleTime: Infinity
  });
  if (!enabled) return null;
  const typed = plainLatin(q);
  const i = latin.data?.findIndex((t) => plainLatin(t) === typed) ?? -1;
  return texts[i] ?? null;
}

/** Words shown before the rest folds away. */
const WORD_LIMIT = 4;

/**
 * The analyses of a searched word, or its sandhi split when there is none. Render inside a
 * `DerivationProvider`.
 */
export function GrammarCard({
  q,
  tables,
  vidyut,
  onPick
}: {
  q: string;
  /** Analyses by the inflection tables. */
  tables: FormAnalysis[];
  /** Analyses by vidyut's kosha. */
  vidyut: PadaInfo[];
  /** Searches a stem, a root or a part of the split. */
  onPick: (word: string) => void;
}) {
  const typedForm = DEVA_WORD.test(q) ? q : null;
  const spellings = [...new Set(tables.map((f) => f.form))];
  const readForm = useReadForm(q, vidyut[0], !typedForm && spellings.length === 0);
  if (tables.length === 0 && vidyut.length === 0)
    return typedForm ? <SplitCard word={typedForm} onPick={onPick} /> : null;

  const words = collectWords(vidyut, tables, q);
  const likely = words.filter((w) => !isRare(w));
  // Only rare readings left: the word is its own stem (च), and they would mislead.
  if (words.length === 0 || (likely.length === 0 && words.length < countWords(vidyut))) return null;
  // Latin can stand for several words (rama: राम, रम): each then names its form.
  const several = spellings.length > 1;
  return (
    <WordsCard
      key={q}
      form={several ? null : (spellings[0] ?? typedForm ?? readForm)}
      words={likely.length > 0 ? likely : words}
      more={likely.length > 0 ? words.filter(isRare) : []}
      onPick={onPick}
    />
  );
}

/** How many stems and roots vidyut names. */
function countWords(vidyut: PadaInfo[]): number {
  return new Set(vidyut.map((a) => [a.kind, a.lemma, a.dhatu, a.krt].join('|'))).size;
}

function CardShell({
  title,
  form,
  children
}: {
  title: string;
  form: string | null;
  children: ReactNode;
}) {
  return (
    <section
      aria-label={title}
      className="animate-surface rounded-2xl border bg-card px-4 py-3.5 shadow-(--elevation-1) sm:px-6"
    >
      <h2 className="mb-2.5 flex flex-wrap items-baseline gap-x-2 text-sm font-medium text-muted-foreground">
        <SparklesIcon className="size-3.5 self-center text-iris" aria-hidden />
        {title}
        {form ? (
          <span className="font-devanagari text-lg leading-snug font-semibold text-foreground">
            {form}
          </span>
        ) : null}
      </h2>
      {children}
    </section>
  );
}

function WordsCard({
  form,
  words,
  more,
  onPick
}: {
  /** The form all words are of; null when they differ or it is not known. */
  form: string | null;
  words: Word[];
  /** Unlikely words, always folded. */
  more: Word[];
  onPick: (word: string) => void;
}) {
  const [expanded, setExpanded] = useState(false);
  // The sheet and the dialog keep what they show while they close.
  const [declension, setDeclension] = useState<PadaInfo | null>(null);
  const [declensionOpen, setDeclensionOpen] = useState(false);
  const [table, setTable] = useState<FormAnalysis | null>(null);
  const [tableOpen, setTableOpen] = useState(false);

  const all = [...words, ...more];
  const visible = Math.min(words.length, WORD_LIMIT);
  const hidden = all.length - visible;
  return (
    <CardShell title="Inflected form" form={form}>
      <ul className="flex flex-col divide-y divide-border/60">
        {(expanded ? all : all.slice(0, visible)).map((w) => (
          <WordRow
            key={w.key}
            word={w}
            form={form ?? w.form}
            showForm={form === null && w.form !== null}
            onPick={onPick}
            onDecline={(a) => {
              setDeclension(a);
              setDeclensionOpen(true);
            }}
            onTable={(f) => {
              setTable(f);
              setTableOpen(true);
            }}
          />
        ))}
      </ul>
      {hidden > 0 ? (
        <Button
          variant="ghost"
          size="xs"
          className="mt-2 -ml-2 text-muted-foreground"
          aria-expanded={expanded}
          onClick={() => setExpanded((v) => !v)}
        >
          {expanded ? 'Show fewer' : `${hidden} less likely`}
          <ChevronDownIcon
            className={cn('transition-transform', expanded && 'rotate-180')}
            aria-hidden
          />
        </Button>
      ) : null}
      <DeclensionQuickSheet
        stem={declension?.word?.kind === 'subanta' ? declension.word.stem : null}
        label={declension?.lemma}
        defaultLinga={declension?.linga ?? undefined}
        open={declensionOpen}
        onOpenChange={setDeclensionOpen}
      />
      {table ? (
        <FormParadigmDialog
          key={`${table.source}-${table.paradigm_ids.join(',')}`}
          form={table}
          open={tableOpen}
          onOpenChange={setTableOpen}
        />
      ) : null}
    </CardShell>
  );
}

/* ───────────────────────────── Rows ───────────────────────────── */

const lookupClass =
  'rounded-sm font-devanagari font-semibold text-primary underline-offset-4 hover:underline focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none';

/** `उद् + भू` with the root searched on click; the upasargas and sanādi as text. */
function Root({
  dhatu,
  className,
  onPick
}: {
  dhatu: string;
  className?: string;
  onPick: (word: string) => void;
}) {
  const root = bareRoot(dhatu);
  const parts = dhatu.split(' + ');
  const at = parts.lastIndexOf(root);
  return (
    <span className={cn('font-devanagari', className)}>
      {parts.map((p, i) => (
        <Fragment key={i}>
          {i > 0 ? <span className="font-normal text-muted-foreground"> + </span> : null}
          {i === at ? (
            <button
              type="button"
              className={lookupClass}
              title={`Search ${root}`}
              onClick={() => onPick(root)}
            >
              {root}
            </button>
          ) : (
            <span className="font-medium text-foreground/80">{p}</span>
          )}
        </Fragment>
      ))}
    </span>
  );
}

function WordRow({
  word: w,
  form,
  showForm,
  onPick,
  onDecline,
  onTable
}: {
  word: Word;
  form: string | null;
  showForm: boolean;
  onPick: (word: string) => void;
  onDecline: (a: PadaInfo) => void;
  onTable: (f: FormAnalysis) => void;
}) {
  const kind = KIND[w.kind];
  const lines = wordLines(w);
  return (
    <li className="flex flex-col gap-1 py-2.5 first:pt-0 last:pb-0">
      <div className="flex flex-wrap items-baseline gap-x-2 text-sm">
        <span
          className={cn('size-2 shrink-0 self-center rounded-full', kind.dot)}
          title={`${kind.label} · ${kind.hint}`}
          aria-hidden
        />
        {showForm ? (
          <span className="font-devanagari text-lg font-semibold">
            {w.form} <span className="font-normal text-muted-foreground">←</span>
          </span>
        ) : null}
        {w.kind === 'tinanta' ? (
          <Root dhatu={w.lemma} className="text-lg" onPick={onPick} />
        ) : (
          <button
            type="button"
            className={cn(lookupClass, 'text-lg')}
            title={`Search ${w.lemma}`}
            onClick={() => onPick(w.lemma)}
          >
            {w.lemma}
          </button>
        )}
        {w.root ? (
          <span className="text-xs text-muted-foreground">
            from <Root dhatu={w.root} className="text-sm" onPick={onPick} />
            {w.krt ? (
              <>
                {' + '}
                <GrammarTerm term={w.krt} className="font-devanagari text-sm text-foreground/80" />
              </>
            ) : null}
          </span>
        ) : null}
      </div>
      {lines.map(({ size, ...line }, i) => (
        <div
          key={i}
          className="flex flex-wrap items-center gap-x-4 gap-y-1 pl-4 sm:flex-nowrap sm:items-start sm:justify-between"
        >
          <div className="min-w-0 pt-0.5 font-devanagari text-sm leading-relaxed text-muted-foreground">
            {line.readings ? (
              <Readings readings={line.readings} />
            ) : (
              <TableAnalysis text={line.text ?? ''} />
            )}
          </div>
          <div className="flex flex-wrap items-center gap-x-3 gap-y-1 sm:max-w-[66%] sm:shrink-0 sm:justify-end">
            {line.sources.map(({ source, count }, j) =>
              source.from === 'vidyut' ? (
                <VidyutSource
                  key={j}
                  analyses={source.analyses}
                  form={form}
                  onDecline={onDecline}
                />
              ) : (
                <TableSource
                  key={j}
                  form={source.form}
                  part={count < size ? `${count} of ${size}` : null}
                  onOpen={() => onTable(source.form)}
                />
              )
            )}
          </div>
        </div>
      ))}
    </li>
  );
}

/** `पुं / स्त्री · प्रथमा / द्वितीया · बहु॰`, every term explained on click. */
function Readings({ readings }: { readings: Axes }) {
  return (
    <>
      {compact(readings).map((row, i) => (
        <Fragment key={i}>
          {i > 0 ? '; ' : null}
          <span className="inline-block">
            {row.map((terms, axis) => (
              <Fragment key={axis}>
                {axis > 0 ? ' · ' : null}
                {/* All three genders */}
                {terms.length === 3 && terms[0] === 'पुं'
                  ? 'त्रिषु'
                  : terms.map((term, j) => (
                      <Fragment key={term}>
                        {j > 0 ? ' / ' : null}
                        <GrammarTerm term={term} />
                      </Fragment>
                    ))}
              </Fragment>
            ))}
          </span>
        </Fragment>
      ))}
    </>
  );
}

/** A table's own words: `गणः १ · लट् · परस्मैपदे · प्रथम · एकः; …`. */
function TableAnalysis({ text }: { text: string }) {
  return (
    <>
      {text.split('; ').map((reading, i) => (
        <Fragment key={i}>
          {i > 0 ? '; ' : null}
          <span className="inline-block">
            {reading.split(' · ').map((term, j) => (
              <Fragment key={j}>
                {j > 0 ? ' · ' : null}
                <GrammarTerm term={term} />
              </Fragment>
            ))}
          </span>
        </Fragment>
      ))}
    </>
  );
}

const actionClass = 'text-foreground/80 hover:text-primary';

/** An inflection table's badge, and the table with the form marked. */
function TableSource({
  form,
  part,
  onOpen
}: {
  form: FormAnalysis;
  /** `2 of 4`, when the table has only some of the line's readings. */
  part: string | null;
  onOpen: () => void;
}) {
  return (
    <span className="inline-flex items-center gap-0.5">
      <ParadigmSourceBadge source={form.source} brief />
      {part ? (
        <span
          className="ml-1 text-[11px] text-muted-foreground tabular-nums"
          title={`This table has ${part} of these readings`}
        >
          {part}
        </span>
      ) : null}
      {form.paradigm_ids.length > 0 ? (
        <Button variant="ghost" size="xs" className={actionClass} onClick={onOpen}>
          <TableIcon aria-hidden /> Table
        </Button>
      ) : null}
    </span>
  );
}

/** Vidyut's badge, with the derivation and the declension in place and its tool in a new tab. */
function VidyutSource({
  analyses,
  form,
  onDecline
}: {
  analyses: PadaInfo[];
  form: string | null;
  onDecline: (a: PadaInfo) => void;
}) {
  const derivable = analyses.filter((a) => a.word);
  const first = derivable[0];
  const page = first ? formsLink(first) : null;
  return (
    <span className="inline-flex flex-wrap items-center gap-0.5">
      <Badge
        variant="outline"
        className="border-iris/25 bg-iris/10 text-iris"
        title="Vidyut: forms generated by Pāṇini’s rules"
      >
        Vidyut
      </Badge>
      {first ? <DerivationButton analyses={derivable} form={form} /> : null}
      {first?.word?.kind === 'subanta' ? (
        <Button
          variant="ghost"
          size="xs"
          className={actionClass}
          onClick={() => onDecline(first)}
          title="Show the declension"
        >
          <Table2Icon aria-hidden /> Decline
        </Button>
      ) : null}
      {page ? (
        <NewTabRouteIcon
          to={page.to}
          search={page.search as never}
          preload={false}
          label={`${page.label} in new tab`}
          className="size-6"
        />
      ) : null}
    </span>
  );
}

/** Opens the derivation; of several readings (each has its own), the one picked from a menu. */
function DerivationButton({ analyses, form }: { analyses: PadaInfo[]; form: string | null }) {
  const open = useOpenDerivation();
  const derive = (a: PadaInfo) =>
    open({
      spec: a.word!,
      form: form ?? undefined,
      context: `${a.lemma} · ${padaTags(a) || KIND[a.kind].label}`
    });
  if (analyses.length === 1)
    return (
      <Button
        variant="ghost"
        size="xs"
        className={actionClass}
        onClick={() => derive(analyses[0]!)}
        title="Show the derivation, rule by rule"
      >
        <GitBranchIcon aria-hidden /> Derivation
      </Button>
    );
  return (
    <DropdownMenu>
      <DropdownMenuTrigger
        render={
          <Button
            variant="ghost"
            size="xs"
            className={actionClass}
            title="Show the derivation, rule by rule"
          />
        }
      >
        <GitBranchIcon aria-hidden /> Derivation <ChevronDownIcon aria-hidden />
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" className="w-auto">
        {analyses.map((a) => (
          <DropdownMenuItem key={a.key} className="font-devanagari" onClick={() => derive(a)}>
            {padaTags(a)}
          </DropdownMenuItem>
        ))}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

/* ───────────────────────────── Sandhi split ───────────────────────────── */

/** `तथैव` → `तथा + एव`: a word neither the grammar nor a table has, as vidyut splits it. */
function SplitCard({ word, onPick }: { word: string; onPick: (word: string) => void }) {
  const res = useQuery({ ...padaQuery(word), retry: false });
  const split = res.data?.split;
  if (!split) return null;
  return (
    <CardShell title="Joined words" form={word}>
      <div className="flex flex-wrap items-center justify-between gap-x-4 gap-y-1.5">
        <p className="flex flex-wrap items-baseline gap-x-2 text-lg">
          {split.parts.map((p, i) => (
            <Fragment key={i}>
              {i > 0 ? <span className="text-muted-foreground">+</span> : null}
              <button
                type="button"
                onClick={() => onPick(p.text)}
                title={`Search ${p.text}`}
                className={lookupClass}
              >
                {p.text}
              </button>
            </Fragment>
          ))}
        </p>
        <span className="inline-flex items-center gap-0.5">
          <Badge variant="outline" className="border-iris/25 bg-iris/10 text-iris">
            <UnfoldHorizontalIcon aria-hidden /> Vidyut
          </Badge>
          <NewTabRouteIcon
            to="/vidyut/sandhi"
            search={{ tab: 'split', q: word }}
            preload={false}
            label="All splits and their rules in new tab"
          />
        </span>
      </div>
    </CardShell>
  );
}
