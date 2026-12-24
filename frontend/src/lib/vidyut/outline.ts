// The खण्डान्वयः of a passage: its words laid out from the main idea down, each a step in under the
// word it explains. The AI sends lines with depths (docs/api.md § Cheda); here they become a tree
// for the page and tab-indented text to paste under the verse.
import type { AiOutline, OutlineLine, OutlineWord } from './cheda';
import type { ChunkView, Word } from './reading';

export interface OutlineNode {
  words: OutlineWord[];
  under: OutlineNode[];
}

/** Lines with depths as a tree. A line is at most one step deeper than the one above it. */
export function nest(lines: OutlineLine[]): OutlineNode[] {
  const top: OutlineNode[] = [];
  /** The open branch: the list each depth adds to. */
  const lists = [top];
  for (const { depth, words } of lines) {
    const at = Math.min(depth, lists.length - 1);
    const node: OutlineNode = { words, under: [] };
    lists[at]!.push(node);
    lists.length = at + 1;
    lists.push(node.under);
  }
  return top;
}

/** Whether `b` stands written together with `a` before it: a hyphen shows the joint. */
export function joined(a: OutlineWord | undefined, b: OutlineWord): boolean {
  const last = a?.at.at(-1);
  const first = b.at[0];
  return !!last && !!first && last[0] === first[0] && last[1]! + 1 === first[1];
}

const shown = (w: OutlineWord) => (w.at.length ? w.text : `(${w.text})`);

/** One idea a paragraph, one tab a step. */
export function outlineText(o: AiOutline): string {
  return o.lines
    .map(({ depth, words }, i) => {
      const line = words
        .map((w, k) => (k === 0 ? '' : joined(words[k - 1], w) ? '-' : ' ') + shown(w))
        .join('');
      return (i > 0 && depth === 0 ? '\n' : '') + '\t'.repeat(depth) + line;
    })
    .join('\n');
}

/** The chunk as the AI split it, which is what its outline speaks of. */
const asRead = (chunk: ChunkView | undefined) =>
  chunk && chunk.selected === chunk.aiIndex ? chunk : undefined;

/** The page's words behind a word of the outline; none where the reader split the chunk otherwise. */
export const wordsOf = (chunks: ChunkView[], w: OutlineWord): Word[] =>
  w.at.flatMap(([c, i]) => asRead(chunks[c!])?.words[i!] ?? []);

/** Words the AI gave no place. */
export function leftOut(chunks: ChunkView[], o: AiOutline): Word[] {
  const placed = new Set(
    o.lines.flatMap((l) => l.words.flatMap((w) => w.at.map((a) => a.join('.'))))
  );
  return chunks.flatMap((c) => asRead(c)?.words ?? []).filter((w) => !placed.has(w.id));
}
