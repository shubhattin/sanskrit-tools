import { useState, type ComponentProps } from 'react';
import { Link } from '@tanstack/react-router';
import {
  ChevronRightIcon,
  ExternalLinkIcon,
  InfoIcon,
  KeyboardIcon,
  LibraryBigIcon,
  SearchIcon,
  SlidersHorizontalIcon,
  SparklesIcon
} from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { Collapsible, CollapsibleContent, CollapsibleTrigger } from '@/components/ui/collapsible';
import { Kbd } from '@/components/ui/kbd';
import { Label } from '@/components/ui/label';
import { Skeleton } from '@/components/ui/skeleton';
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover';
import { Segmented } from '@/components/vidyut/controls';
import { cn } from '@/lib/utils';
import type { Dictionary } from '@/lib/api/types';
import { DICT_KIND_LABELS, DICT_KIND_ORDER } from '@/lib/api/types';
import {
  DEFAULT_DICTS,
  isConcordance,
  isEveryPrimary,
  isPrimaryDictionary,
  saveSelectedDicts,
  selectAllPrimary,
  setSearchPrefs,
  toggleDict,
  type SearchPrefs
} from '@/lib/search-prefs';
import { DictionaryOrder, ResetOrderButton } from './dictionary-order';

export function groupByKind(dicts: Dictionary[]): Map<string, Dictionary[]> {
  const map = new Map<string, Dictionary[]>();
  for (const d of [...dicts].sort((a, b) => a.sort_order - b.sort_order)) {
    const list = map.get(d.kind) ?? [];
    list.push(d);
    map.set(d.kind, list);
  }
  return map;
}

/** How a work reads: headword language → explanation language. */
export type LangGroup = 'sa-en' | 'sa-sa' | 'hi' | 'kn' | 'ta' | 'en-sa' | 'multi';

export const LANG_GROUPS: Record<LangGroup, { label: string; title: string }> = {
  'sa-en': { label: 'SA→EN', title: 'Sanskrit headwords explained in English' },
  'sa-sa': { label: 'SA→SA', title: 'Sanskrit headwords explained in Sanskrit' },
  hi: { label: 'Hindi', title: 'Sanskrit headwords explained in Hindi' },
  kn: { label: 'Kannada', title: 'Sanskrit headwords explained in Kannada' },
  ta: { label: 'Tamil', title: 'Sanskrit headwords explained in Tamil' },
  'en-sa': {
    label: 'EN→SA',
    title: 'English headwords with Sanskrit equivalents: search these in English mode'
  },
  multi: {
    label: 'EN·HI·SA',
    title: 'Sanskrit, Hindi and English: found in both Sanskrit and English mode'
  }
};

export function langGroup(d: Dictionary): LangGroup {
  if (d.slug === 'indowordnet') return 'multi';
  if (d.src_lang === 'en') return 'en-sa';
  if (d.tgt_lang === 'hi' || d.tgt_lang === 'kn' || d.tgt_lang === 'ta') return d.tgt_lang;
  return d.tgt_lang === 'en' ? 'sa-en' : 'sa-sa';
}

/**
 * Small language tag. Sanskrit–English and Sanskrit–Sanskrit works, the usual case, get one only
 * with `always`.
 */
export function DirectionTag({
  dictionary: d,
  always = false
}: {
  dictionary: Dictionary;
  always?: boolean;
}) {
  const group = langGroup(d);
  if (!always && (group === 'sa-en' || group === 'sa-sa')) return null;
  const { label, title } = LANG_GROUPS[group];
  return (
    <span
      title={title}
      className="shrink-0 rounded-md border px-1.5 py-px text-[11px] font-medium whitespace-nowrap text-muted-foreground"
    >
      {label}
    </span>
  );
}

/** Lower case without the marks of IAST, so `sabda` finds Śabdakalpadruma. */
const fold = (text: string) =>
  text
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .toLowerCase();

