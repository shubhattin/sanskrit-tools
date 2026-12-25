// The reader: a text's passages in the chosen layout, a bar of controls that stays at hand, and one
// panel for whichever word is open.
import { Fragment, useCallback, useEffect, useMemo, useState, type ReactNode } from 'react';
import { Link } from '@tanstack/react-router';
import {
  ArrowDownIcon,
  BrainIcon,
  CheckIcon,
  CircleHelpIcon,
  CopyIcon,
  CpuIcon,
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
import { Popover, PopoverContent, PopoverTitle, PopoverTrigger } from '@/components/ui/popover';
import {
  Select,
  SelectContent,
  SelectGroup,
  SelectItem,
  SelectLabel,
  SelectTrigger,
  SelectValue
} from '@/components/ui/select';
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip';
import { authClient, isAdmin } from '@/lib/auth-client';
import {
  AI_EFFORTS,
  AI_MODELS,
  GLOSS_LANGS,
  type AiEffort,
  type AiModel,
  type GlossLang
} from '@/lib/vidyut/cheda';
import {
  toCsv,
  toMarkdown,
  toOutlines,
  toPlainText,
  type ReadPassage
} from '@/lib/vidyut/cheda-export';
import {
  setChedaPrefs,
  useChedaPrefs,
  type Choices,
  type DisplayPrefs
} from '@/lib/vidyut/cheda-store';
import { toPassages, type Passage } from '@/lib/vidyut/passages';
import { choiceKey, proseOrder } from '@/lib/vidyut/reading';
import { cn } from '@/lib/utils';
import { AiSignInPrompt } from '../ai';
import { ErrorNote, Segmented } from '../controls';
import { Legend } from '../reading';
import { copy } from './copy';
import { RELATION } from './highlight';
import { OutlineBar } from './outline-bar';
import { PassageRow, viewPassage, type Peek, type Place, type View } from './passage';
import { useOutlines } from './use-outlines';
import { AI_STEP, useAiReading, useSplits, type AiReading } from './use-reader';
import { ViewOptions } from './view-options';
import { WordPanel, elementOf } from './word-panel';
import { TableHead } from './word-table';

export interface Account {
  signedIn: boolean;
  pending: boolean;
  admin: boolean;
}

/** Who is reading: what the AI may be asked, and whether passages may be read anew. */
export function useReaderAccount(): Account {
  const { data, isPending } = authClient.useSession();
  return { signedIn: !!data?.user, pending: isPending && !data, admin: isAdmin(data?.user) };
}

export function Reader({
  text,
  choices,
  onChoices,
  onLang,
  account,
  view,
  onView,
  embedded
}: {
  text: string;
  choices: Choices;
  onChoices: (next: Choices) => void;
  /** Changes the language of meanings and translation. */
  onLang: (lang: GlossLang) => void;
  account: Account;
  view: View;
  onView: (v: View) => void;
  /** In a dialog over another page: the bar sticks to the dialog's top, and nothing leads away. */
  embedded?: boolean;
}) {
  const passages = useMemo(() => toPassages(text), [text]);
  const { lang, model, effort, order } = useChedaPrefs();
  const display = useDisplay();
  const splits = useSplits(passages);
  const ai = useAiReading(passages, lang, model, effort, account.signedIn);
  // A breakdown is made of the words as the AI read them.
  const readable = passages.map((p) => p.index).filter((p) => ai.passages[p]?.status === 'done');
  const outlines = useOutlines(passages, lang, model, effort, readable, view === 'outline');
  const [open, setOpen] = useState<Place | null>(null);
  const [translating, setTranslating] = useState(false);
  /** What is open under each passage of the text as written. */
  const [peeks, setPeeks] = useState<Record<number, Peek | null>>({});
  const onPeek = useCallback(
    (passage: number, peek: Peek | null) => setPeeks((old) => ({ ...old, [passage]: peek })),
    []
  );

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
        o.surface === at.surface
          ? null
          : at
      ),
    []
  );

  const { rereadOne } = ai;
  const { forget } = outlines;
  const onReread = useCallback(
    async (p: number) => {
      if (await rereadOne(p)) forget(p);
    },
    [rereadOne, forget]
  );
  /** Whether a passage can be read anew now: its breakdown is made of the reading it has. */
  const mayReread = (p: number) =>
    account.admin && !ai.reading && !!ai.passages[p] && !outlines.asking.includes(p);

  const choose = (key: string, value: string) => onChoices({ ...choices, [key]: value });

  /** The word before (-1) or after (1) the open one, in the layout's order, across passages. */
  const step = (by: 1 | -1): (() => void) | undefined => {
    if (!open || !shown) return undefined;
    const at = (p: number, list: typeof shown): Place[] => {
      if (
        open.surface === 'prose' ||
        (open.surface === 'padas' && view === 'padas' && order === 'prose')
      ) {
        const prose = proseOrder(list, ai.passages[p]?.anvaya);
        if (prose)
          return prose.flatMap((x) =>
            'word' in x
              ? [{ passage: p, chunk: x.word.chunk, word: x.word.index, surface: open.surface }]
              : []
          );
      }
      if (open.surface === 'outline') {
        const outline = outlines.of[p];
        if (outline?.lines.length) {
          const seen = new Set<string>();
          const places: Place[] = [];
          for (const line of outline.lines) {
            for (const w of line.words) {
              const first = w.at[0];
              if (!first) continue;
              const key = `${first[0]}.${first[1]}`;
              if (seen.has(key)) continue;
              seen.add(key);
              places.push({ passage: p, chunk: first[0], word: first[1], surface: open.surface });
            }
          }
          if (places.length) return places;
        }
      }
      return list
        .flatMap((c) => c.words)
        .map((w): Place => ({ passage: p, chunk: w.chunk, word: w.index, surface: open.surface }));
    };
    const here = at(open.passage, shown);
    const i = here.findIndex((w) => w.chunk === open.chunk && w.word === open.word) + by;
    const beyond = here[i] ? null : viewOf(open.passage + by);
    const target = here[i] ?? (beyond ? at(open.passage + by, beyond).at(by > 0 ? 0 : -1) : null);
    if (!target) return undefined;
    return () => {
      setOpen(target);
      const el = elementOf(target);
      el?.scrollIntoView({ block: 'nearest', behavior: 'smooth' });
      // Focus on a word goes along, so that what is lit up belongs to the word shown.
      if (document.activeElement?.closest('[data-w]')) el?.focus({ preventScroll: true });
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
      display={display}
      open={open?.passage === p.index ? open : undefined}
      onOpen={onOpen}
      translation={ai.translations[p.index]}
      translating={ai.translating.includes(p.index)}
      onTranslate={mayAsk(account, p.index) ? ai.translateOne : undefined}
      outline={outlines.of[p.index]}
      outlining={outlines.asking.includes(p.index)}
      onOutline={readable.includes(p.index) ? outlines.makeOne : undefined}
      outlineError={
        view === 'text' && peeks[p.index] === 'outline' ? outlines.errors[p.index] : undefined
      }
      peek={peeks[p.index] ?? undefined}
      onPeek={onPeek}
      onReread={mayReread(p.index) ? onReread : undefined}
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
        embedded={embedded}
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
      <ReadingLegend
        view={view}
        display={display}
        guesses={account.signedIn && passages.some((p) => ai.passages[p.index]?.status !== 'done')}
      />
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
      <SplitByHand hidden={embedded} />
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

/** The Sandhi tool's split, for taking a word apart at a sound of one's choosing. */
function SplitByHand({ hidden }: { hidden?: boolean }) {
  if (hidden) return null;
  return (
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
  );
}

/** How the passages look, the same object until one of these changes: every passage is drawn anew by
 * it, and the other preferences are not its business. */
function useDisplay(): DisplayPrefs {
  const {
    underline,
    showAnvaya,
    hoverAgree,
    padaStyle,
    padaGlosses,
    outlineBoxed,
    outlineVerse,
    outlineGlosses
  } = useChedaPrefs();
  return useMemo(
    () => ({
      underline,
      showAnvaya,
      hoverAgree,
      padaStyle,
      padaGlosses,
      outlineBoxed,
      outlineVerse,
      outlineGlosses
    }),
    [
      underline,
      showAnvaya,
      hoverAgree,
      padaStyle,
      padaGlosses,
      outlineBoxed,
      outlineVerse,
      outlineGlosses
    ]
  );
}

/** What the colours mean, as far as the open tab shows them, and what a word does. */
function ReadingLegend({
  view,
  display,
  guesses
}: {
  view: View;
  display: DisplayPrefs;
  /** Some passages stand as the grammar reads them, in fainter underlines. */
  guesses: boolean;
}) {
  const underlined = view !== 'table' && !(view === 'padas' && display.padaStyle === 'cards');
  const help = (
    <>
      {display.hoverAgree ? (
        <span className="inline-flex flex-wrap items-center gap-x-2 gap-y-1">
          <span aria-hidden className="text-border max-sm:hidden">
            |
          </span>
          <span>Hover:</span>
          <span
            title="Nouns / adjectives with the same gender, case and number"
            className={cn('rounded px-1.5 py-px text-[11px] text-foreground/85', RELATION.agrees)}
          >
            same case
          </span>
          <span
            title="Finite verb agreeing with a pointed-at nominative subject"
            className={cn('rounded px-1.5 py-px text-[11px] text-foreground/85', RELATION.verb)}
          >
            verb
          </span>
          <span
            title="Nominative subject agreeing with a pointed-at finite verb"
            className={cn('rounded px-1.5 py-px text-[11px] text-foreground/85', RELATION.subject)}
          >
            subject
          </span>
        </span>
      ) : null}
      {guesses && underlined && display.underline !== 'off' ? (
        <span>Faint underline: the grammar’s guess; bright: read by AI.</span>
      ) : null}
      <span className="max-sm:hidden">Click a word for everything about it.</span>
      <ColorGuide />
    </>
  );
  if (!underlined || display.underline === 'color') return <Legend>{help}</Legend>;
  return (
    <p className="flex flex-wrap items-center gap-x-4 gap-y-1 text-xs text-muted-foreground">
      {help}
    </p>
  );
}

/** Explains the underline segments and the three hover-highlight colours right beside the legend. */
function ColorGuide() {
  return (
    <Popover>
      <PopoverTrigger
        render={
          <button
            type="button"
            aria-label="What the colours and highlights mean"
            title="What the colours and highlights mean"
            className="inline-flex size-4 cursor-pointer items-center justify-center rounded-full text-muted-foreground/80 transition-colors hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none"
          />
        }
      >
        <CircleHelpIcon className="size-3.5" aria-hidden />
      </PopoverTrigger>
      <PopoverContent
        align="start"
        sideOffset={8}
        className="w-80 gap-2.5 rounded-xl p-3.5 text-xs"
      >
        <PopoverTitle className="text-xs font-semibold text-foreground">
          Colours &amp; highlights
        </PopoverTitle>
        <div className="flex flex-col gap-1.5 text-muted-foreground">
          <p className="font-medium text-foreground/90">Underlines (word class)</p>
          <ul className="flex flex-col gap-1">
            <li className="flex items-center gap-2">
              <span className="h-[3px] w-4 shrink-0 rounded-full bg-emerald-500" aria-hidden />
              <span>
                <strong className="font-medium text-foreground">Green</strong> — verb (
                <span className="font-devanagari">तिङन्तम्</span>)
              </span>
            </li>
            <li className="flex items-center gap-2">
              <span className="h-[3px] w-4 shrink-0 rounded-full bg-sky-500" aria-hidden />
              <span>
                <strong className="font-medium text-foreground">Blue</strong> — noun / adjective (
                <span className="font-devanagari">सुबन्तम्</span>)
              </span>
            </li>
            <li className="flex items-center gap-2">
              <span className="h-[3px] w-4 shrink-0 rounded-full bg-amber-500" aria-hidden />
              <span>
                <strong className="font-medium text-foreground">Orange</strong> — indeclinable (
                <span className="font-devanagari">अव्ययम्</span>)
              </span>
            </li>
            <li className="flex items-center gap-2">
              <span
                className="h-[3px] w-4 shrink-0 rounded-full bg-muted-foreground/50"
                aria-hidden
              />
              <span>
                <strong className="font-medium text-foreground">Gray</strong> — unknown / unanalysed
              </span>
            </li>
          </ul>
          <p className="leading-relaxed">
            A written word joined by sandhi shows one underline segment per split word. Faint lines
            are the grammar’s static guess; bright lines have been read by AI.
          </p>
        </div>
        <div className="flex flex-col gap-1.5 border-t pt-2.5 text-muted-foreground">
          <p className="font-medium text-foreground/90">On hover / focus (grammatical agreement)</p>
          <ul className="flex flex-col gap-1.5">
            <li className="flex items-center gap-2">
              <span
                className={cn('inline-block h-3.5 w-4 shrink-0 rounded-sm', RELATION.agrees)}
                aria-hidden
              />
              <span>
                <strong className="font-medium text-foreground">Blue glow</strong> — nouns /
                adjectives with the same gender, case &amp; number
              </span>
            </li>
            <li className="flex items-center gap-2">
              <span
                className={cn('inline-block h-3.5 w-4 shrink-0 rounded-sm', RELATION.verb)}
                aria-hidden
              />
              <span>
                <strong className="font-medium text-foreground">Green glow</strong> — finite verb
                matching the pointed-at nominative subject
              </span>
            </li>
            <li className="flex items-center gap-2">
              <span
                className={cn('inline-block h-3.5 w-4 shrink-0 rounded-sm', RELATION.subject)}
                aria-hidden
              />
              <span>
                <strong className="font-medium text-foreground">Saffron glow</strong> — nominative
                subject matching the pointed-at verb
              </span>
            </li>
          </ul>
        </div>
      </PopoverContent>
    </Popover>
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
            <TableHead />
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
  embedded,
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
  embedded?: boolean;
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
    <div
      className={cn(
        'glass-surface sticky z-30 -mx-1 flex flex-wrap items-center gap-x-2 gap-y-2 overflow-hidden rounded-2xl border px-2 py-2 shadow-sm',
        embedded ? 'top-0' : 'top-14'
      )}
    >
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
            <ModelSelect />
            <EffortSelect />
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
        <ViewOptions view={view} />
        <ExportMenu read={read} />
      </span>
      <Progress ai={ai} total={total} />
    </div>
  );
}

const doneCount = (ai: AiReading) =>
  Object.values(ai.passages).filter((p) => p.status === 'done').length;

function Status({ ai, total }: { ai: AiReading; total: number }) {
  if (!ai.reading) return <Paused done={doneCount(ai)} total={total} />;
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

/** How far the AI has come, while it is not reading and has not read everything. */
function Paused({ done, total }: { done: number; total: number }) {
  if (done === 0 || done >= total) return null;
  return (
    <Tooltip>
      <TooltipTrigger className="cursor-default rounded-full bg-iris/10 px-2 py-0.5 text-xs text-iris tabular-nums outline-none focus-visible:ring-2 focus-visible:ring-ring">
        {done} / {total} <span className="max-sm:sr-only">read</span>
      </TooltipTrigger>
      <TooltipContent side="bottom">
        The AI has read {done} of {total} passages. The others show the grammar’s likeliest
        readings.
      </TooltipContent>
    </Tooltip>
  );
}

/** How much of the text the AI has read, along the bar's lower edge while it reads. */
function Progress({ ai, total }: { ai: AiReading; total: number }) {
  if (!ai.reading) return null;
  const done = doneCount(ai);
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

function ModelSelect() {
  const { model } = useChedaPrefs();
  return (
    <Select
      value={model}
      onValueChange={(v) => v && setChedaPrefs({ model: v as AiModel })}
      items={AI_MODELS.map((m) => ({ value: m.id, label: m.label }))}
    >
      <SelectTrigger
        size="sm"
        aria-label="Which AI model reads"
        title="AI model: each reads the text its own way. A change reads the text anew."
        className="border-transparent bg-transparent hover:bg-muted dark:bg-transparent"
      >
        <CpuIcon className="size-3.5 text-muted-foreground max-sm:hidden" aria-hidden />
        <SelectValue />
      </SelectTrigger>
      <SelectContent align="end" alignItemWithTrigger={false} className="min-w-64">
        <SelectGroup>
          <SelectLabel>Model</SelectLabel>
          {AI_MODELS.map((m) => (
            <SelectItem key={m.id} value={m.id}>
              <span>{m.label}</span>
              <span className="text-muted-foreground">{m.hint}</span>
            </SelectItem>
          ))}
        </SelectGroup>
      </SelectContent>
    </Select>
  );
}

function EffortSelect() {
  const { effort } = useChedaPrefs();
  return (
    <Select
      value={effort}
      onValueChange={(v) => v && setChedaPrefs({ effort: v as AiEffort })}
      items={AI_EFFORTS.map((e) => ({ value: e.id, label: e.label }))}
    >
      <SelectTrigger
        size="sm"
        aria-label="How long the AI thinks"
        title="Thinking effort: more is slower and reads hard passages better. A change reads the text anew."
        className="border-transparent bg-transparent hover:bg-muted dark:bg-transparent"
      >
        <BrainIcon className="size-3.5 text-muted-foreground max-sm:hidden" aria-hidden />
        <SelectValue />
      </SelectTrigger>
      <SelectContent align="end" alignItemWithTrigger={false} className="min-w-60">
        <SelectGroup>
          <SelectLabel>Thinking effort</SelectLabel>
          {AI_EFFORTS.map((e) => (
            <SelectItem key={e.id} value={e.id}>
              <span>{e.label}</span>
              <span className="text-muted-foreground">{e.hint}</span>
            </SelectItem>
          ))}
        </SelectGroup>
      </SelectContent>
    </Select>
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
