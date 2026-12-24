import { useState, type ReactNode } from 'react';
import { ChevronDownIcon, ScrollTextIcon, SproutIcon, type LucideIcon } from 'lucide-react';
import { NewTabRouteIcon } from '@/components/grammar/term-info';
import { Button } from '@/components/ui/button';
import { cn } from '@/lib/utils';
import type { Dictionary, Entry, EntryHit } from '@/lib/api/types';
import { DataList } from './entry-data';
import { KIND_ACCENT } from './kind';
import { DictionaryInfo, DirectionTag } from './filter';
import { DhatuQuickSheet, EntryQuickSheet, SutraQuickSheet } from './quick-view';
import { MatchBadge, SenseHtml } from './sense';

/** Entries longer than this (HTML chars) start collapsed. */
const COLLAPSE_CHARS = 1400;

/** The sūtra and the root an entry belongs to: each opens in a sheet over the page. */
export function SutraDhatuLinks({ entry }: { entry: Entry }) {
  const [open, setOpen] = useState<'sutra' | 'dhatu' | null>(null);
  const { sutra_id: sutraId, dhatu_id: dhatuId } = entry;
  if (!sutraId && !dhatuId) return null;
  return (
    <div className="flex flex-wrap gap-2 pt-1">
      {sutraId ? (
        <>
          <ReferenceButton icon={ScrollTextIcon} onClick={() => setOpen('sutra')}>
            Sūtra {sutraId}
          </ReferenceButton>
          <SutraQuickSheet
            sutraId={sutraId}
            open={open === 'sutra'}
            onOpenChange={(v) => setOpen(v ? 'sutra' : null)}
          />
        </>
      ) : null}
      {dhatuId ? (
        <>
          <ReferenceButton icon={SproutIcon} onClick={() => setOpen('dhatu')}>
            Dhātu #{dhatuId}
          </ReferenceButton>
          <DhatuQuickSheet
            dhatuId={dhatuId}
            open={open === 'dhatu'}
            onOpenChange={(v) => setOpen(v ? 'dhatu' : null)}
          />
        </>
      ) : null}
    </div>
  );
}

function ReferenceButton({
  icon: Icon,
  onClick,
  children
}: {
  icon: LucideIcon;
  onClick: () => void;
  children: ReactNode;
}) {
  return (
    <button
      type="button"
      aria-haspopup="dialog"
      onClick={onClick}
      className="inline-flex h-7 items-center gap-1.5 rounded-full border px-2.5 text-xs font-medium text-muted-foreground tabular-nums transition-colors hover:border-primary/50 hover:bg-primary/6 hover:text-primary focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none"
    >
      <Icon className="size-3.5" aria-hidden />
      {children}
    </button>
  );
}

export function EntryHeadword({ headword, className }: { headword: string; className?: string }) {
  return <span className={cn('font-devanagari', className)}>{headword}</span>;
}

/**
 * Renders each sense as its own block (never slicing HTML strings). Long
 * entries are clipped with CSS and a fade until expanded.
 */
export function EntrySenses({ senses }: { senses: string[] }) {
  const totalChars = senses.reduce((n, s) => n + s.length, 0);
  const collapsible = totalChars > COLLAPSE_CHARS;
  const [expanded, setExpanded] = useState(false);
  const clipped = collapsible && !expanded;
  return (
    <div>
      <div
        className={cn(
          'relative',
          clipped &&
            'max-h-64 overflow-hidden [mask-image:linear-gradient(to_bottom,black_70%,transparent)]'
        )}
      >
        {senses.length === 1 ? (
          <SenseHtml html={senses[0]} />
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
      {collapsible ? (
        <Button
          variant="ghost"
          size="sm"
          className="mt-1 h-7 px-2 text-xs"
          onClick={() => setExpanded((v) => !v)}
          aria-expanded={expanded}
        >
          {expanded ? 'Show less' : 'Show more'}
          <ChevronDownIcon
            className={cn('size-3.5 transition-transform', expanded && 'rotate-180')}
          />
        </Button>
      ) : null}
    </div>
  );
}

/** One dictionary's hits on the search page. A headword opens its entry in a sheet. */
export function DictionaryGroupCard({
  dictionary,
  entries,
  total
}: {
  dictionary: Dictionary;
  entries: EntryHit[];
  total: number;
}) {
  const [openId, setOpenId] = useState<number | null>(null);
  return (
    <section
      id={`dict-${dictionary.slug}`}
      aria-label={dictionary.name}
      className="scroll-mt-32 rounded-2xl border bg-card shadow-(--elevation-1) lg:scroll-mt-20"
    >
      <header className="flex items-center gap-2 border-b px-4 py-3 sm:px-6">
        <span
          className={cn(
            'shrink-0 rounded-md px-1.5 py-0.5 font-devanagari text-xs font-bold ring-1',
            KIND_ACCENT[dictionary.kind].badge
          )}
        >
          {dictionary.short_name}
        </span>
        <h2 className="min-w-0 truncate text-sm font-medium text-muted-foreground">
          {dictionary.name}
        </h2>
        <DirectionTag dictionary={dictionary} />
        <DictionaryInfo dictionary={dictionary} side="bottom" />
        <span className="ml-auto shrink-0 text-xs text-muted-foreground tabular-nums">
          {total > entries.length ? `${entries.length} of ${total}` : total}{' '}
          {total === 1 ? 'hit' : 'hits'}
        </span>
      </header>
      <div className="flex flex-col divide-y divide-border/60">
        {entries.map((entry) => (
          <article key={entry.id} className="flex flex-col gap-1.5 px-4 py-4 sm:px-6 sm:py-5">
            <div className="flex flex-wrap items-center gap-x-1.5 gap-y-1">
              <h3 className="min-w-0">
                <button
                  type="button"
                  aria-haspopup="dialog"
                  title="Open the entry here"
                  onClick={() => setOpenId(entry.id)}
                  className="rounded-sm text-left font-devanagari text-xl leading-normal font-semibold underline-offset-4 transition-colors hover:text-primary hover:underline hover:decoration-1 focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none sm:text-2xl"
                >
                  {entry.headword}
                </button>
              </h3>
              <NewTabRouteIcon
                to="/entry/$id"
                params={{ id: String(entry.id) }}
                preload={false}
                label="Open entry in new tab"
                className="opacity-60 hover:opacity-100 focus-visible:opacity-100"
              />
              {/* Exact hits come first and are what was asked for: only the others say why. */}
              {entry.match === 'exact' ? null : <MatchBadge match={entry.match} />}
            </div>
            {entry.snippet ? (
              <SenseHtml html={entry.snippet} className="text-sm text-muted-foreground" />
            ) : null}
            <EntrySenses senses={entry.senses} />
            <DataList slug={dictionary.slug} data={entry.data} />
            <SutraDhatuLinks entry={entry} />
          </article>
        ))}
      </div>
      <EntryQuickSheet
        entryId={openId}
        open={openId !== null}
        onOpenChange={(v) => {
          if (!v) setOpenId(null);
        }}
      />
    </section>
  );
}

export function SutraText({ text, className }: { text: string; className?: string }) {
  return <span className={cn('font-devanagari', className)}>{text}</span>;
}

export function DhatuHeadword({ text, className }: { text: string; className?: string }) {
  return <span className={cn('font-devanagari', className)}>{text}</span>;
}