/** Whether a work matches what was typed into a dictionary filter (names, slug, language). */
export function matchesFilter(d: Dictionary, filter: string): boolean {
  const f = fold(filter.trim());
  if (!f) return true;
  const { label, title } = LANG_GROUPS[langGroup(d)];
  return [d.name, d.short_name, d.slug, label, title].some((text) => fold(text).includes(f));
}

/* ───────────────────────────── Presets ───────────────────────────── */

type PresetId = 'default' | 'all' | 'indic' | 'sa';

const PRESETS: { id: PresetId; label: string; long: string; title: string }[] = [
  {
    id: 'default',
    label: 'Default',
    long: 'Default (MW + Apte)',
    title: 'Monier-Williams and Apte, with their English→Sanskrit volumes'
  },
  { id: 'all', label: 'All', long: 'Select all', title: 'Every lexicon and thesaurus' },
  {
    id: 'indic',
    label: 'Indic',
    long: 'Indic (HI/KN/TA)',
    title: 'Works that explain in Hindi, Kannada or Tamil'
  },
  { id: 'sa', label: 'SA→SA', long: 'Sanskrit only', title: 'Sanskrit explained in Sanskrit' }
];

function presetSlugs(id: PresetId, dictionaries: Dictionary[]): string[] {
  const primary = dictionaries.filter(isPrimaryDictionary);
  const slugs = (list: Dictionary[]) => list.map((d) => d.slug);
  if (id === 'default') return slugs(primary.filter((d) => DEFAULT_DICTS.includes(d.slug)));
  if (id === 'all') return slugs(primary);
  const groups: LangGroup[] = id === 'sa' ? ['sa-sa'] : ['hi', 'kn', 'ta', 'multi'];
  return slugs(primary.filter((d) => groups.includes(langGroup(d))));
}

function isPresetOn(id: PresetId, selected: string[], dictionaries: Dictionary[]): boolean {
  // "All" stays on with concordances added to it.
  if (id === 'all') return isEveryPrimary(selected, dictionaries);
  const slugs = presetSlugs(id, dictionaries);
  return slugs.length === selected.length && slugs.every((s) => selected.includes(s));
}

/** One-click selections: Default, All, Indic, Sanskrit only. */
export function DictionaryPresets({
  dictionaries,
  selected,
  long = false,
  className
}: {
  dictionaries: Dictionary[];
  selected: string[];
  /** Spelled-out labels. */
  long?: boolean;
  className?: string;
}) {
  const apply = (id: PresetId) => {
    if (id === 'all') selectAllPrimary(selected, dictionaries);
    else if (id === 'default') setSearchPrefs({ dicts: [...DEFAULT_DICTS] });
    else saveSelectedDicts(presetSlugs(id, dictionaries), dictionaries);
  };
  return (
    <div
      role="group"
      aria-label="Quick selections"
      className={cn('flex flex-wrap gap-1.5', className)}
    >
      {PRESETS.map((p) => (
        <FilterPill
          key={p.id}
          on={isPresetOn(p.id, selected, dictionaries)}
          title={p.title}
          disabled={dictionaries.length === 0}
          onClick={() => apply(p.id)}
        >
          {long ? p.long : p.label}
        </FilterPill>
      ))}
    </div>
  );
}

/** Pill-shaped toggle of a filter row. */
export function FilterPill({
  on,
  className,
  ...props
}: Omit<ComponentProps<'button'>, 'type'> & { on: boolean }) {
  return (
    <button
      type="button"
      aria-pressed={on}
      className={cn(
        'inline-flex h-7 shrink-0 items-center gap-1 rounded-full border px-3 text-xs font-medium whitespace-nowrap transition-colors focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none disabled:opacity-50',
        on
          ? 'border-primary/40 bg-primary/12 text-primary'
          : 'border-border bg-card/60 text-muted-foreground hover:border-primary/40 hover:text-foreground',
        className
      )}
      {...props}
    />
  );
}

