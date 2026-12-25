// The dictionaries on a word's base form, inside its panel: the works the reader has chosen for
// search (changeable here), one tab each in the reader's ranking, scrolled in place.
import { useState } from 'react';
import { useQueries, useQuery } from '@tanstack/react-query';
import { BookOpenIcon } from 'lucide-react';
import { DictionaryPicker } from '@/components/dict/filter';
import { KIND_ACCENT } from '@/components/dict/kind';
import { Senses } from '@/components/dict/quick-view';
import { NewTabRouteIcon } from '@/components/grammar/term-info';
import { Skeleton } from '@/components/ui/skeleton';
import { dictionariesQuery, searchQuery } from '@/lib/api/client';
import type { DictionaryHits, SearchResponse } from '@/lib/api/types';
import { resolveSelectedSlugs, sortDictGroups, useSearchPrefs } from '@/lib/search-prefs';
import { joinQuery, type PadaInfo, type Part } from '@/lib/vidyut/api';
import { setChedaPrefs, useChedaPrefs } from '@/lib/vidyut/cheda-store';
import { cn } from '@/lib/utils';
import { radioKeys } from './controls';

const SUFFIXES = new Set(['णिच्', 'सन्', 'यङ्', 'यङ्लुक्']);

/** `अनु + शुच् + णिच्` → its upasargas and root, as dictionaries write them. */
function rootParts(label: string | null | undefined): string[] {
  return (label ?? '')
    .split(' + ')
    .filter((p) => p && !SUFFIXES.has(p))
    .map((p) => (p === 'आङ्' ? 'आ' : p));
}

/** The headwords to try, in order: the stem, the prefixed root (अनुशुच्), the bare root. */
function useHeadwords(part: Part, a: PadaInfo | undefined): string[] {
  const root = rootParts(a?.kind === 'tinanta' ? a.lemma : a?.dhatu);
  // The root with its vowel (शुच्, शुच): it is no word of its own, so its end must not change.
  const bare = root.at(-1)?.endsWith('्');
  const joined = useQuery({
    ...joinQuery(bare ? [...root.slice(0, -1), root.at(-1)!.slice(0, -1)] : root),
    enabled: root.length > 1,
    retry: false
  });
  const prefixed = joined.data?.[0]?.replaceAll(' ', '');
  const stem = a && a.kind !== 'tinanta' ? [a.lemma] : a ? [] : [part.text];
  return [
    ...new Set([
      ...stem,
      ...(root.length > 1 && prefixed ? [bare ? `${prefixed}्` : prefixed] : []),
      ...root.slice(-1)
    ])
  ].filter(Boolean);
}

/** How the works open an article on a verb: `cl. 2. P.`, `Nom. P.` (MW), `2 P.`, `I. 1 P.` (Apte). */
const ROOT_ARTICLE = /\bcl\.\s*\d|\bNom\.\s*(?:P|Ā)|^\W*(?:[IVX]+\.\s*)?\d{1,2}\s*(?:P|Ā|A|U)\b/u;
const INDECLINABLE = /\bind\./u;

/** Whether an article is on a word of this class (या the root for याति, या the noun for याम्). */
function isKin(e: { senses: string[] }, kind: PadaInfo['kind'] | undefined): boolean {
  const start = (e.senses[0] ?? '').replace(/<[^>]*>/g, '').slice(0, 160);
  if (kind === 'avyaya') return INDECLINABLE.test(start);
  return ROOT_ARTICLE.test(start) === (kind === 'tinanta');
}

/** Entries whose headword is the word itself (in any spelling), not ones merely like it; of
 * homonyms, those of its class first. */
function exactHits(
  r: SearchResponse | undefined,
  kind: PadaInfo['kind'] | undefined
): DictionaryHits[] {
  return (r?.groups ?? [])
    .map((g) => {
      const exact = g.entries.filter((e) => e.match === 'exact');
      const kin = exact.filter((e) => isKin(e, kind));
      return { ...g, entries: [...kin, ...exact.filter((e) => !kin.includes(e))] };
    })
    .filter((g) => g.entries.length > 0);
}

