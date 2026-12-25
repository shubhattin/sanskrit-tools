import assert from 'node:assert/strict';
import { beforeEach, test } from 'node:test';
import type { DictKind } from './api/generated/types.gen';
import {
  DEFAULT_DICTS,
  getSearchPrefs,
  moveDictOrder,
  resetDictOrder,
  resolveSelectedSlugs,
  saveSelectedDicts,
  setDictOrder,
  setSearchPrefs,
  sortByDictOrder,
  sortDictGroups,
  toggleDict
} from './search-prefs';

const KEY = 'sans-dict-search-prefs';
const store = new Map<string, string>();
Object.defineProperty(globalThis, 'localStorage', {
  configurable: true,
  value: {
    getItem: (k: string) => store.get(k) ?? null,
    setItem: (k: string, v: string) => void store.set(k, v)
  }
});
const put = (value: unknown) => store.set(KEY, JSON.stringify(value));

const work = (slug: string, sort_order: number, kind: DictKind) => ({
  slug,
  sort_order,
  kind
});
const library = [
  work('mw', 1, 'lexicon'),
  work('apte', 2, 'lexicon'),
  work('vcp', 3, 'lexicon'),
  work('mw-en', 4, 'lexicon'),
  work('apte-en', 5, 'lexicon'),
  work('vedic', 6, 'concordance'),
  work('kashika', 7, 'sutra_commentary')
];
const selected = () => resolveSelectedSlugs(getSearchPrefs(), library);

beforeEach(() => store.clear());

test('values stored before the ranking existed keep working', () => {
  put({ v: 1, dicts: ['apte', 'mw'], forms: false });
  assert.deepEqual(getSearchPrefs(), { dicts: ['apte', 'mw'], forms: false, order: [] });
  assert.deepEqual(selected(), ['mw', 'apte']);
});

test('a broken ranking is dropped, the rest is kept', () => {
  for (const order of ['mw', [1], ['<b>'], null]) {
    put({ v: 1, dicts: ['vcp'], forms: false, order });
    assert.deepEqual(getSearchPrefs(), { dicts: ['vcp'], forms: false, order: [] });
  }
  put({ v: 1, dicts: 'all', forms: true, order: ['vcp', 'mw', 'vcp'] });
  assert.deepEqual(getSearchPrefs().order, ['vcp', 'mw']);
});

test('ranked works first, the others as they came', () => {
  const came = [library[3]!, library[0]!, library[1]!, library[2]!];
  const slugs = (order: string[]) => sortByDictOrder(came, order).map((d) => d.slug);
  assert.deepEqual(slugs([]), ['mw-en', 'mw', 'apte', 'vcp']);
  assert.deepEqual(slugs(['vcp', 'gone', 'mw']), ['vcp', 'mw', 'mw-en', 'apte']);
  const groups = came.map((dictionary) => ({ dictionary }));
  assert.deepEqual(
    sortDictGroups(groups, ['apte']).map((g) => g.dictionary.slug),
    ['apte', 'mw-en', 'mw', 'vcp']
  );
  assert.equal(came[0]!.slug, 'mw-en');
});

test('the selection comes back ranked', () => {
  assert.deepEqual(selected(), [...DEFAULT_DICTS]);
  setDictOrder(['apte-en', 'kashika', 'vcp', 'apte']);
  assert.deepEqual(selected(), ['apte-en', 'apte', 'mw', 'mw-en']);
  setSearchPrefs({ dicts: 'all' });
  assert.deepEqual(selected(), ['apte-en', 'vcp', 'apte', 'mw', 'mw-en']);
  setSearchPrefs({ dicts: ['gone'] });
  assert.deepEqual(selected(), ['apte-en', 'apte', 'mw', 'mw-en']);
  // The list has not loaded.
  setSearchPrefs({ dicts: ['mw', 'apte'] });
  assert.deepEqual(resolveSelectedSlugs(getSearchPrefs(), undefined), ['apte', 'mw']);
});

test('moving a work', () => {
  moveDictOrder('apte', 1, selected());
  moveDictOrder('mw', -5, selected());
  moveDictOrder('gone', 0, selected());
  assert.deepEqual(getSearchPrefs().order, [], 'nothing moved, nothing stored');
  moveDictOrder('apte-en', 0, selected());
  assert.deepEqual(selected(), ['apte-en', 'mw', 'apte', 'mw-en']);
  moveDictOrder('apte-en', 99, selected());
  assert.deepEqual(selected(), ['mw', 'apte', 'mw-en', 'apte-en']);
  resetDictOrder();
  assert.deepEqual(getSearchPrefs().order, []);
});

test('switching works on and off leaves the ranking alone', () => {
  setSearchPrefs({ dicts: ['mw', 'apte', 'vcp'] });
  moveDictOrder('vcp', 0, selected());
  assert.deepEqual(selected(), ['vcp', 'mw', 'apte']);
  toggleDict('mw', selected(), library);
  assert.deepEqual(selected(), ['vcp', 'apte']);
  // `mw` is off, and keeps its place between the two.
  moveDictOrder('apte', 0, selected());
  assert.deepEqual(getSearchPrefs().order, ['apte', 'mw', 'vcp']);
  toggleDict('mw', selected(), library);
  assert.deepEqual(selected(), ['apte', 'mw', 'vcp']);
  saveSelectedDicts(['vedic', 'vcp'], library);
  assert.deepEqual(getSearchPrefs().order, ['apte', 'mw', 'vcp']);
  assert.deepEqual(selected(), ['vcp', 'vedic']);
});