/** The selection in a few words: `All 22`, `MW + Apte`, `5 of 22 + 1 concordance`. */
export function selectionLabel(selected: string[], dictionaries: Dictionary[]): string {
  const primary = dictionaries.filter(isPrimaryDictionary);
  const bySlug = new Map(primary.map((d) => [d.slug, d]));
  // As ranked: `Apte + MW` when Apte comes first.
  const on = selected.map((slug) => bySlug.get(slug)).filter((d) => d !== undefined);
  const indexes = dictionaries.filter((d) => isConcordance(d) && selected.includes(d.slug)).length;
  const extra = indexes ? `${indexes} concordance${indexes > 1 ? 's' : ''}` : '';
  if (on.length === 0) return extra;
  const slugs = on.map((d) => d.slug);
  let words = `${on.length} of ${primary.length}`;
  if (on.length === primary.length) words = `All ${primary.length}`;
  else if (isPresetOn('default', slugs, dictionaries))
    words = slugs.indexOf('apte') < slugs.indexOf('mw') ? 'Apte + MW' : 'MW + Apte';
  else if (on.length <= 2) words = on.map((d) => d.short_name).join(' + ');
  return extra ? `${words} + ${extra}` : words;
}

/** Info button → popover with the full description of one work. */
export function DictionaryInfo({
  dictionary: d,
  side = 'right'
}: {
  dictionary: Dictionary;
  side?: 'right' | 'bottom';
}) {
  return (
    <Popover>
      <PopoverTrigger
        render={
          <Button
            variant="ghost"
            size="icon-xs"
            type="button"
            className="shrink-0 rounded-full text-muted-foreground hover:text-primary data-popup-open:bg-primary/10 data-popup-open:text-primary"
            aria-label={`About ${d.name}`}
          />
        }
      >
        <InfoIcon className="size-3.5" aria-hidden />
      </PopoverTrigger>
      <PopoverContent
        side={side}
        align="start"
        className="w-[min(20rem,calc(100vw-2rem))] gap-2.5 rounded-xl p-4"
      >
        <div>
          <p className="text-sm leading-snug font-semibold">{d.name}</p>
          <p className="mt-0.5 text-xs text-muted-foreground tabular-nums">
            {LANG_GROUPS[langGroup(d)].label} · {d.entry_count.toLocaleString('en-IN')} entries
          </p>
        </div>
        {d.description ? (
          <p className="text-xs leading-relaxed text-foreground/85">{d.description}</p>
        ) : null}
        {d.attribution ? (
          <p className="border-t pt-2 text-[11px] leading-relaxed text-muted-foreground">
            {d.attribution}
          </p>
        ) : null}
        {/* A new tab: reading about a work must not end the search behind it. */}
        <Link
          to="/dict/$slug"
          params={{ slug: d.slug }}
          search={{}}
          target="_blank"
          rel="noopener"
          preload={false}
          className="inline-flex items-center gap-1.5 self-start text-xs font-medium text-primary underline-offset-4 hover:underline"
        >
          Browse in book order <ExternalLinkIcon className="size-3.5" aria-hidden />
          <span className="sr-only">(new tab)</span>
        </Link>
      </PopoverContent>
    </Popover>
  );
}

const triggerClass =
  'h-8 gap-1.5 rounded-full border-border/70 bg-background/60 px-3 text-xs font-medium shadow-none hover:border-primary/50 hover:bg-primary/5 data-popup-open:border-primary/60 data-popup-open:bg-primary/10 dark:bg-transparent';

/** One work of the picker: checkbox, name, size and its info popover. */
function PickerRow({
  d,
  checked,
  last,
  onToggle
}: {
  d: Dictionary;
  checked: boolean;
  /** The only selected work: it can't be switched off. */
  last: boolean;
  onToggle: () => void;
}) {
  return (
    <div
      className={cn(
        'flex items-center gap-1 rounded-lg pr-1 transition-colors hover:bg-muted',
        checked && 'bg-primary/6'
      )}
    >
      <Label className="flex min-w-0 flex-1 cursor-pointer items-center gap-2.5 py-1.5 pl-2 text-sm font-normal">
        <Checkbox
          checked={checked}
          disabled={last}
          onCheckedChange={onToggle}
          aria-label={d.name}
        />
        <span className="min-w-0 flex-1">
          <span className="flex items-center gap-1.5">
            <span className="font-devanagari font-semibold">{d.short_name}</span>
            <DirectionTag dictionary={d} />
          </span>
          <span className="block truncate text-xs text-muted-foreground">{d.name}</span>
        </span>
      </Label>
      <DictionaryInfo dictionary={d} />
    </div>
  );
}

