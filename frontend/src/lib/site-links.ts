// Links to the site's own pages as the agent writes them (`/entry/123`, `/vidyut/nama?stem=…`, a
// tool's `page`): what each one opens in place, and the address it has for a new tab.
import type { DhatuArgs, LingaId, PrayogaId, SanadiId } from '@/lib/vidyut/api';
import { LINGAS, PRAYOGAS, SANADIS, UPASARGAS } from '@/lib/vidyut/labels';

export type SiteTarget =
  | { kind: 'entry'; id: number }
  /** `1.1.001` */
  | { kind: 'sutra'; id: string }
  | { kind: 'dhatu'; id: number }
  | { kind: 'paradigm'; id: number; cell?: number }
  /** A declension (the Nāma tool). */
  | { kind: 'nama'; stem: string; linga?: LingaId }
  /** A root's conjugation, or its kṛdantas (the Dhātu tool). */
  | { kind: 'conjugation'; dhatu: DhatuArgs; prayoga?: PrayogaId; krt?: boolean }
  /** A text read word by word. */
  | { kind: 'cheda'; text: string }
  /** Any other page of the site: it opens in a new tab. */
  | { kind: 'page'; href: string };

const LINGA_IDS = new Set<string>(LINGAS.map((l) => l.id));
const PRAYOGA_IDS = new Set<string>(PRAYOGAS.map((p) => p.id));
const SANADI_IDS = new Set<string>(SANADIS.map((s) => s.id));
const UPA_SET = new Set<string>(UPASARGAS);

const decode = (s: string) => {
  try {
    return decodeURIComponent(s.replace(/\+/g, ' '));
  } catch {
    return s;
  }
};

/**
 * The query of an address, read by hand: `URL` drops newlines, and the text of a verse
 * (`/vidyut/cheda?q=…`) keeps its lines.
 */
function readQuery(query: string): Map<string, string> {
  const out = new Map<string, string>();
  for (const pair of query.split('&')) {
    if (!pair) continue;
    const at = pair.indexOf('=');
    const key = decode(at < 0 ? pair : pair.slice(0, at));
    if (!out.has(key)) out.set(key, at < 0 ? '' : decode(pair.slice(at + 1)));
  }
  return out;
}

/** A comma list, or TanStack's JSON array (`["nic"]`). */
function readList(value: string | undefined): string[] {
  if (!value) return [];
  if (value.startsWith('[')) {
    try {
      const parsed: unknown = JSON.parse(value);
      if (Array.isArray(parsed)) return parsed.filter((x): x is string => typeof x === 'string');
    } catch {
      // A plain comma list after all.
    }
  }
  return value
    .split(',')
    .map((s) => s.trim())
    .filter(Boolean);
}

/** TanStack writes a string that looks like JSON in quotes (`?stem="राम"`). */
function unquote(value: string | undefined): string | undefined {
  if (!value) return undefined;
  const v = value.trim();
  if (v.length >= 2 && v.startsWith('"') && v.endsWith('"')) {
    try {
      const parsed: unknown = JSON.parse(v);
      if (typeof parsed === 'string') return parsed;
    } catch {
      // As written.
    }
  }
  return v;
}

/** The path and query of a link to the site, or null for one off it. */
function sitePath(href: string, origin?: string) {
  let path = href.trim();
  const site = origin ?? (typeof window === 'undefined' ? undefined : window.location.origin);
  if (site && path.startsWith(site + '/')) path = path.slice(site.length);
  if (!path.startsWith('/') || path.startsWith('//')) return null;
  const hashAt = path.indexOf('#');
  if (hashAt >= 0) path = path.slice(0, hashAt);
  const queryAt = path.indexOf('?');
  return {
    pathname: decode(queryAt < 0 ? path : path.slice(0, queryAt)).replace(/\/+$/, '') || '/',
    query: readQuery(queryAt < 0 ? '' : path.slice(queryAt + 1))
  };
}

const positive = (s: string | undefined) => {
  const n = Number(s);
  return Number.isInteger(n) && n > 0 ? n : undefined;
};

/** `/entry/12`, `/dhatu/7`, `/paradigm/4?cell=2`, `/sutra/1.1.001`. */
function pageTarget(page: string, id: string, query: Map<string, string>): SiteTarget | null {
  if (page === 'sutra') return /^\d+\.\d+\.\d+$/.test(id) ? { kind: 'sutra', id } : null;
  const n = positive(id);
  if (!n) return null;
  if (page === 'entry') return { kind: 'entry', id: n };
  if (page === 'dhatu') return { kind: 'dhatu', id: n };
  if (page !== 'paradigm') return null;
  const cell = query.has('cell') ? Number(query.get('cell')) : NaN;
  return Number.isInteger(cell) && cell >= 0
    ? { kind: 'paradigm', id: n, cell }
    : { kind: 'paradigm', id: n };
}

/**
 * What a link opens. `null` for an address off the site (the web, mail): those keep a plain link.
 * `origin` is the site's own, for absolute links to it.
 */
