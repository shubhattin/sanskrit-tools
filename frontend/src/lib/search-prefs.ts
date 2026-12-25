import { useSyncExternalStore } from 'react';
import { z } from 'zod';
import type { Dictionary } from '@/lib/api/types';

/**
 * Search preferences persisted in localStorage: which dictionaries to search,
 * in which order their results are shown, and whether to analyse inflected forms. Parsed defensively so a stale or
 * hand-edited value never breaks the page (it falls back per field).
 */

const STORAGE_KEY = 'sans-dict-search-prefs';

/**
 * Monier-Williams and Apte, plus their English→Sanskrit volumes so that
 * English-mode search finds English headwords in the same two works.
 */
export const DEFAULT_DICTS: readonly string[] = ['mw', 'apte', 'mw-en', 'apte-en'];

export interface SearchPrefs {
  /** Selected dictionary slugs, or 'all' (every primary dictionary). Never an empty list. */
  dicts: string[] | 'all';
  /** Look up inflected forms (रामेण → राम, गतेन → गम्). */
  forms: boolean;
  /**
   * The reader's ranking: slugs, first shown first. Works it does not name follow in library order;
   * empty is library order throughout. It may name works that are switched off (they keep their
   * rank) or gone.
   */
  order: string[];
}

export const DEFAULT_PREFS: SearchPrefs = { dicts: [...DEFAULT_DICTS], forms: true, order: [] };

const slugSchema = z.string().regex(/^[a-z0-9-]{1,64}$/);
const prefsSchema = z.object({
  v: z.literal(1),
  dicts: z
    .union([z.literal('all'), z.array(slugSchema).min(1).max(200)])
    .catch(DEFAULT_PREFS.dicts),
  forms: z.boolean().catch(DEFAULT_PREFS.forms),
  // Missing in values stored before the ranking existed.
  order: z.array(slugSchema).max(200).catch([])
});

function parse(raw: string | null): SearchPrefs {
  if (!raw) return DEFAULT_PREFS;
  try {
    const r = prefsSchema.safeParse(JSON.parse(raw));
    if (!r.success) return DEFAULT_PREFS;
    const dicts = r.data.dicts === 'all' ? 'all' : [...new Set(r.data.dicts)];
    return { dicts, forms: r.data.forms, order: [...new Set(r.data.order)] };
  } catch {
    return DEFAULT_PREFS;
  }
}

let cachedRaw: string | null | undefined;
let cached: SearchPrefs = DEFAULT_PREFS;
/** Used only when localStorage cannot be written. */
let memoryOnly: SearchPrefs | null = null;
const listeners = new Set<() => void>();

function readRaw(): string | null {
  try {
    return localStorage.getItem(STORAGE_KEY);
  } catch {
    return null;
  }
}

/** The stored preferences, outside React. */
export function getSearchPrefs(): SearchPrefs {
  if (memoryOnly) return memoryOnly;
  const raw = readRaw();
  if (raw !== cachedRaw) {
    cachedRaw = raw;
    cached = parse(raw);
  }
  return cached;
}

function subscribe(cb: () => void): () => void {
  listeners.add(cb);
  // Keep tabs in sync.
  const onStorage = (e: StorageEvent) => {
    if (e.key === STORAGE_KEY) cb();
  };
  window.addEventListener('storage', onStorage);
  return () => {
    listeners.delete(cb);
    window.removeEventListener('storage', onStorage);
  };
}

export function setSearchPrefs(patch: Partial<SearchPrefs>): void {
  const next = { ...getSearchPrefs(), ...patch };
  if (Array.isArray(next.dicts) && next.dicts.length === 0) next.dicts = [...DEFAULT_DICTS];
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify({ v: 1, ...next }));
  } catch {
    // Storage unavailable (private mode / quota): keep it for this session.
    memoryOnly = next;
  }
  for (const l of listeners) l();
}

export function useSearchPrefs(): SearchPrefs {
  return useSyncExternalStore(subscribe, getSearchPrefs, () => DEFAULT_PREFS);
}

/* ───────────────────────────── Ranking ───────────────────────────── */

function sortByRank<T>(
  items: readonly T[],
  order: readonly string[],
  slugOf: (item: T) => string
): T[] {
  const rank = new Map(order.map((slug, i) => [slug, i]));
  // Stable: works without a rank keep the order they came in.
  return [...items].sort(
    (a, b) => (rank.get(slugOf(a)) ?? order.length) - (rank.get(slugOf(b)) ?? order.length)
  );
}

/** Works in the reader's ranking; the unranked ones follow in the order given. */
export function sortByDictOrder<T extends { slug: string; sort_order?: number }>(
  items: readonly T[],
  order: readonly string[]
): T[] {
  return sortByRank(items, order, (d) => d.slug);
}

/** The same for results grouped by work (`SearchResponse.groups`). */
export function sortDictGroups<T extends { dictionary: { slug: string; sort_order: number } }>(
  groups: readonly T[],
  order: readonly string[]
): T[] {
  return sortByRank(groups, order, (g) => g.dictionary.slug);
}

