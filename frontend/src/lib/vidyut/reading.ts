// A passage as the page shows it: vidyut's candidates, the AI's reading of them and the reader's own
// choices brought together. Pure functions, shared by the Cheda reader and Sandhi's split tab.
import type { AiChunk, AiWord, PadaInfo, Part, Reading } from './api';
import type { AnvayaWord, ChedaChunk } from './cheda';
import type { Choices } from './cheda-store';

export interface ReadingView extends Reading {
  /** How far its likelihood bar is filled (0–1): the best reading's is full. */
  bar: number;
}

/** A word of a chosen reading. */
export interface Word {
  /** `chunk.word` within the passage. */
  id: string;
  chunk: number;
  index: number;
  part: Part;
  /** What it is here: the reader's choice, else the AI's, else the grammar's likeliest. */
  analysis?: PadaInfo;
  /** Its meaning here, when the AI has read this split. */
  gloss?: string;
  /** The AI picked this analysis. */
  byAi: boolean;
}

/** A written chunk with its readings, one of them chosen. */
export interface ChunkView {
  chunk: string;
  /** Likeliest first; with an AI reading, that one leads. */
  readings: ReadingView[];
  /** The reading shown. */
  selected: number;
  /** The AI's reading; undefined before it has read the chunk. */
  aiIndex?: number;
  words: Word[];
}

const sameWords = (r: Reading, words: { text: string }[] | { word: string }[]) =>
  r.parts.length === words.length &&
  r.parts.every((p, i) => {
    const w = words[i]!;
    return p.text === ('text' in w ? w.text : w.word);
  });

/** The AI's words as a reading of the chunk: one of the candidates, or a split of its own. */
function aiReading(chunk: ChedaChunk, ai: AiChunk): Reading {
  const known = chunk.readings.find((r) => sameWords(r, ai.words));
  const seen = new Map(chunk.readings.flatMap((r) => r.parts).map((p) => [p.text, p]));
  const parts =
    ai.parts ??
    known?.parts ??
    ai.words.map(
      (w): Part =>
        seen.get(w.word) ?? { text: w.word, analyses: [], dictionary: false, known: false }
    );
  return known
    ? { ...known, parts }
    : { parts, cheda: false, likelihood: 1, label: parts.map((p) => p.text).join(' + ') };
}

/** Candidates in order, the AI's first, with their bars. */
function rank(chunk: ChedaChunk, ai: AiChunk | null | undefined): ReadingView[] {
  const first = ai ? aiReading(chunk, ai) : null;
  const rest = first ? chunk.readings.filter((r) => r.label !== first.label) : chunk.readings;
  const best = Math.max(...rest.map((r) => r.likelihood), 0.001);
  // Beside a reading of the whole text, the grammar's own ranking says little.
  const scale = first ? 0.45 : 1;
  const views = rest.map((r) => ({ ...r, bar: (r.likelihood / best) * scale }));
  return first ? [{ ...first, bar: 1 }, ...views] : views;
}

export const choiceKey = (passage: string, chunk: number, word?: number) =>
  word === undefined ? `${passage}.${chunk}` : `${passage}.${chunk}.${word}`;

function wordOf(part: Part, at: [number, number], ai: AiWord | undefined, choice?: string): Word {
  const [chunk, index] = at;
  const find = (key?: string | null) =>
    key ? part.analyses.find((a) => a.key === key) : undefined;
  const mine = find(choice);
  const aiPick = find(ai?.analysis_key);
  return {
    id: `${chunk}.${index}`,
    chunk,
    index,
    part,
    analysis: mine ?? aiPick ?? part.analyses[0],
    gloss: ai?.gloss || undefined,
    byAi: !!aiPick && (!mine || mine === aiPick)
  };
}

/** One chunk as shown. `passage` is the key its choices are kept under. */
export function viewChunk(
  chunk: ChedaChunk,
  index: number,
  ai: AiChunk | null | undefined,
  passage: string,
  choices: Choices
): ChunkView {
  const readings = rank(chunk, ai);
  const label = choices[choiceKey(passage, index)];
  const selected = Math.max(0, label ? readings.findIndex((r) => r.label === label) : 0);
  const onAi = !!ai && selected === 0;
  return {
    chunk: chunk.chunk,
    readings,
    selected,
    aiIndex: ai ? 0 : undefined,
    words: (readings[selected]?.parts ?? []).map((p, k) =>
      wordOf(p, [index, k], onAi ? ai.words[k] : undefined, choices[choiceKey(passage, index, k)])
    )
  };
}

/** A word of the prose order: one of the text's, or one supplied in thought. */
export type ProseWord = { word: Word } | { supplied: string };

/**
 * The words in prose order. Words of a chunk the reader split otherwise stand where the first word
 * of the AI's split stood; what the AI left out comes last. Null without a prose order.
 */
export function proseOrder(
  chunks: ChunkView[],
  anvaya: AnvayaWord[] | undefined
): ProseWord[] | null {
  if (!anvaya?.length) return null;
  const out: ProseWord[] = [];
  const used = new Set<string>();
  const place = (w: Word | undefined) => {
    if (!w || used.has(w.id)) return;
    used.add(w.id);
    out.push({ word: w });
  };
  for (const a of anvaya) {
    if (!a.at) {
      // A word it only spelled otherwise is in the text; it comes with the rest below.
      if (a.supplied) out.push({ supplied: a.text });
      continue;
    }
    const chunk = chunks[a.at[0]!];
    if (!chunk) continue;
    if (chunk.selected === chunk.aiIndex) place(chunk.words[a.at[1]!]);
    else chunk.words.forEach(place);
  }
  chunks.flatMap((c) => c.words).forEach(place);
  return out;
}

/* ───────────────────────────── What agrees with what ───────────────────────────── */

export type Relation = 'agrees' | 'verb' | 'subject';

/** The person a pronoun makes its verb take; any other nominative takes the third. */
const PERSON_OF: Record<string, string> = { अस्मद्: 'uttama', युष्मद्: 'madhyama' };

/** A nominative word that a finite verb agrees with (its doer; in the passive, what is done). */
function governs(noun: PadaInfo, verb: PadaInfo): boolean {
  return (
    noun.kind === 'subanta' &&
    verb.kind === 'tinanta' &&
    verb.prayoga !== 'bhave' &&
    noun.vibhakti === 'prathama' &&
    noun.vacana === verb.vacana &&
    (PERSON_OF[noun.lemma] ?? 'prathama') === verb.purusha
  );
}

/** The words of a passage that go with `of` by their grammar alone: nouns in the same gender, case
 * and number; the verb of a subject and the subject of a verb. */
export function related(words: Word[], of: Word[]): Map<string, Relation> {
  const out = new Map<string, Relation>();
  const own = new Set(of.map((w) => w.id));
  for (const w of words) {
    const b = w.analysis;
    if (!b || own.has(w.id)) continue;
    for (const { analysis: a } of of) {
      if (!a) continue;
      if (governs(a, b)) out.set(w.id, 'verb');
      else if (governs(b, a)) out.set(w.id, 'subject');
      else if (
        a.kind === 'subanta' &&
        b.kind === 'subanta' &&
        a.linga === b.linga &&
        a.vibhakti === b.vibhakti &&
        a.vacana === b.vacana
      )
        out.set(w.id, 'agrees');
    }
  }
  return out;
}
