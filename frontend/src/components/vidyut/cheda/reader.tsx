// The reader: a text's passages in the chosen layout, a bar of controls that stays at hand, and one
// panel for whichever word is open.
import { Fragment, useCallback, useEffect, useMemo, useState, type ReactNode } from 'react';
import { Link } from '@tanstack/react-router';
import {
  ArrowDownIcon,
  CheckIcon,
  CopyIcon,
  DownloadIcon,
  LanguagesIcon,
  ListIcon,
  ListTreeIcon,
  RotateCcwIcon,
  ScrollTextIcon,
  SquareIcon,
  TableIcon,
  TextSelectIcon
} from 'lucide-react';
import { TermInfoIcon } from '@/components/grammar/term-info';
import { Button } from '@/components/ui/button';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger
} from '@/components/ui/dropdown-menu';
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue
} from '@/components/ui/select';
import { GLOSS_LANGS, type GlossLang } from '@/lib/vidyut/cheda';
import {
  toCsv,
  toMarkdown,
  toOutlines,
  toPlainText,
  type ReadPassage
} from '@/lib/vidyut/cheda-export';
import { setChedaPrefs, type Choices, useChedaPrefs } from '@/lib/vidyut/cheda-store';
import { toPassages, type Passage } from '@/lib/vidyut/passages';
import { choiceKey } from '@/lib/vidyut/reading';
import { cn } from '@/lib/utils';
import { AiSignInPrompt } from '../ai';
import { ErrorNote, Segmented } from '../controls';
import { Legend } from '../reading';
import { copy } from './copy';
import { OutlineBar } from './outline-bar';
import { PassageRow, viewPassage, type Place, type View } from './passage';
import { useOutlines } from './use-outlines';
import { AI_STEP, useAiReading, useSplits, type AiReading } from './use-reader';
import { WordPanel, elementOf } from './word-panel';

export interface Account {
  signedIn: boolean;
  pending: boolean;
  admin: boolean;
}