function GroupToggle({ all, onClick }: { all: boolean; onClick: () => void }) {
  return (
    <button
      type="button"
      className="shrink-0 text-[11px] font-medium text-primary hover:underline"
      onClick={onClick}
    >
      {all ? 'Clear' : 'Select all'}
    </button>
  );
}

export function DictionaryPicker({
  dictionaries,
  selected,
  prefs,
  formsLocked,
  compact = false
}: {
  /** Every work; the ones outside the dictionary search are left out here. */
  dictionaries: Dictionary[];
  /** Resolved selection (`resolveSelectedSlugs`). */
  selected: string[];
  prefs: SearchPrefs;
  /** Shows a checked, disabled row: the reader can't switch it off here. */
  formsLocked?: boolean;
  /** Only an icon, for a tight corner. */
  compact?: boolean;
}) {
  const [view, setView] = useState<'choose' | 'order'>('choose');
  const [filter, setFilter] = useState('');
  const [indexesOpen, setIndexesOpen] = useState(false);
  const primary = dictionaries.filter(isPrimaryDictionary);
  const concordances = dictionaries.filter(isConcordance);
  const selectedSet = new Set(selected);
  const indexesOn = concordances.filter((d) => selectedSet.has(d.slug)).length;
  const label =
    dictionaries.length > 0
      ? selectionLabel(selected, dictionaries)
      : prefs.dicts === 'all'
        ? 'All'
        : String(prefs.dicts.length);

  const toggleGroup = (group: Dictionary[], on: boolean) => {
    const slugs = new Set(group.map((d) => d.slug));
    const rest = selected.filter((s) => !slugs.has(s));
    saveSelectedDicts(on ? [...rest, ...slugs] : rest, dictionaries);
  };
  const row = (d: Dictionary) => (
    <PickerRow
      key={d.slug}
      d={d}
      checked={selectedSet.has(d.slug)}
      last={selectedSet.has(d.slug) && selected.length === 1}
      onToggle={() => toggleDict(d.slug, selected, dictionaries)}
    />
  );

  const f = filter.trim();
  const matches = (d: Dictionary) => matchesFilter(d, f);
  const byKind = groupByKind(primary.filter(matches));
  const shownIndexes = concordances.filter(matches).sort((a, b) => a.sort_order - b.sort_order);

  return (
    <Popover>
      <PopoverTrigger
        render={
          compact ? (
            <Button
              variant="ghost"
              size="icon-sm"
              type="button"
              className="text-muted-foreground hover:text-primary data-popup-open:bg-primary/10 data-popup-open:text-primary"
              aria-label={`Choose and order dictionaries (now: ${label})`}
              title={`Choose and order dictionaries (now: ${label})`}
            />
          ) : (
            <Button
              variant="outline"
              size="sm"
              type="button"
              className={triggerClass}
              aria-label={`Dictionaries: ${label}`}
            />
          )
        }
      >
        {compact ? (
          <SlidersHorizontalIcon className="size-3.5" aria-hidden />
        ) : (
          <>
            <LibraryBigIcon className="size-3.5 text-primary" aria-hidden />
            <span className="max-sm:hidden">Dictionaries</span>
            <span className="max-w-44 truncate leading-relaxed text-primary">{label}</span>
          </>
        )}
      </PopoverTrigger>
      <PopoverContent
        align="start"
        className="max-h-(--available-height) w-[min(25rem,calc(100vw-1.5rem))] gap-0 overflow-hidden rounded-xl p-0"
      >
        <div className="flex flex-col gap-2.5 border-b p-3">
          <div className="flex items-center justify-between gap-2">
            <Segmented
              label="Choose or order the dictionaries"
              size="sm"
              value={view}
              onChange={setView}
              options={[
                { id: 'choose', label: 'Choose', hint: 'Which dictionaries to search' },
                { id: 'order', label: 'Order', hint: 'Which results come first' }
              ]}
            />
            <p className="text-xs text-muted-foreground">Saved on this device</p>
          </div>
          {view === 'order' ? (
            <div className="flex min-h-6 items-center justify-between gap-2">
              <p className="text-xs text-muted-foreground">
                Results are shown in this order, first to last.
              </p>
              <ResetOrderButton prefs={prefs} />
            </div>
          ) : (
            <>
              <DictionaryPresets dictionaries={dictionaries} selected={selected} />
              <div className="flex items-center gap-2 rounded-lg bg-muted/60 px-2.5 focus-within:ring-2 focus-within:ring-ring/50">
                <SearchIcon className="size-3.5 text-muted-foreground" aria-hidden />
                <input
                  value={filter}
                  onChange={(e) => setFilter(e.target.value)}
                  placeholder="Find a dictionary…"
                  aria-label="Find a dictionary"
                  className="h-8 w-full bg-transparent text-sm outline-none placeholder:text-muted-foreground"
                />
              </div>
              {formsLocked ? (
                <p className="text-[11px] text-muted-foreground">
                  Inflected forms are always looked up.
                </p>
              ) : null}
            </>
          )}
        </div>
        {view === 'order' ? (
          <DictionaryOrder
            dictionaries={dictionaries}
            selected={selected}
            className="max-h-[min(36dvh,22rem)] min-h-32 flex-1 overscroll-contain p-2"
          />
        ) : (
          <div className="flex max-h-[min(24dvh,16rem)] min-h-32 flex-1 flex-col gap-3 overflow-y-auto overscroll-contain p-2">
            {dictionaries.length === 0 ? (
              <div
                className="flex flex-col gap-1.5 p-1"
                role="status"
                aria-label="Loading dictionaries"
              >
                {Array.from({ length: 6 }).map((_, i) => (
                  <Skeleton key={i} className="h-10 rounded-lg" />
                ))}
              </div>
            ) : byKind.size === 0 && shownIndexes.length === 0 ? (
              <p className="px-2 py-6 text-center text-sm text-muted-foreground">No match</p>
            ) : null}
            {DICT_KIND_ORDER.filter((k) => byKind.has(k)).map((kind) => {
              const group = byKind.get(kind)!;
              const on = group.filter((d) => selectedSet.has(d.slug)).length;
              return (
                <div key={kind} className="flex flex-col gap-0.5">
                  <div className="flex items-center justify-between px-2 pb-1">
                    <p className="text-[11px] font-semibold tracking-wider text-muted-foreground uppercase">
                      {DICT_KIND_LABELS[kind]}
                    </p>
                    <GroupToggle
                      all={on === group.length}
                      onClick={() => toggleGroup(group, on < group.length)}
                    />
                  </div>
                  {group.map(row)}
                </div>
              );
            })}
            {shownIndexes.length > 0 ? (
              <Collapsible
                // A filter that matches one shows it without a click.
                open={indexesOpen || f.length > 0}
                onOpenChange={setIndexesOpen}
                className="flex flex-col gap-0.5 border-t pt-2"
              >
                <div className="flex items-center justify-between gap-2 px-2">
                  <CollapsibleTrigger className="group flex min-w-0 flex-1 items-center gap-1.5 rounded-md py-1 text-left text-[11px] font-semibold tracking-wider text-muted-foreground uppercase hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none">
                    <ChevronRightIcon
                      className="size-3.5 shrink-0 transition-transform group-data-panel-open:rotate-90"
                      aria-hidden
                    />
                    <span className="truncate">Concordances &amp; Vedic Indexes</span>
                    <span className="font-normal tabular-nums">· {concordances.length}</span>
                    {indexesOn > 0 ? (
                      <span className="rounded-full bg-primary px-1.5 text-[10px] tracking-normal text-primary-foreground normal-case tabular-nums">
                        {indexesOn} on
                      </span>
                    ) : null}
                  </CollapsibleTrigger>
                  {indexesOpen || f ? (
                    <GroupToggle
                      all={shownIndexes.every((d) => selectedSet.has(d.slug))}
                      onClick={() =>
                        toggleGroup(
                          shownIndexes,
                          !shownIndexes.every((d) => selectedSet.has(d.slug))
                        )
                      }
                    />
                  ) : null}
                </div>
                <CollapsibleContent className="flex flex-col gap-0.5">
                  {shownIndexes.map(row)}
                </CollapsibleContent>
              </Collapsible>
            ) : null}
          </div>
        )}
        {/* A new tab: the selection made there reaches this page through localStorage. */}
        <Link
          to="/dict"
          target="_blank"
          rel="noopener"
          preload={false}
          className="flex items-center justify-between gap-2 border-t bg-muted/30 px-3.5 py-2.5 text-xs font-medium text-primary transition-colors hover:bg-primary/8 focus-visible:bg-primary/8 focus-visible:outline-none"
        >
          Manage all in Kośas
          <ExternalLinkIcon className="size-3.5" aria-hidden />
          <span className="sr-only">(new tab)</span>
        </Link>
      </PopoverContent>
    </Popover>
  );
}