export function parseSiteHref(href: string, origin?: string): SiteTarget | null {
  const at = sitePath(href, origin);
  if (!at) return null;
  const { pathname, query } = at;
  // Written again with its text encoded: a raw newline in an `href` would be dropped.
  const search = new URLSearchParams([...query]).toString();
  const page: SiteTarget = { kind: 'page', href: search ? `${pathname}?${search}` : pathname };
  const [, first = '', second = '', ...rest] = pathname.split('/');
  if (rest.length || !second) return page;
  const target =
    first === 'vidyut' ? vidyutTarget(second, query) : pageTarget(first, second, query);
  return target ?? page;
}

function vidyutTarget(tool: string | undefined, query: Map<string, string>): SiteTarget | null {
  switch (tool) {
    case 'nama': {
      // A derived stem (`from`) needs the tool itself.
      const stem = unquote(query.get('stem'));
      if (!stem || query.has('from')) return null;
      const linga = unquote(query.get('linga'));
      return linga && LINGA_IDS.has(linga)
        ? { kind: 'nama', stem, linga: linga as LingaId }
        : { kind: 'nama', stem };
    }
    case 'dhatu': {
      const code = unquote(query.get('code'));
      if (!code || !/^\d{2}\.\d{4}$/.test(code)) return null;
      const sanadi = readList(query.get('sanadi')).filter((s): s is SanadiId => SANADI_IDS.has(s));
      const upasargas = readList(query.get('upa')).filter((u) => UPA_SET.has(u));
      const dhatu: DhatuArgs = { code };
      if (sanadi.length) dhatu.sanadi = sanadi;
      if (upasargas.length) dhatu.upasargas = upasargas;
      const prayoga = unquote(query.get('prayoga'));
      return {
        kind: 'conjugation',
        dhatu,
        ...(prayoga && PRAYOGA_IDS.has(prayoga) ? { prayoga: prayoga as PrayogaId } : {}),
        ...(unquote(query.get('tab')) === 'krt' ? { krt: true } : {})
      };
    }
    case 'cheda': {
      const text = unquote(query.get('q'))?.trim();
      return text ? { kind: 'cheda', text } : null;
    }
    default:
      return null;
  }
}

/** The address of a target, for a new tab (and for the link's `href`). */
export function siteHref(target: SiteTarget): string {
  switch (target.kind) {
    case 'entry':
      return `/entry/${target.id}`;
    case 'sutra':
      return `/sutra/${target.id}`;
    case 'dhatu':
      return `/dhatu/${target.id}`;
    case 'paradigm':
      return `/paradigm/${target.id}${target.cell !== undefined ? `?cell=${target.cell}` : ''}`;
    case 'nama': {
      const q = new URLSearchParams({ stem: target.stem });
      if (target.linga) q.set('linga', target.linga);
      return `/vidyut/nama?${q.toString()}`;
    }
    case 'conjugation': {
      const q = new URLSearchParams({ code: target.dhatu.code });
      if (target.dhatu.sanadi?.length) q.set('sanadi', target.dhatu.sanadi.join(','));
      if (target.dhatu.upasargas?.length) q.set('upa', target.dhatu.upasargas.join(','));
      if (target.prayoga && target.prayoga !== 'kartari') q.set('prayoga', target.prayoga);
      if (target.krt) q.set('tab', 'krt');
      return `/vidyut/dhatu?${q.toString()}`;
    }
    case 'cheda':
      return `/vidyut/cheda?${new URLSearchParams({ q: target.text }).toString()}`;
    case 'page':
      return target.href;
  }
}

/** Devanagari letters: vowels, consonants, ॐ, avagraha. */
const LETTER = /[\u0904-\u0939\u093D\u0950\u0958-\u0961\u0972-\u097F]/u;
/** A word of Devanagari, or a daṇḍa / verse number between them. */
const DEVA_TOKEN = /^(?:[\u0900-\u0963\u0966-\u097F।॥.,;:!?'"“”‘’()\-–—]|\u200C|\u200D)+$/u;

/**
 * The Sanskrit of a message, for reading: on each line its longest run of Devanagari words (so a
 * request around a verse leaves the verse), lines without any dropped. `''` when there is none.
 */
export function sanskritOf(text: string): string {
  const lines: string[] = [];
  for (const line of text.split('\n')) {
    let best: string[] = [];
    let run: string[] = [];
    for (const token of line.split(/\s+/)) {
      if (token && DEVA_TOKEN.test(token)) {
        run.push(token);
        continue;
      }
      if (countLettered(run) > countLettered(best)) best = run;
      run = [];
    }
    if (countLettered(run) > countLettered(best)) best = run;
    const kept = trimPunctuation(best).join(' ');
    if (kept) lines.push(kept);
  }
  return lines.join('\n');
}

const countLettered = (tokens: string[]) => tokens.filter((t) => LETTER.test(t)).length;

/** Brackets and quotes around a run go; daṇḍas stay. */
function trimPunctuation(tokens: string[]): string[] {
  return tokens
    .map((t) => t.replace(/^[(“"‘'\-–—]+/u, '').replace(/[)”"’'\-–—,;:]+$/u, ''))
    .filter(Boolean);
}

/** Words of Devanagari in a text. */
export function sanskritWords(text: string): number {
  return text.split(/\s+/).filter((t) => LETTER.test(t)).length;
}