export function Reader({
  text,
  choices,
  onChoices,
  onLang,
  account,
  view,
  onView
}: {
  text: string;
  choices: Choices;
  onChoices: (next: Choices) => void;
  /** Changes the language of meanings and translation. */
  onLang: (lang: GlossLang) => void;
  account: Account;
  view: View;
  onView: (v: View) => void;
}) {
  const passages = useMemo(() => toPassages(text), [text]);
  const { lang, order } = useChedaPrefs();
  const splits = useSplits(passages);
  const ai = useAiReading(passages, lang, account.signedIn);
  // A breakdown is made of the words as the AI read them.
  const readable = passages.map((p) => p.index).filter((p) => ai.passages[p]?.status === 'done');
  const outlines = useOutlines(passages, lang, readable, view === 'outline');
  const [open, setOpen] = useState<Place | null>(null);
  const [translating, setTranslating] = useState(false);

  const viewOf = (p: number | undefined) => {
    const passage = p === undefined ? undefined : passages[p];
    return passage
      ? viewPassage(
          passage,
          splits.byPassage.get(passage.index),
          ai.passages[passage.index],
          choices
        )
      : null;
  };
  const shown = viewOf(open?.passage);

  // The same word again closes its panel.
  const onOpen = useCallback(
    (at: Place) =>
      setOpen((o) =>
        o &&
        o.passage === at.passage &&
        o.chunk === at.chunk &&
        o.word === at.word &&
        !!o.prose === !!at.prose
          ? null
          : at
      ),
    []
  );

  const choose = (key: string, value: string) => onChoices({ ...choices, [key]: value });

  /** The word before (-1) or after (1) the open one, across passages. */
  const step = (by: 1 | -1): (() => void) | undefined => {
    if (!open || !shown) return undefined;
    const at = (p: number, list: typeof shown) =>
      list.flatMap((c) => c.words).map((w) => ({ passage: p, chunk: w.chunk, word: w.index }));
    const here = at(open.passage, shown);
    const i = here.findIndex((w) => w.chunk === open.chunk && w.word === open.word) + by;
    const beyond = here[i] ? null : viewOf(open.passage + by);
    const target = here[i] ?? (beyond ? at(open.passage + by, beyond).at(by > 0 ? 0 : -1) : null);
    if (!target) return undefined;
    return () => {
      setOpen(target);
      elementOf(target)?.scrollIntoView({ block: 'nearest', behavior: 'smooth' });
    };
  };

  // With translations on, every passage gets one as soon as the AI has read it.
  const untranslated = passages
    .map((p) => p.index)
    .filter(
      (p) =>
        mayAsk(account, p) &&
        ai.passages[p]?.status === 'done' &&
        ai.translations[p] === undefined &&
        !ai.translating.includes(p)
    );
  const wanted = translating && !ai.reading && !ai.error ? untranslated.join() : '';
  const { translate } = ai;
  useEffect(() => {
    if (wanted) translate(wanted.split(',').map(Number));
    // `translate` is new on every render; what is wanted decides.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [wanted]);

  const read = (): ReadPassage[] =>
    passages.flatMap((passage) => {
      const chunks = viewOf(passage.index);
      return chunks
        ? [
            {
              passage,
              chunks,
              anvaya: ai.passages[passage.index]?.anvaya,
              translation: ai.translations[passage.index],
              outline: outlines.of[passage.index]
            }
          ]
        : [];
    });

  if (!passages.length)
    return (
      <ErrorNote error={new Error('There is no Devanagari text here. Edit the text to read it.')} />
    );

  const unread = nextUnread(passages, ai, account);
  const rows = passages.map((p) => (
    <PassageRow
      key={p.index}
      passage={p}
      split={splits.byPassage.get(p.index)}
      ai={ai.passages[p.index]}
      choices={choices}
      view={view}
      order={order}
      open={open?.passage === p.index ? open : undefined}
      onOpen={onOpen}
      translation={ai.translations[p.index]}
      translating={ai.translating.includes(p.index)}
      onTranslate={mayAsk(account, p.index) ? ai.translateOne : undefined}
      outline={outlines.of[p.index]}
      outlining={outlines.asking.includes(p.index)}
      onOutline={readable.includes(p.index) ? outlines.makeOne : undefined}
      numbered={passages.length > 1}
    />
  ));
  const goOn =
    account.signedIn && !ai.reading && unread.length ? (
      <GoOn unread={unread} ai={ai} account={account} total={passages.length} />
    ) : null;
  // "Go on" stands where the AI's reading stopped.
  const at = goOn ? passages.findIndex((p) => p.index === unread[0]) : -1;

  return (
    <section aria-label="Words of the text" className="flex flex-col gap-3">
      <Toolbar
        view={view}
        onView={onView}
        onLang={onLang}
        ai={ai}
        total={passages.length}
        account={account}
        translation={translating}
        onTranslation={(on) => {
          setTranslating(on);
          ai.clearError();
        }}
        read={read}
      />
      <Legend>
        <span className="max-sm:hidden">
          Point at a word to light up what agrees with it; click it for everything about it.
        </span>
      </Legend>
      <Notices
        splits={splits}
        ai={goOn ? null : ai}
        retry={translating}
        signedOut={!account.signedIn && !account.pending}
      />
      {view === 'outline' && account.signedIn ? (
        <OutlineBar outlines={outlines} readable={readable} reading={ai.reading} read={read} />
      ) : null}
      <Body table={view === 'table'} rows={rows} goOn={goOn} at={at} />
      {account.signedIn && !account.admin && passages.length > AI_STEP ? (
        <p className="text-xs text-muted-foreground">
          The AI reads the first {AI_STEP} passages of a text. After them the words show the
          grammar’s likeliest readings.
        </p>
      ) : null}
      <p className="text-xs text-muted-foreground">
        Want to take a word apart by hand, at the sound you choose?{' '}
        <Link
          to="/vidyut/sandhi"
          search={{ tab: 'split' }}
          className="font-medium text-primary underline-offset-4 hover:underline"
        >
          Sandhi split
        </Link>
      </p>
      <WordPanel
        at={open}
        chunk={open && shown ? (shown[open.chunk] ?? null) : null}
        onWord={(word) => setOpen((o) => o && { ...o, word })}
        onStep={{ back: step(-1), on: step(1) }}
        onSplit={(label) => {
          if (!open) return;
          choose(choiceKey(passages[open.passage]!.key, open.chunk), label);
          setOpen({ ...open, word: 0 });
        }}
        onAnalysis={(key) =>
          open && choose(choiceKey(passages[open.passage]!.key, open.chunk, open.word), key)
        }
        onClose={() => setOpen(null)}
      />
    </section>
  );
}

/** What went wrong and can be tried again, and the way in for readers who are signed out. */
function Notices({
  splits,
  ai,
  retry,
  signedOut
}: {
  splits: ReturnType<typeof useSplits>;
  /** Null when "go on" already says what the AI's trouble is. */
  ai: AiReading | null;
  /** Clearing the AI's error asks again (translations are on). */
  retry: boolean;
  signedOut: boolean;
}) {
  return (
    <>
      {splits.error ? (
        <div className="flex flex-wrap items-center gap-2">
          <ErrorNote error={splits.error} />
          <Button variant="outline" size="sm" onClick={splits.retry}>
            <RotateCcwIcon aria-hidden /> Try again
          </Button>
        </div>
      ) : null}
      {ai?.error ? (
        <div className="flex flex-wrap items-center gap-2">
          <ErrorNote error={new Error(ai.error)} />
          <Button variant="outline" size="sm" onClick={ai.clearError}>
            {retry ? 'Try again' : 'Dismiss'}
          </Button>
        </div>
      ) : null}
      {signedOut ? (
        <AiSignInPrompt feature="meanings of every word, the right split where there are several, prose order, translation and a breakdown of each verse" />
      ) : null}
    </>
  );
}

/** The passages, with "go on" before the first one (`at`) the AI has not read. */
function Body({
  table,
  rows,
  goOn,
  at
}: {
  table: boolean;
  rows: ReactNode[];
  goOn: ReactNode;
  at: number;
}) {
  if (table)
    return (
      <>
        <div className="overflow-x-auto rounded-2xl border bg-card shadow-sm">
          <table className="w-full text-sm">
            <thead className="border-b bg-muted/40 text-left text-xs text-muted-foreground">
              <tr>
                {['Word', 'Base form', 'Grammar', 'Meaning here'].map((h) => (
                  <th key={h} scope="col" className="px-3 py-2 font-semibold">
                    {h}
                  </th>
                ))}
              </tr>
            </thead>
            {rows}
          </table>
        </div>
        {goOn}
      </>
    );
  const read = Math.max(0, at);
  return (
    <div className="hero-card overflow-hidden rounded-2xl py-1.5">
      {/* One keyed list: a passage stays itself when "go on" moves past it. */}
      {[...rows.slice(0, read), <Fragment key="go-on">{goOn}</Fragment>, ...rows.slice(read)]}
    </div>
  );
}

/** Whether the AI may be asked about this passage: admins about any, others about the first ones. */
const mayAsk = (account: Account, passage: number) =>
  account.signedIn && (account.admin || passage < AI_STEP);

/** Passages the AI has not read (whole), as far as this reader may ask for them. */
function nextUnread(passages: Passage[], ai: AiReading, account: Account): number[] {
  return passages
    .map((p) => p.index)
    .filter((p) => mayAsk(account, p) && ai.passages[p]?.status !== 'done');
}

/** Where the AI's reading stopped: goes on, or tries again. */
function GoOn({
  unread,
  ai,
  total,
  account
}: {
  unread: number[];
  ai: AiReading;
  total: number;
  account: Account;
}) {
  const next = unread.slice(0, AI_STEP);
  return (
    <div className="m-2 flex flex-wrap items-center gap-x-3 gap-y-2 rounded-xl bg-iris/8 px-4 py-2.5 ring-1 ring-iris/20">
      <p className="min-w-0 flex-1 basis-52 text-sm">
        {ai.error ? (
          <span role="alert">{ai.error}. The words show the grammar’s likeliest readings.</span>
        ) : (
          <>
            {total - unread.length > 0
              ? 'The AI has read this far. '
              : 'The AI has not read this yet. '}
            <span className="text-muted-foreground tabular-nums">
              {unread.length} {unread.length > 1 ? 'passages' : 'passage'} to go
            </span>
          </>
        )}
      </p>
      <Button size="sm" onClick={() => ai.read(next)}>
        {ai.error ? <RotateCcwIcon aria-hidden /> : <ArrowDownIcon aria-hidden />}
        {ai.error ? 'Try again' : next.length > 1 ? `Read the next ${next.length}` : 'Read it'}
      </Button>
      {account.admin && unread.length > next.length ? (
        <Button size="sm" variant="ghost" onClick={() => ai.read(unread)}>
          Read all
        </Button>
      ) : null}
    </div>
  );
}

/* ───────────────────────────── Controls ───────────────────────────── */

const icon = (Icon: typeof ListIcon, label: ReactNode) => (
  <span className="inline-flex items-center gap-1.5">
    <Icon className="size-3.5" aria-hidden /> {label}
  </span>
);

function Toolbar({
  view,
  onView,
  onLang,
  ai,
  total,
  account,
  translation,
  onTranslation,
  read
}: {
  view: View;
  onView: (v: View) => void;
  onLang: (lang: GlossLang) => void;
  ai: AiReading;
  total: number;
  account: Account;
  translation: boolean;
  onTranslation: (on: boolean) => void;
  read: () => ReadPassage[];
}) {
  const { order } = useChedaPrefs();
  return (
    <div className="glass-surface sticky top-14 z-30 -mx-1 flex flex-wrap items-center gap-x-2 gap-y-2 overflow-hidden rounded-2xl border px-2 py-2 shadow-sm">
      <Segmented
        size="sm"
        label="View"
        value={view}
        onChange={onView}
        options={[
          { id: 'text', label: icon(ScrollTextIcon, 'Text'), hint: 'The text as written' },
          {
            id: 'padas',
            label: icon(TextSelectIcon, <span className="font-devanagari">पदच्छेदः</span>),
            hint: 'Word by word, sandhi undone'
          },
          {
            id: 'outline',
            label: icon(ListTreeIcon, <span className="font-devanagari">खण्डान्वयः</span>),
            hint: 'Broken down from the main verb, for explaining'
          },
          { id: 'table', label: icon(TableIcon, 'Table'), hint: 'Every word in a row' }
        ]}
      />
      {view === 'padas' ? (
        <span className="animate-surface inline-flex items-center">
          <Segmented
            size="sm"
            label="Word order"
            value={order}
            onChange={(o) => setChedaPrefs({ order: o })}
            options={[
              { id: 'text', label: 'As written', hint: 'The order of the text' },
              {
                id: 'prose',
                label: <span className="font-devanagari">अन्वयः</span>,
                hint: 'Prose order: the words as one would say them'
              }
            ]}
          />
          <TermInfoIcon term="अन्वयः" side="bottom" />
        </span>
      ) : null}
      <Status ai={ai} total={total} />
      <span className="ml-auto flex items-center gap-1">
        {account.signedIn ? (
          <>
            <LangSelect onLang={onLang} />
            <Button
              variant="ghost"
              size="sm"
              aria-pressed={translation}
              title={translation ? 'Stop translating' : 'Translate what has been read'}
              onClick={() => onTranslation(!translation)}
              className={cn(translation && 'bg-saffron/15 text-saffron hover:bg-saffron/20')}
            >
              <LanguagesIcon aria-hidden /> <span className="max-sm:sr-only">Translate</span>
            </Button>
          </>
        ) : null}
        <ExportMenu read={read} />
      </span>
      <Progress ai={ai} total={total} />
    </div>
  );
}

const doneCount = (ai: AiReading) =>
  Object.values(ai.passages).filter((p) => p.status === 'done').length;

function Status({ ai, total }: { ai: AiReading; total: number }) {
  if (!ai.reading) return null;
  return (
    <span role="status" className="inline-flex items-center gap-1.5 text-xs text-iris tabular-nums">
      <span className="size-1.5 animate-ping rounded-full bg-iris" aria-hidden />
      AI is reading{total > 1 ? ` · ${doneCount(ai)} of ${total}` : '…'}
      <Button
        variant="ghost"
        size="icon-xs"
        aria-label="Stop reading"
        title="Stop reading"
        onClick={ai.stop}
      >
        <SquareIcon className="fill-current" aria-hidden />
      </Button>
    </span>
  );
}

/** How much of the text the AI has read, along the bar's lower edge. */
function Progress({ ai, total }: { ai: AiReading; total: number }) {
  const done = doneCount(ai);
  if (!ai.reading && (done === 0 || done === total)) return null;
  // A passage counts as soon as its first word is there.
  const begun = Object.values(ai.passages).filter((p) => p.chunks.some(Boolean)).length;
  return (
    <span aria-hidden className="absolute inset-x-0 bottom-0 h-0.5 bg-iris/10">
      <span
        className="block h-full rounded-r-full bg-linear-to-r from-primary via-iris to-saffron transition-[width] duration-700 ease-out"
        style={{ width: `${Math.max(3, ((done + begun) / 2 / total) * 100)}%` }}
      />
    </span>
  );
}

function LangSelect({ onLang }: { onLang: (lang: GlossLang) => void }) {
  const { lang } = useChedaPrefs();
  return (
    <Select
      value={lang}
      onValueChange={(v) => v && onLang(v as GlossLang)}
      items={GLOSS_LANGS.map((l) => ({ value: l.id, label: l.label }))}
    >
      <SelectTrigger
        size="sm"
        aria-label="Language of meanings and translation"
        title="Language of meanings and translation"
        className="border-transparent bg-transparent hover:bg-muted dark:bg-transparent"
      >
        <SelectValue />
      </SelectTrigger>
      <SelectContent align="end" alignItemWithTrigger={false} className="min-w-44">
        {GLOSS_LANGS.map((l) => (
          <SelectItem key={l.id} value={l.id}>
            <span>{l.label}</span>
            {l.label !== l.en ? <span className="text-muted-foreground">{l.en}</span> : null}
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  );
}

function download(name: string, content: string, type: string) {
  const url = URL.createObjectURL(new Blob([content], { type: `${type};charset=utf-8` }));
  const a = document.createElement('a');
  a.href = url;
  a.download = name;
  a.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

function ExportMenu({ read }: { read: () => ReadPassage[] }) {
  // Asked when it opens: which breakdowns there are by then.
  const [broken, setBroken] = useState(false);
  return (
    <DropdownMenu onOpenChange={(o) => o && setBroken(!!toOutlines(read()))}>
      <DropdownMenuTrigger
        render={
          <Button
            variant="ghost"
            size="icon-sm"
            aria-label="Copy or download"
            title="Copy or download"
          />
        }
      >
        <CopyIcon aria-hidden />
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" className="w-56">
        <DropdownMenuItem onClick={() => void copy(toPlainText(read()), 'Text')}>
          <CopyIcon aria-hidden /> Copy as text
        </DropdownMenuItem>
        <DropdownMenuItem onClick={() => void copy(toMarkdown(read()), 'Table')}>
          <CheckIcon aria-hidden /> Copy as Markdown table
        </DropdownMenuItem>
        {broken ? (
          <DropdownMenuItem onClick={() => void copy(toOutlines(read()), 'Breakdown')}>
            <ListTreeIcon aria-hidden /> Copy the breakdown
          </DropdownMenuItem>
        ) : null}
        <DropdownMenuSeparator />
        <DropdownMenuItem
          onClick={() => download('padaccheda.txt', toPlainText(read()), 'text/plain')}
        >
          <DownloadIcon aria-hidden /> Download text (.txt)
        </DropdownMenuItem>
        <DropdownMenuItem onClick={() => download('padaccheda.csv', toCsv(read()), 'text/csv')}>
          <DownloadIcon aria-hidden /> Download table (.csv)
        </DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
