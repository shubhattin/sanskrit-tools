// The words of a passage as buttons, wherever they stand: pointing at one lights up the words that go
// with it by their grammar, clicking it opens its panel.
import type { Relation, Word } from '@/lib/vidyut/reading';
import type { Shared, Surface } from './passage';

/** How a word looks beside the one pointed at. */
export const RELATION: Record<Relation, string> = {
  agrees: 'bg-sky-500/18 shadow-[0_0_0_1.5px_oklch(0.68_0.15_240/0.55)]',
  verb: 'bg-emerald-500/20 shadow-[0_0_0_1.5px_oklch(0.72_0.17_160/0.65)]',
  subject: 'bg-saffron/20 shadow-[0_0_0_1.5px_var(--saffron)]'
};

export const relationOf = (lit: Map<string, Relation> | null, words: Word[]) => {
  for (const w of words) {
    const r = lit?.get(w.id);
    if (r) return RELATION[r];
  }
  return undefined;
};

export const pointing = (onPoint: (ids: string[] | null) => void, words: Word[]) => ({
  onPointerEnter: () => onPoint(words.map((w) => w.id)),
  onPointerLeave: () => onPoint(null),
  onFocus: () => onPoint(words.map((w) => w.id)),
  onBlur: () => onPoint(null)
});

type At = [chunk: number, word: number];

export const atOf = (w: Word): At[] => [[w.chunk, w.index]];

/** Whether the panel open on the page is of one of these words. */
const isOpen = (p: Shared, at: At[]) =>
  at.some(([c, i]) => p.open?.chunk === c && p.open.word === i);

/** Whether one of these words is open or pointed at, here or elsewhere in the passage. */
export const isMarked = (p: Shared, at: At[]) =>
  isOpen(p, at) || at.some((a) => p.pointed?.includes(a.join('.')));

/** What makes a button open the panel of the word at `at`; `elementOf` finds it by its data. */
export const opens = (p: Shared, surface: Surface, at: At[], words: Word[]) => ({
  type: 'button' as const,
  'data-w': at.map(([c, i]) => `${p.passage.index}.${c}.${i}`).join(' '),
  'data-surface': surface,
  'aria-haspopup': 'dialog' as const,
  'aria-expanded': p.open?.surface === surface && isOpen(p, at),
  onClick: () => {
    const [chunk, word] = at[0]!;
    p.onOpen({ passage: p.passage.index, chunk, word, surface });
  },
  ...pointing(p.onPoint, words)
});