export function DictionaryPanel({ part, analysis }: { part: Part; analysis?: PadaInfo }) {
  const dictionaries = useQuery(dictionariesQuery());
  const prefs = useSearchPrefs();
  const { dict: lastDict } = useChedaPrefs();
  const available = dictionaries.data ?? [];
  const slugs = resolveSelectedSlugs(prefs, available);
  const heads = useHeadwords(part, analysis);
  const [pickedHead, setPickedHead] = useState<string | null>(null);

  const results = useQueries({
    queries: heads.map((q) => ({
      ...searchQuery({ q, mode: 'sa' as const, dicts: slugs.join(','), forms: false }),
      enabled: slugs.length > 0
    }))
  });
  const found = heads.map((head, i) => ({
    head,
    hits: sortDictGroups(exactHits(results[i]?.data, analysis?.kind), prefs.order)
  }));
  // The reader's pick, else the first headword the dictionaries have.
  const shown =
    found.find((f) => f.head === pickedHead) ?? found.find((f) => f.hits.length) ?? found[0];
  const pending = dictionaries.isPending || results.some((r) => r.isPending);
  const waiting = pending && !shown?.hits.length;
  const group = shown?.hits.find((g) => g.dictionary.slug === lastDict) ?? shown?.hits[0];

  return (
    <section aria-label="In the dictionaries" className="flex min-h-0 flex-col gap-2">
      <div className="flex items-center gap-1.5">
        <BookOpenIcon className="size-3.5 shrink-0 text-primary" aria-hidden />
        <div className="flex min-w-0 flex-1 flex-wrap items-center gap-1">
          {found.map(({ head, hits }) => {
            const on = head === shown?.head;
            return (
              <button
                key={head}
                type="button"
                aria-pressed={on}
                onClick={() => setPickedHead(head)}
                className={cn(
                  'rounded-md px-1.5 font-devanagari text-sm leading-relaxed transition-colors focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none',
                  on ? 'font-semibold text-foreground' : 'text-muted-foreground hover:text-primary',
                  !hits.length && !pending && 'line-through decoration-muted-foreground/40'
                )}
              >
                {head}
              </button>
            );
          })}
        </div>
        {shown ? (
          <NewTabRouteIcon
            to="/"
            search={{ q: shown.head }}
            label="Search the site for it, in a new tab"
            preload={false}
            className="size-7"
          />
        ) : null}
        <DictionaryPicker dictionaries={available} selected={slugs} prefs={prefs} compact />
      </div>
      {shown && shown.hits.length > 1 ? (
        <div
          role="radiogroup"
          aria-label="Dictionaries"
          onKeyDown={radioKeys}
          className="flex [scrollbar-width:none] gap-1 overflow-x-auto p-px"
        >
          {shown.hits.map(({ dictionary: d }) => {
            const on = d.slug === group?.dictionary.slug;
            return (
              <button
                key={d.slug}
                type="button"
                role="radio"
                aria-checked={on}
                tabIndex={on ? 0 : -1}
                title={d.name}
                onClick={() => setChedaPrefs({ dict: d.slug })}
                className={cn(
                  'shrink-0 rounded-full px-2.5 py-0.5 font-devanagari text-xs font-medium ring-1 transition-colors focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none',
                  on
                    ? KIND_ACCENT[d.kind].badge
                    : 'text-muted-foreground ring-border hover:text-foreground'
                )}
              >
                {d.short_name}
              </button>
            );
          })}
        </div>
      ) : null}
      {waiting ? (
        <div className="flex flex-col gap-1.5" role="status" aria-label="Looking it up">
          <Skeleton className="h-4 w-11/12" />
          <Skeleton className="h-4 w-4/5" />
          <Skeleton className="h-4 w-2/3" />
        </div>
      ) : group ? (
        <div
          key={`${shown!.head}-${group.dictionary.slug}`}
          // Focusable, so the keyboard can scroll it.
          // eslint-disable-next-line jsx-a11y/no-noninteractive-tabindex
          tabIndex={0}
          role="region"
          aria-label={`${group.dictionary.name}: ${shown!.head}`}
          className="animate-surface -mx-1 flex max-h-52 flex-col gap-2 overflow-y-auto overscroll-contain rounded-lg px-1 outline-none focus-visible:ring-2 focus-visible:ring-ring [&_.sense-html]:text-[13px] [&_.sense-html]:leading-[1.65] [&_ol]:space-y-0.5"
        >
          {shown!.hits.length === 1 ? (
            <p className="text-[11px] font-medium text-muted-foreground">{group.dictionary.name}</p>
          ) : null}
          {group.entries.map((e) => (
            <article key={e.id}>
              {group.entries.length > 1 || e.headword !== shown!.head ? (
                <h4 className="font-devanagari text-sm font-semibold">{e.headword}</h4>
              ) : null}
              <Senses senses={e.senses} />
            </article>
          ))}
        </div>
      ) : (
        <p className="text-xs text-muted-foreground">
          {results.some((r) => r.isError)
            ? 'The dictionaries could not be reached.'
            : 'Not a headword of the dictionaries you chose.'}
        </p>
      )}
    </section>
  );
}