export function SearchOptions({ prefs, mode }: { prefs: SearchPrefs; mode: 'sa' | 'en' }) {
  return (
    <Popover>
      <PopoverTrigger
        render={
          <Button
            variant="outline"
            size="sm"
            type="button"
            className={triggerClass}
            aria-label="Search options"
          />
        }
      >
        <SlidersHorizontalIcon className="size-3.5 text-primary" aria-hidden />
        <span>Options</span>
        {prefs.forms ? (
          <span
            className="size-1.5 rounded-full bg-primary"
            title="Inflected forms are looked up"
          />
        ) : null}
      </PopoverTrigger>
      <PopoverContent
        align="start"
        className="w-[min(22rem,calc(100vw-1.5rem))] gap-0 overflow-hidden rounded-xl p-0"
      >
        <div className="border-b bg-muted/40 px-3 py-2.5">
          <p className="text-sm font-semibold">Search options</p>
          <p className="text-xs text-muted-foreground">Saved on this device</p>
        </div>
        <div className="flex flex-col gap-1 p-2">
          <Label
            className={cn(
              'flex cursor-pointer items-start gap-3 rounded-lg p-2 font-normal hover:bg-muted',
              mode === 'en' && 'opacity-60'
            )}
          >
            <Checkbox
              className="mt-0.5"
              checked={prefs.forms}
              onCheckedChange={(v) => setSearchPrefs({ forms: v === true })}
            />
            <span className="flex flex-col gap-0.5">
              <span className="flex items-center gap-1.5 text-sm font-medium">
                <SparklesIcon className="size-3.5 text-saffron" aria-hidden />
                Find inflected forms
              </span>
              <span className="text-xs leading-relaxed text-muted-foreground">
                Analyse declined and conjugated words —{' '}
                <span className="font-devanagari">रामेण</span> →{' '}
                <span className="font-devanagari">राम</span>,{' '}
                <span className="font-devanagari">गतेन</span> →{' '}
                <span className="font-devanagari">गम्</span> — with their paradigm tables.
                {mode === 'en' ? ' (Sanskrit mode only.)' : null}
              </span>
            </span>
          </Label>
        </div>
        <div className="flex flex-col gap-1.5 border-t bg-muted/30 px-3 py-2.5 text-xs text-muted-foreground">
          <p className="flex items-center gap-1.5 font-medium text-foreground">
            <KeyboardIcon className="size-3.5" aria-hidden /> Typing
          </p>
          <p>
            In Sanskrit mode Latin letters turn into Devanagari as you type (
            <span className="font-mono">agni</span> → <span className="font-devanagari">अग्नि</span>
            ). <Kbd>Alt</Kbd>+<Kbd>X</Kbd> switches it off for the current search.
          </p>
          <p>
            <Kbd>/</Kbd> focuses the search box from anywhere.
          </p>
        </div>
      </PopoverContent>
    </Popover>
  );
}