export function setDictOrder(order: readonly string[]): void {
  setSearchPrefs({ order: [...new Set(order)] });
}

/** Back to library order. */
export function resetDictOrder(): void {
  setDictOrder([]);
}

/**
 * Move a work to position `toIndex` of the list on screen (`visibleSlugs`, in its current order).
 * Ranked works that are not on screen (switched off) keep their places in the ranking.
 */
export function moveDictOrder(
  slug: string,
  toIndex: number,
  visibleSlugs: readonly string[]
): void {
  const from = visibleSlugs.indexOf(slug);
  const to = Math.max(0, Math.min(toIndex, visibleSlugs.length - 1));
  if (from < 0 || from === to) return;
  const moved = visibleSlugs.filter((s) => s !== slug);
  moved.splice(to, 0, slug);
  const visible = new Set(moved);
  // The places of the visible works, refilled in their new order; those without one yet go last.
  const next = moved.values();
  const order = getSearchPrefs().order.map((s) => (visible.has(s) ? next.next().value! : s));
  setDictOrder([...order, ...next]);
}

/* ───────────────────────────── Selection ───────────────────────────── */

type KindOf = Pick<Dictionary, 'slug' | 'kind'> & { sort_order?: number };

/** Lexicons and thesauri (the Gaṇapāṭha is grammar, not a thesaurus to look words up in). */
export function isPrimaryDictionary(d: KindOf): boolean {
  return d.kind === 'lexicon' || (d.kind === 'thesaurus' && d.slug !== 'ganapatha');
}

/** Vedic indexes: searchable, but only when the reader opts in. */
export function isConcordance(d: KindOf): boolean {
  return d.kind === 'concordance';
}

/**
 * Works the dictionary search covers. The rest (sūtra commentaries, dhātu works, the Gaṇapāṭha)
 * have their own pages: `/sutra`, `/dhatu`, `/dict/$slug`.
 */
export function isSearchableDictionary(d: KindOf): boolean {
  return isPrimaryDictionary(d) || isConcordance(d);
}

/**
 * Resolve stored slugs against the live dictionary list: unknown slugs and works outside the
 * dictionary search are dropped; if nothing survives, the defaults (or every primary dictionary)
 * are used. In the reader's ranking, else library order. Always pass the result to the API: no
 * `dicts` there means every work, commentaries included.
 *
 * While the list loads (`undefined`), the stored slugs are returned as they are; none for 'all'.
 */
export function resolveSelectedSlugs(
  prefs: SearchPrefs,
  available: readonly KindOf[] | undefined
): string[] {
  if (!available) {
    const stored = prefs.dicts === 'all' ? [] : prefs.dicts;
    return sortByRank(stored, prefs.order, (slug) => slug);
  }
  const library = [...available].sort((a, b) => (a.sort_order ?? 0) - (b.sort_order ?? 0));
  const ranked = sortByDictOrder(library, prefs.order);
  const pick = (slugs: readonly string[]) =>
    ranked.filter((d) => isSearchableDictionary(d) && slugs.includes(d.slug)).map((d) => d.slug);
  if (prefs.dicts !== 'all') {
    const picked = pick(prefs.dicts);
    if (picked.length > 0) return picked;
    const defaults = pick(DEFAULT_DICTS);
    if (defaults.length > 0) return defaults;
  }
  return ranked.filter(isPrimaryDictionary).map((d) => d.slug);
}

/** Every primary dictionary is selected (concordances or not). */
export function isEveryPrimary(selected: readonly string[], available: readonly KindOf[]): boolean {
  const on = new Set(selected);
  const primary = available.filter(isPrimaryDictionary);
  return primary.length > 0 && primary.every((d) => on.has(d.slug));
}

/** Save a selection (its order is `prefs.order`, left alone here). An empty one is ignored: one work always stays selected. */
export function saveSelectedDicts(next: Iterable<string>, available: readonly KindOf[]): void {
  const on = new Set(next);
  const works = available.filter((d) => isSearchableDictionary(d) && on.has(d.slug));
  if (works.length === 0) return;
  // Exactly the primary ones: 'all', so dictionaries added later are searched too.
  const slugs = works.map((d) => d.slug);
  const all = isEveryPrimary(slugs, available) && works.every(isPrimaryDictionary);
  setSearchPrefs({ dicts: all ? 'all' : slugs });
}

/** Select every primary dictionary, keeping the concordances the reader opted into. */
export function selectAllPrimary(selected: readonly string[], available: readonly KindOf[]): void {
  const primary = available.filter(isPrimaryDictionary).map((d) => d.slug);
  if (primary.length === 0) setSearchPrefs({ dicts: 'all' });
  else {
    const on = new Set(selected);
    const kept = available.filter((d) => isConcordance(d) && on.has(d.slug)).map((d) => d.slug);
    saveSelectedDicts([...primary, ...kept], available);
  }
}

/** Switch one work on or off. */
export function toggleDict(
  slug: string,
  selected: readonly string[],
  available: readonly KindOf[]
): void {
  saveSelectedDicts(
    selected.includes(slug) ? selected.filter((s) => s !== slug) : [...selected, slug],
    available
  );
}
