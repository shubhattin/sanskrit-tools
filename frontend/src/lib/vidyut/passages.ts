// A text of any length cut into passages, the units Cheda reads: a verse (up to ॥ or a blank line),
// or a few sentences of prose. Everything written stays on the page (daṇḍas, verse numbers, notes in
// another script); only the Devanagari words go to vidyut and the AI.

/** A written word with what stands around it (युयुत्सवः। → युयुत्सवः + ।). */
export interface Token {
  before: string;
  word: string;
  after: string;
  /** Its number among the passage's words: the index of its chunk in the reading. */
  chunk: number;
}

export interface Passage {
  index: number;
  /** Tells the passage by its words, wherever it stands: what a reader's choices hang on. */
  key: string;
  /** As written, line by line. */
  lines: Token[][];
  /** What the server reads: the words and daṇḍas, one line per line. */
  text: string;
  words: number;
}

/** Letters: independent vowels, consonants, ॐ, avagraha, and the later additions (no daṇḍa, digit
 * or abbreviation sign). */
const LETTER = '\\u0904-\\u0939\\u093D\\u0950\\u0958-\\u0961\\u0972-\\u097F';
const HAS_LETTER = new RegExp(`[${LETTER}]`, 'u');
/** The word of a token, from its first letter to its last letter or sign. */
const WORD = new RegExp(`^(.*?)([${LETTER}](?:.*[\\u0900-\\u0963\\u0971-\\u097F])?)(.*)$`, 'su');
/** Not part of a word as the server reads it. */
const FOREIGN = /[^\u0900-\u0963\u0971-\u097F\u200C\u200D]/gu;

/** A verse ends at ॥, with the number after it if there is one (॥ १२ ॥, ॥१-१॥). */
const VERSE_END = /॥(?:\s*[०-९0-9][०-९0-9.\-–:]*\s*॥)?/gu;

const DANDA = /[।॥]/u;

/** Prose is cut at the first daṇḍa after this many words… */
const SENTENCES = 24;
/** …at the end of a line after this many, and in any case after this many (the server takes 80). */
const LINES = 40;
const MOST = 60;
/** Characters of a passage (the server takes 2,000 with the spaces and daṇḍas between). */
const MOST_CHARS = 1500;
/** Lines of a verse written without ॥. */
const VERSE_LINES = 4;

/** Short stable hash (cyrb53) in base 36. */
function hash(text: string): string {
  let a = 0xdeadbeef;
  let b = 0x41c6ce57;
  for (let i = 0; i < text.length; i++) {
    const c = text.charCodeAt(i);
    a = Math.imul(a ^ c, 2654435761);
    b = Math.imul(b ^ c, 1597334677);
  }
  a = Math.imul(a ^ (a >>> 16), 2246822507) ^ Math.imul(b ^ (b >>> 13), 3266489909);
  b = Math.imul(b ^ (b >>> 16), 2246822507) ^ Math.imul(a ^ (a >>> 13), 3266489909);
  return (4294967296 * (2097151 & b) + (a >>> 0)).toString(36);
}

export const countWords = (text: string) =>
  text.split(/\s+/).filter((w) => HAS_LETTER.test(w)).length;

class Builder {
  passages: Passage[] = [];
  private lines: Token[][] = [];
  private line: Token[] = [];
  private words = 0;
  private chars = 0;
  /** Signs before the first word of what follows (॥ १ ॥ at the head of a verse). */
  private ahead = '';

  token(raw: string) {
    const m = HAS_LETTER.test(raw) ? WORD.exec(raw) : null;
    if (!m) {
      const last = this.line.at(-1) ?? this.lines.at(-1)?.at(-1);
      if (last) last.after += ` ${raw}`;
      else this.ahead += `${raw} `;
      return;
    }
    const chars = m[2]!.length + 3;
    if (this.words >= MOST || this.chars + chars > MOST_CHARS) this.end();
    this.chars += chars;
    this.line.push({
      before: this.ahead + m[1]!,
      word: m[2]!,
      after: m[3]!,
      chunk: this.words++
    });
    this.ahead = '';
    if (this.words >= SENTENCES && DANDA.test(m[3]!)) this.end();
  }

  /** A line of the text ends. */
  newline() {
    if (!this.line.length) return;
    this.lines.push(this.line);
    this.line = [];
    const punctuated = this.lines.some((l) => l.some((t) => DANDA.test(t.after)));
    if (this.words >= LINES || (!punctuated && this.lines.length >= VERSE_LINES)) this.end();
  }

  /** The passage ends here. */
  end() {
    if (this.line.length) this.lines.push(this.line);
    if (this.lines.length) {
      const text = this.lines.map(lineText).join('\n');
      this.passages.push({
        index: this.passages.length,
        key: hash(text),
        lines: this.lines,
        text,
        words: this.words
      });
    }
    this.lines = [];
    this.line = [];
    this.words = 0;
    this.chars = 0;
  }
}

function lineText(line: Token[]): string {
  return line
    .map((t) => {
      const word = t.word.replace(FOREIGN, '');
      const danda = t.after.includes('॥') ? ' ॥' : t.after.includes('।') ? ' ।' : '';
      return word + danda;
    })
    .join(' ');
}

export function toPassages(text: string): Passage[] {
  const b = new Builder();
  const lines = text
    .normalize('NFC')
    .replaceAll('||', '॥')
    .replaceAll('|', '।')
    .split(/\r\n?|\n/);
  for (const line of lines) {
    if (!line.trim()) {
      b.end();
      continue;
    }
    let from = 0;
    for (const m of [...line.matchAll(VERSE_END), null]) {
      const to = m ? m.index + m[0].length : line.length;
      // The daṇḍa and number go with the word before them.
      const piece = m ? `${line.slice(from, m.index).trimEnd()} ${m[0]}` : line.slice(from);
      for (const t of piece.split(/\s+/)) if (t) b.token(t);
      if (m) b.end();
      from = to;
    }
    b.newline();
  }
  b.end();
  return b.passages;
}
