// Pointing at a word lights up the words that go with it by their grammar.
import type { Relation, Word } from '@/lib/vidyut/reading';

/** How a word looks beside the one pointed at. */
const RELATION: Record<Relation, string> = {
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
