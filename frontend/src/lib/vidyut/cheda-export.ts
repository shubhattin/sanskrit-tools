// A reading as text to keep: plain text for notes, Markdown and CSV tables for study sheets.
import type { Passage } from './passages';
import { padaPlain } from './labels';
import { proseOrder, type ChunkView } from './reading';
import type { AiOutline, AnvayaWord } from './cheda';
import { outlineText } from './outline';

export interface ReadPassage {
  passage: Passage;
  chunks: ChunkView[];
  anvaya?: AnvayaWord[];
  translation?: string;
  outline?: AiOutline;
}

const written = (p: Passage) =>
  p.lines.map((l) => l.map((t) => t.before + t.word + t.after).join(' ')).join('\n');

const wordsOf = (r: ReadPassage) => r.chunks.flatMap((c) => c.words);

const COLUMNS = ['Word', 'Base', 'Grammar', 'Meaning'] as const;

const rows = (r: ReadPassage) =>
  wordsOf(r).map((w) => [
    w.part.text,
    w.analysis?.lemma ?? '',
    w.analysis ? padaPlain(w.analysis) : '',
    w.gloss ?? ''
  ]);

function prose(r: ReadPassage): string {
  return (proseOrder(r.chunks, r.anvaya) ?? [])
    .map((x) => ('word' in x ? x.word.part.text : `(${x.supplied})`))
    .join(' ');
}

/** What stands under a passage in both text forms: split words, prose order, translation. */
function lines(r: ReadPassage): string[] {
  const out = [
    `पदच्छेदः: ${wordsOf(r)
      .map((w) => w.part.text)
      .join(' ')}`
  ];
  const order = prose(r);
  if (order) out.push(`अन्वयः: ${order}`);
  if (r.translation) out.push(r.translation);
  return out;
}

export function toPlainText(list: ReadPassage[]): string {
  return list
    .map((r) => {
      const words = rows(r).map(([word, base, grammar, meaning]) => {
        const what = [base, grammar].filter(Boolean).join(', ');
        return `  ${word}${what ? ` (${what})` : ''}${meaning ? `: ${meaning}` : ''}`;
      });
      return [written(r.passage), '', ...lines(r), '', ...words].join('\n');
    })
    .join('\n\n\n');
}

/** Each verse with its खण्डान्वयः under it, a tab a step; verses without one are left out. */
export function toOutlines(list: Pick<ReadPassage, 'passage' | 'outline'>[]): string {
  return list
    .flatMap((r) => (r.outline ? `${written(r.passage)}\n\n${outlineText(r.outline)}` : []))
    .join('\n\n\n');
}

export function toMarkdown(list: ReadPassage[]): string {
  const cell = (s: string) => s.replaceAll('|', '\\|');
  const row = (cells: readonly string[]) => `| ${cells.map(cell).join(' | ')} |`;
  return list
    .map((r) =>
      [
        written(r.passage)
          .split('\n')
          .map((l) => `> ${l}`)
          .join('  \n'),
        '',
        lines(r).join('  \n'),
        '',
        row(COLUMNS),
        row(COLUMNS.map(() => '---')),
        ...rows(r).map(row)
      ].join('\n')
    )
    .join('\n\n');
}

export function toCsv(list: ReadPassage[]): string {
  const cell = (s: string) => (/[",\n]/.test(s) ? `"${s.replaceAll('"', '""')}"` : s);
  const table = [
    ['Verse', ...COLUMNS],
    ...list.flatMap((r) => rows(r).map((cells) => [String(r.passage.index + 1), ...cells]))
  ];
  // The mark at the start makes spreadsheets read it as UTF-8.
  return `\uFEFF${table.map((r) => r.map(cell).join(',')).join('\r\n')}\r\n`;
}
