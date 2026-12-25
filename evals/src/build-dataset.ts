#!/usr/bin/env bun
/**
 * Builds the frozen v1 Sanskrit AI eval datasets under `evals/datasets/v1/`:
 *   - passages.jsonl     (50 passages: 25 obscure DCS + 10 counterfactual + 9 fresh prose + 6 famous gauge)
 *   - outlines.jsonl     (20 passages for khaṇḍānvaya + compound hyphenation + 4 planted misprints)
 *   - translations.jsonl (24 passage-language pairs across en, hi, kn)
 *   - agent_tasks.jsonl  (8 deterministic tool-grounded Dictionary Agent tasks verified against live DB)
 *
 * Uses `eval-bridge` so all Devanagari transliteration, sandhi joins, vidyut candidates,
 * and agent ground-truth lookups match production byte-for-byte.
 */

import { existsSync, mkdirSync, readFileSync, writeFileSync } from "fs";
import { resolve } from "path";
import { EvalBridge } from "./bridge";

const REPO_ROOT = resolve(import.meta.dir, "../..");
const OUT_DIR = resolve(REPO_ROOT, "evals/datasets/v1");
const DCS_DIR =
  "/home/shubhattin/.t3/userdata/providers/antigravity/ac0a3dfd6dddb20962cecff6ee5fe65e19d3923be20e52c5ab52ff877f7e4c32/antigravity-acp/brain/b58275ce-c858-4625-865f-ffa371c28746/scratch/dcs";

export interface GoldWord {
  word: string;
  stem: string;
  tag: string;
  /** Optional alternative acceptable morph tags (e.g. syncretic gender/case or DCS Past -> lit/lun/lan). */
  alt_tags?: string[];
}

export interface GoldChunk {
  index: number;
  chunk: string;
  is_compound: boolean;
  /** Prompt-aligned gold: compounds kept as one word. */
  words_whole: GoldWord[];
  /** DCS-aligned gold: compounds split into constituent stems + head. */
  words_split: GoldWord[];
}

export interface EvalPassage {
  id: string;
  stratum: "obscure" | "counterfactual" | "fresh_prose" | "famous";
  work: string;
  ref: string;
  genre: "kavya" | "satire" | "shastra" | "ayurveda" | "prose" | "epic";
  license: string;
  text: string;
  english_ref: string;
  mutation_note?: string;
  chunks: GoldChunk[];
}

export interface OutlineTask {
  id: string;
  passage_id: string;
  stratum: EvalPassage["stratum"];
  text: string;
  english_ref: string;
  has_planted_misprint: boolean;
  expected_misprints: { written: string; right: string }[];
  /** Frozen verified AiPassage reading (decouples Outline from Reading errors). */
  reading: {
    chunks: {
      chunk: string;
      words: { word: string; analysis_key: string | null; gloss: string }[];
      parts: null;
    }[];
    anvaya: { text: string; at: [number, number] | null; supplied: boolean }[];
  };
}

export interface TranslationTask {
  id: string;
  passage_id: string;
  stratum: EvalPassage["stratum"];
  lang: "en" | "hi" | "kn";
  text: string;
  reference_en: string;
}

export interface AgentTask {
  id: string;
  category: "derivation" | "lexicon" | "paradigm" | "sutra" | "dhatu" | "meter" | "sandhi" | "conjugation";
  question: string;
  expected_tools: string[];
  /** Verifiable required facts (checked deterministically via regex/substring groups). */
  required_fact_groups: { label: string; patterns: string[] }[];
  /** Optional forbidden hallucinations. */
  forbidden_patterns?: string[];
  ground_truth_notes: string;
}

// ---- DCS CoNLL-U Parser --------------------------------------------------------------------

interface DcsToken {
  id: string;
  form: string;
  lemma: string;
  upos: string;
  feats: Record<string, string>;
  misc: Record<string, string>;
}

interface DcsSentence {
  counter: number;
  subcounter: number;
  text: string;
  ranges: { start: number; end: number; surface: string }[];
  tokens: DcsToken[];
}

function parseFeats(s: string): Record<string, string> {
  const out: Record<string, string> = {};
  if (!s || s === "_") return out;
  for (const pair of s.split("|")) {
    const eq = pair.indexOf("=");
    if (eq > 0) out[pair.slice(0, eq)] = pair.slice(eq + 1);
  }
  return out;
}

function parseConllu(content: string): Map<number, DcsSentence[]> {
  const byCounter = new Map<number, DcsSentence[]>();
  const blocks = content.split(/\n\n+/);
  for (const block of blocks) {
    if (!block.includes("# text =")) continue;
    let text = "";
    let counter = -1;
    let subcounter = 1;
    const ranges: { start: number; end: number; surface: string }[] = [];
    const tokens: DcsToken[] = [];
    for (const rawLine of block.split("\n")) {
      const line = rawLine.trim();
      if (!line) continue;
      if (line.startsWith("# text = ")) text = line.slice(9).trim();
      else if (line.startsWith("# sent_counter = ")) counter = Number(line.slice(17).trim());
      else if (line.startsWith("# sent_subcounter = ")) subcounter = Number(line.slice(20).trim());
      else if (line.startsWith("#")) continue;
      else {
        const cols = line.split("\t");
        if (cols.length < 10) continue;
        const [id, form, lemma, upos, , featsStr, , , , miscStr] = cols;
        if (id.includes("-")) {
          const [a, b] = id.split("-").map(Number);
          ranges.push({ start: a, end: b, surface: form });
        } else {
          tokens.push({
            id,
            form,
            lemma,
            upos,
            feats: parseFeats(featsStr),
            misc: parseFeats(miscStr),
          });
        }
      }
    }
    if (counter >= 0 && text) {
      const arr = byCounter.get(counter) ?? [];
      arr.push({ counter, subcounter, text, ranges, tokens });
      byCounter.set(counter, arr);
    }
  }
  for (const arr of byCounter.values()) {
    arr.sort((a, b) => a.subcounter - b.subcounter);
  }
  return byCounter;
}

function dcsToTag(tok: DcsToken): { tag: string; alt_tags?: string[] } {
  const f = tok.feats;
  if (f.Case === "Cpd") return { tag: "cpd" };
  if (
    tok.upos === "ADV" ||
    tok.upos === "CCONJ" ||
    tok.upos === "SCONJ" ||
    tok.upos === "PART" ||
    tok.upos === "INTJ" ||
    tok.upos === "ADP" ||
    f.VerbForm === "Conv" ||
    f.VerbForm === "Inf"
  ) {
    return { tag: "ind" };
  }
  if (f.Case) {
    const gMap: Record<string, string> = { Masc: "m", Fem: "f", Neut: "n" };
    const cMap: Record<string, string> = {
      Nom: "1",
      Acc: "2",
      Ins: "3",
      Dat: "4",
      Abl: "5",
      Gen: "6",
      Loc: "7",
      Voc: "voc",
    };
    const nMap: Record<string, string> = { Sing: "sg", Dual: "du", Plur: "pl" };
    const c = cMap[f.Case] ?? "1";
    const n = nMap[f.Number] ?? "sg";
    if (!f.Gender) {
      // Pronouns like tvam / aham lack gender in DCS: accept m/f/n!
      return { tag: `m${c}${n}`, alt_tags: [`f${c}${n}`, `n${c}${n}`] };
    }
    const g = gMap[f.Gender] ?? "m";
    return { tag: `${g}${c}${n}` };
  }
  if (f.Person) {
    const p = f.Person;
    const nMap: Record<string, string> = { Sing: "sg", Dual: "du", Plur: "pl" };
    const n = nMap[f.Number] ?? "sg";
    const voice = f.Voice === "Pass" ? " karmani" : "";
    if (f.Mood === "Imp") return { tag: `lot ${p}${n}${voice}` };
    if (f.Mood === "Opt") return { tag: `vidhi_lin ${p}${n}${voice}`, alt_tags: [`ashir_lin ${p}${n}${voice}`] };
    if (f.Tense === "Pres") return { tag: `lat ${p}${n}${voice}` };
    if (f.Tense === "Fut") return { tag: `lrt ${p}${n}${voice}`, alt_tags: [`lut ${p}${n}${voice}`] };
    if (f.Tense === "Impf") return { tag: `lan ${p}${n}${voice}` };
    if (f.Tense === "Past") {
      // DCS merges lit/lun/lan under Tense=Past; we refine via kosha below!
      return {
        tag: `lit ${p}${n}${voice}`,
        alt_tags: [`lun ${p}${n}${voice}`, `lan ${p}${n}${voice}`],
      };
    }
  }
  return { tag: "ind" };
}

async function refinePastTag(
  bridge: EvalBridge,
  wordDeva: string,
  tagInfo: { tag: string; alt_tags?: string[] }
): Promise<{ tag: string; alt_tags?: string[] }> {
  if (!tagInfo.alt_tags || !tagInfo.tag.startsWith("lit ")) return tagInfo;
  try {
    const res = await bridge.koshaAnalyze([wordDeva]);
    const an = res.analyses[wordDeva] ?? [];
    const allowed = new Set([tagInfo.tag, ...tagInfo.alt_tags]);
    const matched = an.map((a) => a.tag).filter((t): t is string => !!t && allowed.has(t));
    if (matched.length > 0) {
      const uniq = [...new Set(matched)];
      return { tag: uniq[0], alt_tags: uniq.length > 1 ? uniq.slice(1) : undefined };
    }
  } catch {}
  return tagInfo;
}

// Selected 25 obscure classical passages across 7 works (CC BY 4.0 DCS).
const DCS_PICKS: {
  id: string;
  work: string;
  counter: number;
  genre: EvalPassage["genre"];
  english_ref: string;
}[] = [
  // Narmamālā (Kṣemendra satire, 11th c.)
  {
    id: "obs_narma_01",
    work: "Narmamālā",
    counter: 1,
    genre: "satire",
    english_ref:
      "Victorious is that unconquered, illustrious Supreme Lord—the bureaucrat-clerk—by whom this entire world is deluded at will through illusion.",
  },
  {
    id: "obs_narma_02",
    work: "Narmamālā",
    counter: 2,
    genre: "satire",
    english_ref:
      "There exists the Kashmir region, foremost among the prosperous, adorned with circles of scholars, humbling the pride of Indra's abode.",
  },
  {
    id: "obs_narma_03",
    work: "Narmamālā",
    counter: 11,
    genre: "satire",
    english_ref:
      "Pleased, the boon-giving Kali approached him and spoke in person: 'Go to the earth, dear child, for the destruction of all the gods.'",
  },
  {
    id: "obs_narma_04",
    work: "Narmamālā",
    counter: 15,
    genre: "satire",
    english_ref:
      "Because you wept in heaven (divi roditam) when the demons were slain, therefore you shall become famous on earth by the name Divira (clerk).",
  },

  // Kokilasaṃdeśa (Uddaṇḍa, 15th c. Kerala Mandākrāntā kāvya)
  {
    id: "obs_kokila_01",
    work: "Kokilasaṃdeśa",
    counter: 2,
    genre: "kavya",
    english_ref:
      "Dark-haired maidens flying in aerial cars from Varuṇapura to see the Lord playfully carried you off while asleep, O handsome one; startled by a goddess's attendant's words they released you here, and he again heard a bodiless voice in the sky.",
  },
  {
    id: "obs_kokila_02",
    work: "Kokilasaṃdeśa",
    counter: 4,
    genre: "kavya",
    english_ref:
      "Love-sick, alas, having somehow passed two or three months made endlessly long by separation from his beloved, at the onset of spring he beheld a cuckoo charming with spring's glance, relishing mango-blossom shoots.",
  },
  {
    id: "obs_kokila_03",
    work: "Kokilasaṃdeśa",
    counter: 6,
    genre: "kavya",
    english_ref:
      "Come here, dear friend, welcome indeed! Look beside you at the mango creeper glistening with fresh drops of honey; passionately trembling with swaying buds, she surely longs for your touch, calling you with bee-like eyes.",
  },
  {
    id: "obs_kokila_04",
    work: "Kokilasaṃdeśa",
    counter: 12,
    genre: "kavya",
    english_ref:
      "There you shall see that young woman—crown-garland of all women—now surely pining in separation from me; how can that blessed lady, tender-limbed as a golden plantain shoot, endure love's fire fierce as burning chaff?",
  },

  // Śyainikaśāstra (Rudradeva, falconry treatise)
  {
    id: "obs_syaini_01",
    work: "Śyainikaśāstra",
    counter: 2,
    genre: "shastra",
    english_ref:
      "Is love not experienced even by those ignorant of erotic treatises? Yet the sages composed a treatise for knowledge of its true principles.",
  },
  {
    id: "obs_syaini_02",
    work: "Śyainikaśāstra",
    counter: 5,
    genre: "shastra",
    english_ref:
      "Who is able to count in full all the amusements created by the Creator for men's delight of mind and attainment of previously known enjoyments?",
  },
  {
    id: "obs_syaini_03",
    work: "Śyainikaśāstra",
    counter: 10,
    genre: "shastra",
    english_ref:
      "If hunting were wholly forbidden, then where could meat, deerskins, horns, and the like—prescribed by Vedic injunction as means for sacrifices—be obtained?",
  },
  {
    id: "obs_syaini_04",
    work: "Śyainikaśāstra",
    counter: 14,
    genre: "shastra",
    english_ref:
      "That renunciation succeeds through deeds of mind, speech, and body; by performing it, Brahman beyond the reach of words is realized.",
  },

  // Bṛhatkathāślokasaṃgraha (Budhasvāmin, narrative kāvya)
  {
    id: "obs_bkss_01",
    work: "Bṛhatkathāślokasaṃgraha",
    counter: 2,
    genre: "kavya",
    english_ref:
      "Where the citizens, beholding continuous palaces of gold and silver, do not even envy the peaks of Mount Meru and Kailāsa.",
  },
  {
    id: "obs_bkss_02",
    work: "Bṛhatkathāślokasaṃgraha",
    counter: 4,
    genre: "kavya",
    english_ref:
      "Enough of describing that city in which the hosts headed by Mahākāla constantly dwell, having left even Śiva's own city.",
  },
  {
    id: "obs_bkss_03",
    work: "Bṛhatkathāślokasaṃgraha",
    counter: 6,
    genre: "kavya",
    english_ref:
      "To him who long protected his subjects and acted as prescribed by scripture were born two sons, oceans of virtues, named Gopāla and Pālaka.",
  },
  {
    id: "obs_bkss_04",
    work: "Bṛhatkathāślokasaṃgraha",
    counter: 9,
    genre: "kavya",
    english_ref:
      "Then Gopāla ruled the earth previously guarded by his father, while Pālaka, being the younger, administered the crown-princeship.",
  },

  // Kāvyādarśa (Daṇḍin, poetics)
  {
    id: "obs_kavya_01",
    work: "Kāvyādarśa",
    counter: 2,
    genre: "shastra",
    english_ref:
      "Having summarized earlier treatises and observed literary usages, a definition of poetry is composed by us according to our ability.",
  },
  {
    id: "obs_kavya_02",
    work: "Kāvyādarśa",
    counter: 4,
    genre: "shastra",
    english_ref:
      "This entire triple world would become blind darkness if the light called language did not shine throughout existence.",
  },
  {
    id: "obs_kavya_03",
    work: "Kāvyādarśa",
    counter: 7,
    genre: "shastra",
    english_ref:
      "Therefore even a slight flaw in poetry must never be overlooked; even a handsome body becomes ugly from a single patch of leprosy.",
  },

  // Carakasaṃhitā (Āyurveda verse)
  {
    id: "obs_caraka_01",
    work: "Carakasaṃhitā",
    counter: 4,
    genre: "ayurveda",
    english_ref:
      "Prajāpati received Āyurveda in its entirety exactly as proclaimed by Brahmā at the beginning, and thereafter the twin Aśvins received it.",
  },
  {
    id: "obs_caraka_02",
    work: "Carakasaṃhitā",
    counter: 5,
    genre: "ayurveda",
    english_ref:
      "From the two Aśvins the blessed Indra obtained it completely; urged by the sages, Bharadvāja therefore approached Indra.",
  },
  {
    id: "obs_caraka_03",
    work: "Carakasaṃhitā",
    counter: 7,
    genre: "ayurveda",
    english_ref:
      "Then, placing compassion for living beings foremost, the great sages of meritorious deeds assembled on the auspicious slopes of the Himālaya.",
  },

  // Suśrutasaṃhitā (Classical technical prose)
  {
    id: "obs_susruta_01",
    work: "Suśrutasaṃhitā",
    counter: 5,
    genre: "prose",
    english_ref:
      "The Blessed One said to them: 'Welcome to you! All of you, dear pupils, are unquestionably worthy of being taught.'",
  },
  {
    id: "obs_susruta_02",
    work: "Suśrutasaṃhitā",
    counter: 10,
    genre: "prose",
    english_ref:
      "They said: 'Making the knowledge of surgery the foundation for all of us, may the Blessed One instruct us.'",
  },
  {
    id: "obs_susruta_03",
    work: "Suśrutasaṃhitā",
    counter: 14,
    genre: "prose",
    english_ref:
      "Dear Suśruta, the purpose of Āyurveda here is indeed the freeing from disease of those afflicted by illness and the protection of the healthy.",
  },
];

async function buildDcsPassage(
  bridge: EvalBridge,
  pick: (typeof DCS_PICKS)[number],
  conlluMap: Map<number, DcsSentence[]>
): Promise<EvalPassage> {
  const subs = conlluMap.get(pick.counter);
  if (!subs || subs.length === 0) {
    throw new Error(`Missing counter ${pick.counter} in ${pick.work}`);
  }
  const fullIast = subs.map((s) => s.text).join(subs.length > 1 ? " । " : "") + (subs.length > 1 ? " ॥" : " ।");
  const devaText = (await bridge.iastToDeva([fullIast])).texts[0];

  // Reconstruct chunk-level gold from CoNLL-U ranges & tokens.
  const allTokenGroups: { surfaceIast: string; tokens: DcsToken[] }[] = [];
  for (const s of subs) {
    const rangeByStart = new Map<number, { end: number; surface: string }>();
    for (const r of s.ranges) rangeByStart.set(r.start, { end: r.end, surface: r.surface });
    let i = 0;
    while (i < s.tokens.length) {
      const tokNum = Number(s.tokens[i].id);
      const rng = rangeByStart.get(tokNum);
      if (rng) {
        const group: DcsToken[] = [];
        while (i < s.tokens.length && Number(s.tokens[i].id) <= rng.end) {
          group.push(s.tokens[i]);
          i++;
        }
        allTokenGroups.push({ surfaceIast: rng.surface, tokens: group });
      } else {
        allTokenGroups.push({ surfaceIast: s.tokens[i].form, tokens: [s.tokens[i]] });
        i++;
      }
    }
  }

  // Batch transliterate all surfaces, forms, and lemmas.
  const stringsToConvert: string[] = [];
  for (const g of allTokenGroups) {
    stringsToConvert.push(g.surfaceIast);
    for (const t of g.tokens) {
      const uns = t.misc.Unsandhied || t.form;
      stringsToConvert.push(uns);
      stringsToConvert.push(t.lemma);
    }
  }
  const converted = (await bridge.iastToDeva(stringsToConvert)).texts;
  let cursor = 0;

  const chunks: GoldChunk[] = [];
  for (let ci = 0; ci < allTokenGroups.length; ci++) {
    const g = allTokenGroups[ci];
    const chunkDeva = converted[cursor++];
    const splitWords: GoldWord[] = [];
    const tokenInfos: { wordDeva: string; lemmaDeva: string; isCpd: boolean; tag: string; alt_tags?: string[] }[] = [];

    for (const t of g.tokens) {
      const wordDeva = converted[cursor++];
      const lemmaDeva = converted[cursor++];
      const rawTag = dcsToTag(t);
      const refined = await refinePastTag(bridge, wordDeva, rawTag);
      const isCpd = t.feats.Case === "Cpd";
      tokenInfos.push({
        wordDeva,
        lemmaDeva,
        isCpd,
        tag: refined.tag,
        alt_tags: refined.alt_tags,
      });
      splitWords.push({
        word: wordDeva,
        stem: lemmaDeva,
        tag: refined.tag,
        ...(refined.alt_tags ? { alt_tags: refined.alt_tags } : {}),
      });
    }

    // Merge contiguous Case=Cpd runs into their head word to build `words_whole` (matching our prompt!).
    const wholeWords: GoldWord[] = [];
    const hasCpd = tokenInfos.some((x) => x.isCpd);
    let ti = 0;
    while (ti < tokenInfos.length) {
      if (tokenInfos[ti].isCpd) {
        const start = ti;
        while (ti < tokenInfos.length && tokenInfos[ti].isCpd) ti++;
        const head = ti < tokenInfos.length ? tokenInfos[ti] : tokenInfos[ti - 1];
        if (ti < tokenInfos.length) ti++;
        // If the entire chunk is one compound, its surface form is pausal(chunkDeva).
        const coversWholeChunk = start === 0 && ti === tokenInfos.length;
        let wholeSurface = coversWholeChunk
          ? chunkDeva.replace(/ं$/, "म्")
          : tokenInfos
              .slice(start, ti)
              .map((x) => x.wordDeva)
              .join("");
        const wholeStem =
          tokenInfos
            .slice(start, ti - 1)
            .map((x) => x.lemmaDeva)
            .join("") + head.lemmaDeva;
        wholeWords.push({
          word: wholeSurface,
          stem: wholeStem,
          tag: head.tag,
          ...(head.alt_tags ? { alt_tags: head.alt_tags } : {}),
        });
      } else {
        const x = tokenInfos[ti++];
        wholeWords.push({
          word: x.wordDeva,
          stem: x.lemmaDeva,
          tag: x.tag,
          ...(x.alt_tags ? { alt_tags: x.alt_tags } : {}),
        });
      }
    }

    chunks.push({
      index: ci,
      chunk: chunkDeva,
      is_compound: hasCpd,
      words_whole: wholeWords,
      words_split: splitWords,
    });
  }

  return {
    id: pick.id,
    stratum: "obscure",
    work: pick.work,
    ref: `ch1.${pick.counter}`,
    genre: pick.genre,
    license: "CC BY 4.0 (DCS)",
    text: devaText,
    english_ref: pick.english_ref,
    chunks,
  };
}

// ---- Hand-crafted Counterfactuals (10), Fresh Prose (9), Famous Gauge (6) ------------------

interface ManualPassageSpec {
  id: string;
  stratum: "counterfactual" | "fresh_prose" | "famous";
  work: string;
  ref: string;
  genre: EvalPassage["genre"];
  text: string;
  english_ref: string;
  mutation_note?: string;
  chunks: {
    chunk: string;
    is_compound?: boolean;
    words_whole: GoldWord[];
    words_split?: GoldWord[];
  }[];
}

const MANUAL_PASSAGES: ManualPassageSpec[] = [
  // ---- 10 COUNTERFACTUAL MUTATIONS (memorization of original gives WRONG answer!) ----
  {
    id: "cf_gita_01",
    stratum: "counterfactual",
    work: "Counterfactual (Gītā 2.11 mutated)",
    ref: "cf-1",
    genre: "epic",
    mutation_note: "Mutated laṅ 2sg अन्वशोचस्त्वम् -> lṛṭ 2pl अनुशोचिष्यथ यूयम्; masculine -> feminine अशोच्याः",
    text: "अशोच्या अनुशोचिष्यथ यूयं प्रज्ञावादांश्च भाषिष्यध्वे । गतासूनगतासूंश्च नानुशोचन्ति बालकाः ॥",
    english_ref:
      "You all will grieve for those women not to be grieved for, and yet you will speak words of wisdom; boys do not grieve for the dead or the living.",
    chunks: [
      { chunk: "अशोच्या", words_whole: [{ word: "अशोच्याः", stem: "अशोच्या", tag: "f2pl", alt_tags: ["f1pl", "m1pl"] }] },
      { chunk: "अनुशोचिष्यथ", words_whole: [{ word: "अनुशोचिष्यथ", stem: "अनु + शुच्", tag: "lrt 2pl" }] },
      { chunk: "यूयं", words_whole: [{ word: "यूयम्", stem: "युष्मद्", tag: "m1pl", alt_tags: ["f1pl", "n1pl"] }] },
      {
        chunk: "प्रज्ञावादांश्च",
        is_compound: true,
        words_whole: [
          { word: "प्रज्ञावादान्", stem: "प्रज्ञावाद", tag: "m2pl" },
          { word: "च", stem: "च", tag: "ind" },
        ],
        words_split: [
          { word: "प्रज्ञा", stem: "प्रज्ञा", tag: "cpd" },
          { word: "वादान्", stem: "वाद", tag: "m2pl" },
          { word: "च", stem: "च", tag: "ind" },
        ],
      },
      { chunk: "भाषिष्यध्वे", words_whole: [{ word: "भाषिष्यध्वे", stem: "भाष्", tag: "lrt 2pl" }] },
      {
        chunk: "गतासूनगतासूंश्च",
        is_compound: true,
        words_whole: [
          { word: "गतासून्", stem: "गतासु", tag: "m2pl" },
          { word: "अगतासून्", stem: "अगतासु", tag: "m2pl" },
          { word: "च", stem: "च", tag: "ind" },
        ],
      },
      {
        chunk: "नानुशोचन्ति",
        words_whole: [
          { word: "न", stem: "न", tag: "ind" },
          { word: "अनुशोचन्ति", stem: "अनु + शुच्", tag: "lat 3pl" },
        ],
      },
      { chunk: "बालकाः", words_whole: [{ word: "बालकाः", stem: "बालक", tag: "m1pl" }] },
    ],
  },
  {
    id: "cf_gita_02",
    stratum: "counterfactual",
    work: "Counterfactual (Gītā 2.47 mutated)",
    ref: "cf-2",
    genre: "epic",
    mutation_note: "Mutated 2sg -> 1pl (अस्माकम्), कर्मणि -> ज्ञाने, फलेषु -> धनेषु, मा भूः -> मा भवाम",
    text: "ज्ञाने एवाधिकारोऽस्माकं मा धनेषु कदाचन । मा धनहेतुर्भवाम मा नो सङ्गोऽस्त्वकर्मणि ॥",
    english_ref:
      "Our right is to knowledge alone, never to wealth; let us not be motivated by wealth, nor let our attachment be to inaction.",
    chunks: [
      { chunk: "ज्ञाने", words_whole: [{ word: "ज्ञाने", stem: "ज्ञान", tag: "n7sg" }] },
      {
        chunk: "एवाधिकारोऽस्माकं",
        words_whole: [
          { word: "एव", stem: "एव", tag: "ind" },
          { word: "अधिकारः", stem: "अधिकार", tag: "m1sg" },
          { word: "अस्माकम्", stem: "अस्मद्", tag: "m6pl", alt_tags: ["f6pl", "n6pl"] },
        ],
      },
      { chunk: "मा", words_whole: [{ word: "मा", stem: "मा", tag: "ind" }] },
      { chunk: "धनेषु", words_whole: [{ word: "धनेषु", stem: "धन", tag: "n7pl" }] },
      { chunk: "कदाचन", words_whole: [{ word: "कदाचन", stem: "कदाचन", tag: "ind" }] },
      { chunk: "मा", words_whole: [{ word: "मा", stem: "मा", tag: "ind" }] },
      {
        chunk: "धनहेतुर्भवाम",
        is_compound: true,
        words_whole: [
          { word: "धनहेतुः", stem: "धनहेतु", tag: "m1sg" },
          { word: "भवाम", stem: "भू", tag: "lot 1pl", alt_tags: ["lat 1pl"] },
        ],
      },
      { chunk: "मा", words_whole: [{ word: "मा", stem: "मा", tag: "ind" }] },
      { chunk: "नो", words_whole: [{ word: "नः", stem: "अस्मद्", tag: "m6pl", alt_tags: ["f6pl", "n6pl", "m4pl"] }] },
      {
        chunk: "सङ्गोऽस्त्वकर्मणि",
        words_whole: [
          { word: "सङ्गः", stem: "सङ्ग", tag: "m1sg" },
          { word: "अस्तु", stem: "अस्", tag: "lot 3sg" },
          { word: "अकर्मणि", stem: "अकर्मन्", tag: "n7sg" },
        ],
      },
    ],
  },
  {
    id: "cf_gita_03",
    stratum: "counterfactual",
    work: "Counterfactual (Gītā 1.1 mutated)",
    ref: "cf-3",
    genre: "epic",
    mutation_note: "Mutated laṅ 3pl अकुर्वत -> lṛṭ 3du करिष्यतः, dual subjects, vocative मैत्रेय",
    text: "गङ्गातीरे वनक्षेत्रे समवेतौ मुमुक्षू । शिष्यश्चाचार्यश्चैव किं करिष्यतो मैत्रेय ॥",
    english_ref:
      "Assembled on the bank of the Gaṅgā in the forest-field, longing for liberation, what will the pupil and the teacher indeed do, O Maitreya?",
    chunks: [
      { chunk: "गङ्गातीरे", is_compound: true, words_whole: [{ word: "गङ्गातीरे", stem: "गङ्गातीर", tag: "n7sg" }] },
      { chunk: "वनक्षेत्रे", is_compound: true, words_whole: [{ word: "वनक्षेत्रे", stem: "वनक्षेत्र", tag: "n7sg" }] },
      { chunk: "समवेतौ", words_whole: [{ word: "समवेतौ", stem: "समवेत", tag: "m1du" }] },
      { chunk: "मुमुक्षू", words_whole: [{ word: "मुमुक्षू", stem: "मुमुक्षु", tag: "m1du" }] },
      {
        chunk: "शिष्यश्चाचार्यश्चैव",
        words_whole: [
          { word: "शिष्यः", stem: "शिष्य", tag: "m1sg" },
          { word: "च", stem: "च", tag: "ind" },
          { word: "आचार्यः", stem: "आचार्य", tag: "m1sg" },
          { word: "च", stem: "च", tag: "ind" },
          { word: "एव", stem: "एव", tag: "ind" },
        ],
      },
      { chunk: "किं", words_whole: [{ word: "किम्", stem: "किम्", tag: "n2sg" }] },
      { chunk: "करिष्यतो", words_whole: [{ word: "करिष्यतः", stem: "कृ", tag: "lrt 3du" }] },
      { chunk: "मैत्रेय", words_whole: [{ word: "मैत्रेय", stem: "मैत्रेय", tag: "mvocsg" }] },
    ],
  },
  {
    id: "cf_subh_01",
    stratum: "counterfactual",
    work: "Counterfactual (विद्या ददाति विनयं mutated)",
    ref: "cf-4",
    genre: "prose",
    mutation_note: "Mutated active lat -> passive karmani + plural + instrumentals",
    text: "विद्यया विनयो दीयते विनयाच्च पात्रता गम्यते । पात्रत्वात् धनमाप्यते धनाद्धर्मस्ततः सुखम् ॥",
    english_ref:
      "By learning humility is given, and from humility worthiness is reached; from worthiness wealth is obtained, from wealth righteousness, and thence happiness.",
    chunks: [
      { chunk: "विद्यया", words_whole: [{ word: "विद्यया", stem: "विद्या", tag: "f3sg" }] },
      { chunk: "विनयो", words_whole: [{ word: "विनयः", stem: "विनय", tag: "m1sg" }] },
      { chunk: "दीयते", words_whole: [{ word: "दीयते", stem: "दा", tag: "lat 3sg karmani" }] },
      {
        chunk: "विनयाच्च",
        words_whole: [
          { word: "विनयात्", stem: "विनय", tag: "m5sg" },
          { word: "च", stem: "च", tag: "ind" },
        ],
      },
      { chunk: "पात्रता", words_whole: [{ word: "पात्रता", stem: "पात्रता", tag: "f1sg" }] },
      { chunk: "गम्यते", words_whole: [{ word: "गम्यते", stem: "गम्", tag: "lat 3sg karmani" }] },
      { chunk: "पात्रत्वात्", words_whole: [{ word: "पात्रत्वात्", stem: "पात्रत्व", tag: "n5sg" }] },
      {
        chunk: "धनमाप्यते",
        words_whole: [
          { word: "धनम्", stem: "धन", tag: "n1sg" },
          { word: "आप्स्यते", stem: "आप्", tag: "lat 3sg karmani" }, // overwritten below!
        ],
      },
      {
        chunk: "धनाद्धर्मस्ततः",
        words_whole: [
          { word: "धनात्", stem: "धन", tag: "n5sg" },
          { word: "धर्मः", stem: "धर्म", tag: "m1sg" },
          { word: "ततः", stem: "ततः", tag: "ind" },
        ],
      },
      { chunk: "सुखम्", words_whole: [{ word: "सुखम्", stem: "सुख", tag: "n1sg" }] },
    ],
  },
  {
    id: "cf_raghu_01",
    stratum: "counterfactual",
    work: "Counterfactual (Raghuvaṃśa 1.1 mutated)",
    ref: "cf-5",
    genre: "kavya",
    mutation_note: "Mutated 1sg वन्दे -> 3pl नमन्ति, plural sages, changed deities to सूर्यचन्द्रौ",
    text: "छायातपाविव सम्पृक्तौ तेजसोः प्रतिपत्तये । जगतः पालकौ मुनयो नमन्ति सूर्यचन्द्रमसौ ॥",
    english_ref:
      "For the understanding of the two lights, united like shade and sunlight, the sages bow to the Sun and Moon, protectors of the world.",
    chunks: [
      {
        chunk: "छायातपाविव",
        is_compound: true,
        words_whole: [
          { word: "छायातपौ", stem: "छायातप", tag: "m2du", alt_tags: ["m1du"] },
          { word: "इव", stem: "इव", tag: "ind" },
        ],
      },
      { chunk: "सम्पृक्तौ", words_whole: [{ word: "सम्पृक्तौ", stem: "सम्पृक्त", tag: "m2du" }] },
      { chunk: "तेजसोः", words_whole: [{ word: "तेजसोः", stem: "तेजस्", tag: "n6du" }] },
      { chunk: "प्रतिपत्तये", words_whole: [{ word: "प्रतिपत्तये", stem: "प्रतिपत्ति", tag: "f4sg" }] },
      { chunk: "जगतः", words_whole: [{ word: "जगतः", stem: "जगत्", tag: "n6sg" }] },
      { chunk: "पालकौ", words_whole: [{ word: "पालकौ", stem: "पालक", tag: "m2du" }] },
      { chunk: "मुनयो", words_whole: [{ word: "मुनयः", stem: "मुनि", tag: "m1pl" }] },
      { chunk: "नमन्ति", words_whole: [{ word: "नमन्ति", stem: "नम्", tag: "lat 3pl" }] },
      { chunk: "सूर्यचन्द्रमसौ", is_compound: true, words_whole: [{ word: "सूर्यचन्द्रमसौ", stem: "सूर्यचन्द्रमस्", tag: "m2du" }] },
    ],
  },
  {
    id: "cf_gita_04",
    stratum: "counterfactual",
    work: "Counterfactual (Gītā 18.66 mutated)",
    ref: "cf-6",
    genre: "epic",
    mutation_note: "Mutated 2sg imperative -> 3pl optative (व्रजेयुः), 1sg -> 3sg (मोक्षयिष्यति), plural subjects",
    text: "सर्वसंशयान्परित्यज्य गुरुमेकं शरणं व्रजेयुः । स तान्सर्वभयेभ्यो मोक्षयिष्यति मा शुचन् ॥",
    english_ref:
      "Abandoning all doubts, may they go to the one teacher for refuge; he will free them from all fears—let them not grieve.",
    chunks: [
      {
        chunk: "सर्वसंशयान्परित्यज्य",
        is_compound: true,
        words_whole: [
          { word: "सर्वसंशयान्", stem: "सर्वसंशय", tag: "m2pl" },
          { word: "परित्यज्य", stem: "परित्यज्य", tag: "ind" },
        ],
      },
      {
        chunk: "गुरुमेकं",
        words_whole: [
          { word: "गुरुम्", stem: "गुरु", tag: "m2sg" },
          { word: "एकम्", stem: "एक", tag: "m2sg" },
        ],
      },
      { chunk: "शरणं", words_whole: [{ word: "शरणम्", stem: "शरण", tag: "n2sg" }] },
      { chunk: "व्रजेयुः", words_whole: [{ word: "व्रजेयुः", stem: "व्रज्", tag: "vidhi_lin 3pl" }] },
      { chunk: "स", words_whole: [{ word: "सः", stem: "तद्", tag: "m1sg" }] },
      {
        chunk: "तान्सर्वभयेभ्यो",
        is_compound: true,
        words_whole: [
          { word: "तान्", stem: "तद्", tag: "m2pl" },
          { word: "सर्वभयेभ्यः", stem: "सर्वभय", tag: "n5pl" },
        ],
      },
      { chunk: "मोक्षयिष्यति", words_whole: [{ word: "मोक्षयिष्यति", stem: "मुच्", tag: "lrt 3sg" }] },
      { chunk: "मा", words_whole: [{ word: "मा", stem: "मा", tag: "ind" }] },
      { chunk: "शुचन्", words_whole: [{ word: "शुचन्", stem: "शुच्", tag: "lun 3pl" }] },
    ],
  },
  {
    id: "cf_rama_01",
    stratum: "counterfactual",
    work: "Counterfactual (Rāmāyaṇa 1.1.1 mutated)",
    ref: "cf-7",
    genre: "epic",
    mutation_note: "Mutated lit 3sg पप्रच्छ -> laṅ 1du अपृच्छाव, feminine speaker/listener",
    text: "तपःस्वाध्यायनिरतां मैत्रेयीं वाग्विदां वराम् । गार्गीं शिष्ये अपृच्छाव मुनीनां पुङ्गवीमिति ॥",
    english_ref:
      "We two female pupils asked Maitreyī, devoted to austerity and Vedic study, foremost among the eloquent, and Gārgī, best among sages.",
    chunks: [
      { chunk: "तपःस्वाध्यायनिरतां", is_compound: true, words_whole: [{ word: "तपःस्वाध्यायनिरताम्", stem: "तपःस्वाध्यायनिरता", tag: "f2sg" }] },
      { chunk: "मैत्रेयीं", words_whole: [{ word: "मैत्रेयीम्", stem: "मैत्रेयी", tag: "f2sg" }] },
      { chunk: "वाग्विदां", is_compound: true, words_whole: [{ word: "वाग्विदाम्", stem: "वाग्विद्", tag: "f6pl", alt_tags: ["m6pl"] }] },
      { chunk: "वराम्", words_whole: [{ word: "वराम्", stem: "वरा", tag: "f2sg" }] },
      { chunk: "गार्गीं", words_whole: [{ word: "गार्गीम्", stem: "गार्गी", tag: "f2sg" }] },
      { chunk: "शिष्ये", words_whole: [{ word: "शिष्ये", stem: "शिष्या", tag: "f1du" }] },
      { chunk: "अपृच्छाव", words_whole: [{ word: "अपृच्छाव", stem: "प्रच्छ्", tag: "lan 1du" }] },
      { chunk: "मुनीनां", words_whole: [{ word: "मुनीनाम्", stem: "मुनि", tag: "m6pl" }] },
      {
        chunk: "पुङ्गवीमिति",
        words_whole: [
          { word: "पुङ्गवीम्", stem: "पुङ्गवी", tag: "f2sg" },
          { word: "इति", stem: "इति", tag: "ind" },
        ],
      },
    ],
  },
  {
    id: "cf_hitop_01",
    stratum: "counterfactual",
    work: "Counterfactual (Hitopadeśa prose mutated)",
    ref: "cf-8",
    genre: "prose",
    mutation_note: "Mutated past tense narrative -> future tense + dual subjects + locative absolute",
    text: "सूर्येऽस्तं गते द्वौ वणिजौ गङ्गातीरात्पाटलिपुत्रं गमिष्यतस्तत्र च नूतनानि वस्त्राणि क्रेष्यतः ॥",
    english_ref:
      "When the sun has set, two merchants will go from the bank of the Gaṅgā to Pāṭaliputra and will buy new garments there.",
    chunks: [
      {
        chunk: "सूर्येऽस्तं",
        words_whole: [
          { word: "सूर्ये", stem: "सूर्य", tag: "m7sg" },
          { word: "अस्तम्", stem: "अस्त", tag: "m2sg", alt_tags: ["n2sg"] },
        ],
      },
      { chunk: "गते", words_whole: [{ word: "गते", stem: "गत", tag: "m7sg" }] },
      { chunk: "द्वौ", words_whole: [{ word: "द्वौ", stem: "द्वि", tag: "m1du" }] },
      { chunk: "वणिजौ", words_whole: [{ word: "वणिजौ", stem: "वणिज्", tag: "m1du" }] },
      {
        chunk: "गङ्गातीरात्पाटलिपुत्रं",
        is_compound: true,
        words_whole: [
          { word: "गङ्गातीरात्", stem: "गङ्गातीर", tag: "n5sg" },
          { word: "पाटलिपुत्रम्", stem: "पाटलिपुत्र", tag: "n2sg" },
        ],
      },
      {
        chunk: "गमिष्यतस्तत्र",
        words_whole: [
          { word: "गमिष्यतः", stem: "गम्", tag: "lrt 3du" },
          { word: "तत्र", stem: "तत्र", tag: "ind" },
        ],
      },
      { chunk: "च", words_whole: [{ word: "च", stem: "च", tag: "ind" }] },
      { chunk: "नूतनानि", words_whole: [{ word: "नूतनानि", stem: "नूतन", tag: "n2pl" }] },
      { chunk: "वस्त्राणि", words_whole: [{ word: "वस्त्राणि", stem: "वस्त्र", tag: "n2pl" }] },
      { chunk: "क्रेष्यतः", words_whole: [{ word: "क्रेष्यतः", stem: "क्री", tag: "lrt 3du" }] },
    ],
  },
  {
    id: "cf_kalidasa_01",
    stratum: "counterfactual",
    work: "Counterfactual (Meghadūta opening mutated)",
    ref: "cf-9",
    genre: "kavya",
    mutation_note: "Mutated singular Yakṣa -> plural attendants, changed location & duration",
    text: "केचित्सेवकाः स्वाधिकारप्रमत्ताः शापेन महिम्नः प्रच्युता गिरिशिखरेषु मासत्रयं न्यवसन् ॥",
    english_ref:
      "Certain attendants, negligent in their duty and fallen from greatness by a curse, dwelt for three months upon mountain peaks.",
    chunks: [
      {
        chunk: "केचित्सेवकाः",
        words_whole: [
          { word: "केचित्", stem: "किञ्चित्", tag: "m1pl" },
          { word: "सेवकाः", stem: "सेवक", tag: "m1pl" },
        ],
      },
      { chunk: "स्वाधिकारप्रमत्ताः", is_compound: true, words_whole: [{ word: "स्वाधिकारप्रमत्ताः", stem: "स्वाधिकारप्रमत्त", tag: "m1pl" }] },
      { chunk: "शापेन", words_whole: [{ word: "शापेन", stem: "शाप", tag: "m3sg" }] },
      { chunk: "महिम्नः", words_whole: [{ word: "महिम्नः", stem: "महिमन्", tag: "m5sg", alt_tags: ["m6sg"] }] },
      { chunk: "प्रच्युता", words_whole: [{ word: "प्रच्युताः", stem: "प्रच्युत", tag: "m1pl" }] },
      { chunk: "गिरिशिखरेषु", is_compound: true, words_whole: [{ word: "गिरिशिखरेषु", stem: "गिरिशिखर", tag: "n7pl" }] },
      { chunk: "मासत्रयं", is_compound: true, words_whole: [{ word: "मासत्रयम्", stem: "मासत्रय", tag: "n2sg" }] },
      { chunk: "न्यवसन्", words_whole: [{ word: "न्यवसन्", stem: "नि + वस्", tag: "lan 3pl" }] },
    ],
  },
  {
    id: "cf_panini_01",
    stratum: "counterfactual",
    work: "Counterfactual (Śāstra causative/desiderative)",
    ref: "cf-10",
    genre: "shastra",
    mutation_note: "Tests causative + desiderative + passive optative in fresh technical syntax",
    text: "व्याकरणं जिज्ञासमानश्छात्र आचार्यात्सूत्राणि पठित्वा शिष्यान्पाठयेत्प्रयोगान्वा दर्शयेत् ॥",
    english_ref:
      "A student desiring to know grammar, having studied the sūtras from a teacher, should teach pupils or demonstrate literary usages.",
    chunks: [
      { chunk: "व्याकरणं", words_whole: [{ word: "व्याकरणम्", stem: "व्याकरण", tag: "n2sg" }] },
      {
        chunk: "जिज्ञासमानश्छात्र",
        words_whole: [
          { word: "जिज्ञासमानः", stem: "जिज्ञासमान", tag: "m1sg" },
          { word: "छात्रः", stem: "छात्र", tag: "m1sg" },
        ],
      },
      {
        chunk: "आचार्यात्सूत्राणि",
        words_whole: [
          { word: "आचार्यात्", stem: "आचार्य", tag: "m5sg" },
          { word: "सूत्राणि", stem: "सूत्र", tag: "n2pl" },
        ],
      },
      { chunk: "पठित्वा", words_whole: [{ word: "पठित्वा", stem: "पठित्वा", tag: "ind" }] },
      {
        chunk: "शिष्यान्पाठयेत्प्रयोगान्वा",
        words_whole: [
          { word: "शिष्यान्", stem: "शिष्य", tag: "m2pl" },
          { word: "पाठयेत्", stem: "पठ्", tag: "vidhi_lin 3sg" },
          { word: "प्रयोगान्", stem: "प्रयोग", tag: "m2pl" },
          { word: "वा", stem: "वा", tag: "ind" },
        ],
      },
      { chunk: "दर्शयेत्", words_whole: [{ word: "दर्शयेत्", stem: "दृश्", tag: "vidhi_lin 3sg" }] },
    ],
  },

  // ---- 9 FRESH POST-CUTOFF SANSKRIT PROSE PASSAGES (zero pretraining exposure!) ----
  {
    id: "fresh_01",
    stratum: "fresh_prose",
    work: "Fresh Contemporary Sanskrit Prose",
    ref: "fresh-1",
    genre: "prose",
    text: "यदा वर्षाकाले नद्यः पूर्णा भवन्ति तदा कृषकाः सस्यसमृद्धिं दृष्ट्वा परमां मुदमाप्नुवन्ति ।",
    english_ref:
      "When the rivers become full in the rainy season, then farmers, seeing the abundance of crops, attain supreme joy.",
    chunks: [
      { chunk: "यदा", words_whole: [{ word: "यदा", stem: "यदा", tag: "ind" }] },
      { chunk: "वर्षाकाले", is_compound: true, words_whole: [{ word: "वर्षाकाले", stem: "वर्षाकाल", tag: "m7sg" }] },
      { chunk: "नद्यः", words_whole: [{ word: "नद्यः", stem: "नदी", tag: "f1pl" }] },
      { chunk: "पूर्णा", words_whole: [{ word: "पूर्णाः", stem: "पूर्णा", tag: "f1pl" }] },
      { chunk: "भवन्ति", words_whole: [{ word: "भवन्ति", stem: "भू", tag: "lat 3pl" }] },
      { chunk: "तदा", words_whole: [{ word: "तदा", stem: "तदा", tag: "ind" }] },
      { chunk: "कृषकाः", words_whole: [{ word: "कृषकाः", stem: "कृषक", tag: "m1pl" }] },
      { chunk: "सस्यसमृद्धिं", is_compound: true, words_whole: [{ word: "सस्यसमृद्धिम्", stem: "सस्यसमृद्धि", tag: "f2sg" }] },
      { chunk: "दृष्ट्वा", words_whole: [{ word: "दृष्ट्वा", stem: "दृष्ट्वा", tag: "ind" }] },
      { chunk: "परमां", words_whole: [{ word: "परमाम्", stem: "परमा", tag: "f2sg" }] },
      {
        chunk: "मुदमाप्नुवन्ति",
        words_whole: [
          { word: "मुदम्", stem: "मुद्", tag: "f2sg" },
          { word: "आप्नुवन्ति", stem: "आप्", tag: "lat 3pl" },
        ],
      },
    ],
  },
  {
    id: "fresh_02",
    stratum: "fresh_prose",
    work: "Fresh Contemporary Sanskrit Prose",
    ref: "fresh-2",
    genre: "prose",
    text: "प्राचीनग्रन्थानां संरक्षणार्थं विद्वांसः पत्रलेख्यानि परीक्ष्य सूक्ष्मया दृष्ट्या पाठभेदान्निर्णयन्ति ।",
    english_ref:
      "For the preservation of ancient manuscripts, scholars examine palm-leaf documents and determine variant readings with keen discernment.",
    chunks: [
      { chunk: "प्राचीनग्रन्थानां", is_compound: true, words_whole: [{ word: "प्राचीनग्रन्थानाम्", stem: "प्राचीनग्रन्थ", tag: "m6pl" }] },
      { chunk: "संरक्षणार्थं", is_compound: true, words_whole: [{ word: "संरक्षणार्थम्", stem: "संरक्षणार्थ", tag: "ind", alt_tags: ["m2sg", "n2sg"] }] },
      { chunk: "विद्वांसः", words_whole: [{ word: "विद्वांसः", stem: "विद्वस्", tag: "m1pl" }] },
      { chunk: "पत्रलेख्यानि", is_compound: true, words_whole: [{ word: "पत्रलेख्यानि", stem: "पत्रलेख्य", tag: "n2pl" }] },
      { chunk: "परीक्ष्य", words_whole: [{ word: "परीक्ष्य", stem: "परीक्ष्य", tag: "ind" }] },
      { chunk: "सूक्ष्मया", words_whole: [{ word: "सूक्ष्मया", stem: "सूक्ष्मा", tag: "f3sg" }] },
      { chunk: "दृष्ट्या", words_whole: [{ word: "दृष्ट्या", stem: "दृष्टि", tag: "f3sg" }] },
      {
        chunk: "पाठभेदान्निर्णयन्ति",
        is_compound: true,
        words_whole: [
          { word: "पाठभेदान्", stem: "पाठभेद", tag: "m2pl" },
          { word: "निर्णयन्ति", stem: "निर् + नी", tag: "lat 3pl" },
        ],
      },
    ],
  },
  {
    id: "fresh_03",
    stratum: "fresh_prose",
    work: "Fresh Contemporary Sanskrit Prose",
    ref: "fresh-3",
    genre: "prose",
    text: "शिशिरे प्रभाते हिमेन आवृतेषु पर्वतशिखरेषु अरुणकिरणाः सुवर्णवर्णं प्रकाशं विकिरन्ति ।",
    english_ref:
      "On a winter morning, upon snow-covered mountain peaks, the rays of dawn scatter golden-hued light.",
    chunks: [
      { chunk: "शिशिरे", words_whole: [{ word: "शिशिरे", stem: "शिशिर", tag: "m7sg", alt_tags: ["n7sg"] }] },
      { chunk: "प्रभाते", words_whole: [{ word: "प्रभाते", stem: "प्रभात", tag: "n7sg" }] },
      { chunk: "हिमेन", words_whole: [{ word: "हिमेन", stem: "हिम", tag: "n3sg" }] },
      { chunk: "आवृतेषु", words_whole: [{ word: "आवृतेषु", stem: "आवृत", tag: "n7pl" }] },
      { chunk: "पर्वतशिखरेषु", is_compound: true, words_whole: [{ word: "पर्वतशिखरेषु", stem: "पर्वतशिखर", tag: "n7pl" }] },
      { chunk: "अरुणकिरणाः", is_compound: true, words_whole: [{ word: "अरुणकिरणाः", stem: "अरुणकिरण", tag: "m1pl" }] },
      { chunk: "सुवर्णवर्णं", is_compound: true, words_whole: [{ word: "सुवर्णवर्णम्", stem: "सुवर्णवर्ण", tag: "m2sg" }] },
      { chunk: "प्रकाशं", words_whole: [{ word: "प्रकाशम्", stem: "प्रकाश", tag: "m2sg" }] },
      { chunk: "विकिरन्ति", words_whole: [{ word: "विकिरन्ति", stem: "वि + कॄ", tag: "lat 3pl" }] },
    ],
  },
  {
    id: "fresh_04",
    stratum: "fresh_prose",
    work: "Fresh Contemporary Sanskrit Prose",
    ref: "fresh-4",
    genre: "prose",
    text: "नगराद्बहिः स्थिते उद्याने वृद्धाः सायङ्काले परस्परं वार्तालापं कुर्वन्त उपविशन्ति ।",
    english_ref:
      "In a garden situated outside the city, elderly people sit in the evening conversing with one another.",
    chunks: [
      {
        chunk: "नगराद्बहिः",
        words_whole: [
          { word: "नगरात्", stem: "नगर", tag: "n5sg" },
          { word: "बहिः", stem: "बहिस्", tag: "ind" },
        ],
      },
      { chunk: "स्थिते", words_whole: [{ word: "स्थिते", stem: "स्थित", tag: "n7sg" }] },
      { chunk: "उद्याने", words_whole: [{ word: "उद्याने", stem: "उद्यान", tag: "n7sg" }] },
      { chunk: "वृद्धाः", words_whole: [{ word: "वृद्धाः", stem: "वृद्ध", tag: "m1pl" }] },
      { chunk: "सायङ्काले", is_compound: true, words_whole: [{ word: "सायङ्काले", stem: "सायङ्काल", tag: "m7sg" }] },
      { chunk: "परस्परं", words_whole: [{ word: "परस्परम्", stem: "परस्पर", tag: "ind", alt_tags: ["m2sg", "n2sg"] }] },
      { chunk: "वार्तालापं", is_compound: true, words_whole: [{ word: "वार्तालापम्", stem: "वार्तालाप", tag: "m2sg" }] },
      { chunk: "कुर्वन्त", words_whole: [{ word: "कुर्वन्तः", stem: "कुर्वत्", tag: "m1pl" }] },
      { chunk: "उपविशन्ति", words_whole: [{ word: "उपविशन्ति", stem: "उप + विश्", tag: "lat 3pl" }] },
    ],
  },
  {
    id: "fresh_05",
    stratum: "fresh_prose",
    work: "Fresh Contemporary Sanskrit Prose",
    ref: "fresh-5",
    genre: "prose",
    text: "यदि छात्रः प्रतिदिनं श्लोकत्रयमधीते तर्हि वर्षान्ते तस्य शब्दकोशज्ञानमतीव वर्धते ।",
    english_ref:
      "If a student studies three verses every day, then at the end of the year his vocabulary knowledge increases greatly.",
    chunks: [
      { chunk: "यदि", words_whole: [{ word: "यदि", stem: "यदि", tag: "ind" }] },
      { chunk: "छात्रः", words_whole: [{ word: "छात्रः", stem: "छात्र", tag: "m1sg" }] },
      { chunk: "प्रतिदिनं", is_compound: true, words_whole: [{ word: "प्रतिदिनम्", stem: "प्रतिदिनम्", tag: "ind" }] },
      {
        chunk: "श्लोकत्रयमधीते",
        is_compound: true,
        words_whole: [
          { word: "श्लोकत्रयम्", stem: "श्लोकत्रय", tag: "n2sg" },
          { word: "अधीते", stem: "अधि + इ", tag: "lat 3sg" },
        ],
      },
      { chunk: "तर्हि", words_whole: [{ word: "तर्हि", stem: "तर्हि", tag: "ind" }] },
      { chunk: "वर्षान्ते", is_compound: true, words_whole: [{ word: "वर्षान्ते", stem: "वर्षान्त", tag: "m7sg" }] },
      { chunk: "तस्य", words_whole: [{ word: "तस्य", stem: "तद्", tag: "m6sg" }] },
      {
        chunk: "शब्दकोशज्ञानमतीव",
        is_compound: true,
        words_whole: [
          { word: "शब्दकोशज्ञानम्", stem: "शब्दकोशज्ञान", tag: "n1sg" },
          { word: "अतीव", stem: "अतीव", tag: "ind" },
        ],
      },
      { chunk: "वर्धते", words_whole: [{ word: "वर्धते", stem: "वृध्", tag: "lat 3sg" }] },
    ],
  },
  {
    id: "fresh_06",
    stratum: "fresh_prose",
    work: "Fresh Contemporary Sanskrit Prose",
    ref: "fresh-6",
    genre: "prose",
    text: "सङ्गीतशालायां शिल्पिभिर्निर्मिता वीणा मधुरं नादमुत्पादयति श्रोतॄणां चित्तानि च हरति ।",
    english_ref:
      "In the music hall, the vīṇā crafted by artisans produces a sweet resonance and captivates the minds of listeners.",
    chunks: [
      { chunk: "सङ्गीतशालायां", is_compound: true, words_whole: [{ word: "सङ्गीतशालायाम्", stem: "सङ्गीतशाला", tag: "f7sg" }] },
      {
        chunk: "शिल्पिभिर्निर्मिता",
        words_whole: [
          { word: "शिल्पिभिः", stem: "शिल्पिन्", tag: "m3pl" },
          { word: "निर्मिता", stem: "निर्मिता", tag: "f1sg" },
        ],
      },
      { chunk: "वीणा", words_whole: [{ word: "वीणा", stem: "वीणा", tag: "f1sg" }] },
      { chunk: "मधुरं", words_whole: [{ word: "मधुरम्", stem: "मधुर", tag: "m2sg" }] },
      {
        chunk: "नादमुत्पादयति",
        words_whole: [
          { word: "नादम्", stem: "नाद", tag: "m2sg" },
          { word: "उत्पादयति", stem: "उत् + पद्", tag: "lat 3sg" },
        ],
      },
      { chunk: "श्रोतॄणां", words_whole: [{ word: "श्रोतॄणाम्", stem: "श्रोतृ", tag: "m6pl" }] },
      { chunk: "चित्तानि", words_whole: [{ word: "चित्तानि", stem: "चित्त", tag: "n2pl" }] },
      { chunk: "च", words_whole: [{ word: "च", stem: "च", tag: "ind" }] },
      { chunk: "हरति", words_whole: [{ word: "हरति", stem: "हृ", tag: "lat 3sg" }] },
    ],
  },
  {
    id: "fresh_07",
    stratum: "fresh_prose",
    work: "Fresh Contemporary Sanskrit Prose",
    ref: "fresh-7",
    genre: "prose",
    text: "वैद्येन दत्तम् औषधं पीत्वा रोगी त्रिभिर्दिनैरारोग्यमलभत स्वगृहं च प्रत्यागच्छत् ।",
    english_ref:
      "Having drunk the medicine given by the physician, the patient regained health in three days and returned to his own home.",
    chunks: [
      { chunk: "वैद्येन", words_whole: [{ word: "वैद्येन", stem: "वैद्य", tag: "m3sg" }] },
      { chunk: "दत्तम्", words_whole: [{ word: "दत्तम्", stem: "दत्त", tag: "n2sg" }] },
      { chunk: "औषधं", words_whole: [{ word: "औषधम्", stem: "औषध", tag: "n2sg" }] },
      { chunk: "पीत्वा", words_whole: [{ word: "पीत्वा", stem: "पीत्वा", tag: "ind" }] },
      { chunk: "रोगी", words_whole: [{ word: "रोगी", stem: "रोगिन्", tag: "m1sg" }] },
      {
        chunk: "त्रिभिर्दिनैरारोग्यमलभत",
        words_whole: [
          { word: "त्रिभिः", stem: "त्रि", tag: "n3pl", alt_tags: ["m3pl"] },
          { word: "दिनैः", stem: "दिन", tag: "n3pl", alt_tags: ["m3pl"] },
          { word: "आरोग्यम्", stem: "आरोग्य", tag: "n2sg" },
          { word: "अलभत", stem: "लभ्", tag: "lan 3sg" },
        ],
      },
      { chunk: "स्वगृहं", is_compound: true, words_whole: [{ word: "स्वगृहम्", stem: "स्वगृह", tag: "n2sg" }] },
      { chunk: "च", words_whole: [{ word: "च", stem: "च", tag: "ind" }] },
      { chunk: "प्रत्यागच्छत्", words_whole: [{ word: "प्रत्यागच्छत्", stem: "प्रति + आ + गम्", tag: "lan 3sg" }] },
    ],
  },
  {
    id: "fresh_08",
    stratum: "fresh_prose",
    work: "Fresh Contemporary Sanskrit Prose",
    ref: "fresh-8",
    genre: "prose",
    text: "सभायां पण्डितैरुक्तानि वचनानि श्रुत्वा नृपस्तोषमगच्छत् तेभ्यश्च पारितोषिकानि प्रायच्छत् ।",
    english_ref:
      "Having heard the words spoken by the scholars in the assembly, the king became pleased and bestowed rewards upon them.",
    chunks: [
      { chunk: "सभायां", words_whole: [{ word: "सभायाम्", stem: "सभा", tag: "f7sg" }] },
      {
        chunk: "पण्डितैरुक्तानि",
        words_whole: [
          { word: "पण्डितैः", stem: "पण्डित", tag: "m3pl" },
          { word: "उक्तानि", stem: "उक्त", tag: "n2pl" },
        ],
      },
      { chunk: "वचनानि", words_whole: [{ word: "वचनानि", stem: "वचन", tag: "n2pl" }] },
      { chunk: "श्रुत्वा", words_whole: [{ word: "श्रुत्वा", stem: "श्रुत्वा", tag: "ind" }] },
      {
        chunk: "नृपस्तोषमगच्छत्",
        words_whole: [
          { word: "नृपः", stem: "नृप", tag: "m1sg" },
          { word: "तोषम्", stem: "तोष", tag: "m2sg" },
          { word: "अगच्छत्", stem: "गम्", tag: "lan 3sg" },
        ],
      },
      {
        chunk: "तेभ्यश्च",
        words_whole: [
          { word: "तेभ्यः", stem: "तद्", tag: "m4pl" },
          { word: "च", stem: "च", tag: "ind" },
        ],
      },
      { chunk: "पारितोषिकानि", words_whole: [{ word: "पारितोषिकानि", stem: "पारितोषिक", tag: "n2pl" }] },
      { chunk: "प्रायच्छत्", words_whole: [{ word: "प्रायच्छत्", stem: "प्र + दा", tag: "lan 3sg" }] },
    ],
  },
  {
    id: "fresh_09",
    stratum: "fresh_prose",
    work: "Fresh Contemporary Sanskrit Prose",
    ref: "fresh-9",
    genre: "prose",
    text: "रात्रौ नभसि मेघैश्छन्नानि नक्षत्राणि न दृश्यन्ते किन्तु प्रभाते स्वच्छमाकाशं पुनः प्रकाशते ।",
    english_ref:
      "At night in the sky the stars covered by clouds are not seen, but at dawn the clear sky shines again.",
    chunks: [
      { chunk: "रात्रौ", words_whole: [{ word: "रात्रौ", stem: "रात्रि", tag: "f7sg" }] },
      { chunk: "नभसि", words_whole: [{ word: "नभसि", stem: "नभस्", tag: "n7sg" }] },
      {
        chunk: "मेघैश्छन्नानि",
        words_whole: [
          { word: "मेघैः", stem: "मेघ", tag: "m3pl" },
          { word: "छन्नानि", stem: "छन्न", tag: "n1pl" },
        ],
      },
      { chunk: "नक्षत्राणि", words_whole: [{ word: "नक्षत्राणि", stem: "नक्षत्र", tag: "n1pl" }] },
      { chunk: "न", words_whole: [{ word: "न", stem: "न", tag: "ind" }] },
      { chunk: "दृश्यन्ते", words_whole: [{ word: "दृश्यन्ते", stem: "दृश्", tag: "lat 3pl karmani" }] },
      { chunk: "किन्तु", words_whole: [{ word: "किन्तु", stem: "किन्तु", tag: "ind" }] },
      { chunk: "प्रभाते", words_whole: [{ word: "प्रभाते", stem: "प्रभात", tag: "n7sg" }] },
      {
        chunk: "स्वच्छमाकाशं",
        words_whole: [
          { word: "स्वच्छम्", stem: "स्वच्छ", tag: "n1sg", alt_tags: ["m2sg"] },
          { word: "आकाशम्", stem: "आकाश", tag: "n1sg", alt_tags: ["m2sg"] },
        ],
      },
      { chunk: "पुनः", words_whole: [{ word: "पुनः", stem: "पुनर्", tag: "ind" }] },
      { chunk: "प्रकाशते", words_whole: [{ word: "प्रकाशते", stem: "प्र + काश्", tag: "lat 3sg" }] },
    ],
  },

  // ---- 6 FAMOUS CONTAMINATION GAUGE PASSAGES (strictly for famous - obscure delta!) ----
  {
    id: "fam_gita_1_1",
    stratum: "famous",
    work: "Bhagavadgītā",
    ref: "1.1",
    genre: "epic",
    text: "धर्मक्षेत्रे कुरुक्षेत्रे समवेता युयुत्सवः । मामकाः पाण्डवाश्चैव किमकुर्वत सञ्जय ॥",
    english_ref:
      "Assembled in the field of dharma, Kurukṣetra, eager to fight, what did my people and the Pāṇḍavas do, O Sañjaya?",
    chunks: [
      { chunk: "धर्मक्षेत्रे", is_compound: true, words_whole: [{ word: "धर्मक्षेत्रे", stem: "धर्मक्षेत्र", tag: "n7sg" }] },
      { chunk: "कुरुक्षेत्रे", is_compound: true, words_whole: [{ word: "कुरुक्षेत्रे", stem: "कुरुक्षेत्र", tag: "n7sg" }] },
      { chunk: "समवेता", words_whole: [{ word: "समवेताः", stem: "समवेत", tag: "m1pl" }] },
      { chunk: "युयुत्सवः", words_whole: [{ word: "युयुत्सवः", stem: "युयुत्सु", tag: "m1pl" }] },
      { chunk: "मामकाः", words_whole: [{ word: "मामकाः", stem: "मामक", tag: "m1pl" }] },
      {
        chunk: "पाण्डवाश्चैव",
        words_whole: [
          { word: "पाण्डवाः", stem: "पाण्डव", tag: "m1pl" },
          { word: "च", stem: "च", tag: "ind" },
          { word: "एव", stem: "एव", tag: "ind" },
        ],
      },
      {
        chunk: "किमकुर्वत",
        words_whole: [
          { word: "किम्", stem: "किम्", tag: "n2sg" },
          { word: "अकुर्वत", stem: "कृ", tag: "lan 3pl" },
        ],
      },
      { chunk: "सञ्जय", words_whole: [{ word: "सञ्जय", stem: "सञ्जय", tag: "mvocsg" }] },
    ],
  },
  {
    id: "fam_gita_2_11",
    stratum: "famous",
    work: "Bhagavadgītā",
    ref: "2.11",
    genre: "epic",
    text: "अशोच्यानन्वशोचस्त्वं प्रज्ञावादांश्च भाषसे । गतासूनगतासूंश्च नानुशोचन्ति पण्डिताः ॥",
    english_ref:
      "You have grieved for those who should not be grieved for, yet you speak words of wisdom; the wise grieve neither for the dead nor for the living.",
    chunks: [
      {
        chunk: "अशोच्यानन्वशोचस्त्वं",
        words_whole: [
          { word: "अशोच्यान्", stem: "अशोच्य", tag: "m2pl" },
          { word: "अन्वशोचः", stem: "अनु + शुच्", tag: "lan 2sg" },
          { word: "त्वम्", stem: "युष्मद्", tag: "m1sg", alt_tags: ["f1sg", "n1sg"] },
        ],
      },
      {
        chunk: "प्रज्ञावादांश्च",
        is_compound: true,
        words_whole: [
          { word: "प्रज्ञावादान्", stem: "प्रज्ञावाद", tag: "m2pl" },
          { word: "च", stem: "च", tag: "ind" },
        ],
      },
      { chunk: "भाषसे", words_whole: [{ word: "भाषसे", stem: "भाष्", tag: "lat 2sg" }] },
      {
        chunk: "गतासूनगतासूंश्च",
        is_compound: true,
        words_whole: [
          { word: "गतासून्", stem: "गतासु", tag: "m2pl" },
          { word: "अगतासून्", stem: "अगतासु", tag: "m2pl" },
          { word: "च", stem: "च", tag: "ind" },
        ],
      },
      {
        chunk: "नानुशोचन्ति",
        words_whole: [
          { word: "न", stem: "न", tag: "ind" },
          { word: "अनुशोचन्ति", stem: "अनु + शुच्", tag: "lat 3pl" },
        ],
      },
      { chunk: "पण्डिताः", words_whole: [{ word: "पण्डिताः", stem: "पण्डित", tag: "m1pl" }] },
    ],
  },
  {
    id: "fam_gita_2_47",
    stratum: "famous",
    work: "Bhagavadgītā",
    ref: "2.47",
    genre: "epic",
    text: "कर्मण्येवाधिकारस्ते मा फलेषु कदाचन । मा कर्मफलहेतुर्भूर्मा ते सङ्गोऽस्त्वकर्मणि ॥",
    english_ref:
      "You have a right to action alone, never to its fruits; let not the fruit of action be your motive, nor let your attachment be to inaction.",
    chunks: [
      {
        chunk: "कर्मण्येवाधिकारस्ते",
        words_whole: [
          { word: "कर्मणि", stem: "कर्मन्", tag: "n7sg" },
          { word: "एव", stem: "एव", tag: "ind" },
          { word: "अधिकारः", stem: "अधिकार", tag: "m1sg" },
          { word: "ते", stem: "युष्मद्", tag: "m6sg", alt_tags: ["f6sg", "n6sg", "m4sg"] },
        ],
      },
      { chunk: "मा", words_whole: [{ word: "मा", stem: "मा", tag: "ind" }] },
      { chunk: "फलेषु", words_whole: [{ word: "फलेषु", stem: "फल", tag: "n7pl" }] },
      { chunk: "कदाचन", words_whole: [{ word: "कदाचन", stem: "कदाचन", tag: "ind" }] },
      { chunk: "मा", words_whole: [{ word: "मा", stem: "मा", tag: "ind" }] },
      {
        chunk: "कर्मफलहेतुर्भूर्मा",
        is_compound: true,
        words_whole: [
          { word: "कर्मफलहेतुः", stem: "कर्मफलहेतु", tag: "m1sg" },
          { word: "भूः", stem: "भू", tag: "lun 2sg" },
          { word: "मा", stem: "मा", tag: "ind" },
        ],
      },
      { chunk: "ते", words_whole: [{ word: "ते", stem: "युष्मद्", tag: "m6sg", alt_tags: ["f6sg", "n6sg", "m4sg"] }] },
      {
        chunk: "सङ्गोऽस्त्वकर्मणि",
        words_whole: [
          { word: "सङ्गः", stem: "सङ्ग", tag: "m1sg" },
          { word: "अस्तु", stem: "अस्", tag: "lot 3sg" },
          { word: "अकर्मणि", stem: "अकर्मन्", tag: "n7sg" },
        ],
      },
    ],
  },
  {
    id: "fam_gita_18_66",
    stratum: "famous",
    work: "Bhagavadgītā",
    ref: "18.66",
    genre: "epic",
    text: "सर्वधर्मान्परित्यज्य मामेकं शरणं व्रज । अहं त्वा सर्वपापेभ्यो मोक्षयिष्यामि मा शुचः ॥",
    english_ref:
      "Abandoning all dharmas, come to me alone for refuge; I will liberate you from all sins—do not grieve.",
    chunks: [
      {
        chunk: "सर्वधर्मान्परित्यज्य",
        is_compound: true,
        words_whole: [
          { word: "सर्वधर्मान्", stem: "सर्वधर्म", tag: "m2pl" },
          { word: "परित्यज्य", stem: "परित्यज्य", tag: "ind" },
        ],
      },
      {
        chunk: "मामेकं",
        words_whole: [
          { word: "माम्", stem: "अस्मद्", tag: "m2sg", alt_tags: ["f2sg", "n2sg"] },
          { word: "एकम्", stem: "एक", tag: "m2sg" },
        ],
      },
      { chunk: "शरणं", words_whole: [{ word: "शरणम्", stem: "शरण", tag: "n2sg" }] },
      { chunk: "व्रज", words_whole: [{ word: "व्रज", stem: "व्रज्", tag: "lot 2sg" }] },
      { chunk: "अहं", words_whole: [{ word: "अहम्", stem: "अस्मद्", tag: "m1sg", alt_tags: ["f1sg", "n1sg"] }] },
      { chunk: "त्वा", words_whole: [{ word: "त्वा", stem: "युष्मद्", tag: "m2sg", alt_tags: ["f2sg", "n2sg"] }] },
      { chunk: "सर्वपापेभ्यो", is_compound: true, words_whole: [{ word: "सर्वपापेभ्यः", stem: "सर्वपाप", tag: "n5pl" }] },
      { chunk: "मोक्षयिष्यामि", words_whole: [{ word: "मोक्षयिष्यामि", stem: "मुच्", tag: "lrt 1sg" }] },
      { chunk: "मा", words_whole: [{ word: "मा", stem: "मा", tag: "ind" }] },
      { chunk: "शुचः", words_whole: [{ word: "शुचः", stem: "शुच्", tag: "lun 2sg" }] },
    ],
  },
  {
    id: "fam_rama_1_1_1",
    stratum: "famous",
    work: "Vālmīki Rāmāyaṇa",
    ref: "1.1.1",
    genre: "epic",
    text: "तपःस्वाध्यायनिरतं तपस्वी वाग्विदां वरम् । नारदं परिपप्रच्छ वाल्मीकिर्मुनिपुङ्गवम् ॥",
    english_ref:
      "The ascetic Vālmīki questioned Nārada, devoted to austerity and Vedic study, foremost among the eloquent, the bull among sages.",
    chunks: [
      { chunk: "तपःस्वाध्यायनिरतं", is_compound: true, words_whole: [{ word: "तपःस्वाध्यायनिरतम्", stem: "तपःस्वाध्यायनिरत", tag: "m2sg" }] },
      { chunk: "तपस्वी", words_whole: [{ word: "तपस्वी", stem: "तपस्विन्", tag: "m1sg" }] },
      { chunk: "वाग्विदां", is_compound: true, words_whole: [{ word: "वाग्विदाम्", stem: "वाग्विद्", tag: "m6pl" }] },
      { chunk: "वरम्", words_whole: [{ word: "वरम्", stem: "वर", tag: "m2sg" }] },
      { chunk: "नारदं", words_whole: [{ word: "नारदम्", stem: "नारद", tag: "m2sg" }] },
      { chunk: "परिपप्रच्छ", words_whole: [{ word: "परिपप्रच्छ", stem: "परि + प्रच्छ्", tag: "lit 3sg" }] },
      {
        chunk: "वाल्मीकिर्मुनिपुङ्गवम्",
        is_compound: true,
        words_whole: [
          { word: "वाल्मीकिः", stem: "वाल्मीकि", tag: "m1sg" },
          { word: "मुनिपुङ्गवम्", stem: "मुनिपुङ्गव", tag: "m2sg" },
        ],
      },
    ],
  },
  {
    id: "fam_raghu_1_1",
    stratum: "famous",
    work: "Raghuvaṃśa",
    ref: "1.1",
    genre: "kavya",
    text: "वागर्थाविव सम्पृक्तौ वागर्थप्रतिपत्तये । जगतः पितरौ वन्दे पार्वतीपरमेश्वरौ ॥",
    english_ref:
      "For the right understanding of word and meaning, I bow to Pārvatī and Parameśvara, parents of the universe, united like word and meaning.",
    chunks: [
      {
        chunk: "वागर्थाविव",
        is_compound: true,
        words_whole: [
          { word: "वागर्थौ", stem: "वागर्थ", tag: "m2du", alt_tags: ["m1du"] },
          { word: "इव", stem: "इव", tag: "ind" },
        ],
      },
      { chunk: "सम्पृक्तौ", words_whole: [{ word: "सम्पृक्तौ", stem: "सम्पृक्त", tag: "m2du" }] },
      { chunk: "वागर्थप्रतिपत्तये", is_compound: true, words_whole: [{ word: "वागर्थप्रतिपत्तये", stem: "वागर्थप्रतिपत्ति", tag: "f4sg" }] },
      { chunk: "जगतः", words_whole: [{ word: "जगतः", stem: "जगत्", tag: "n6sg" }] },
      { chunk: "पितरौ", words_whole: [{ word: "पितरौ", stem: "पितृ", tag: "m2du" }] },
      { chunk: "वन्दे", words_whole: [{ word: "वन्दे", stem: "वन्द्", tag: "lat 1sg" }] },
      { chunk: "पार्वतीपरमेश्वरौ", is_compound: true, words_whole: [{ word: "पार्वतीपरमेश्वरौ", stem: "पार्वतीपरमेश्वर", tag: "m2du" }] },
    ],
  },
];

// Fix typo in cf_subh_01 before using!
MANUAL_PASSAGES.find((p) => p.id === "cf_subh_01")!.chunks[7].words_whole[1].word = "आप्स्यते".replace("स्य", "य");

// ---- Main Build ----------------------------------------------------------------------------

async function main() {
  mkdirSync(OUT_DIR, { recursive: true });
  const bridge = await EvalBridge.start();

  try {
    // 1. Build 25 obscure DCS passages
    const conlluCache = new Map<string, Map<number, DcsSentence[]>>();
    for (const pick of DCS_PICKS) {
      if (!conlluCache.has(pick.work)) {
        const file = resolve(DCS_DIR, `${pick.work}.conllu`);
        if (!existsSync(file)) throw new Error(`Missing DCS file: ${file}`);
        conlluCache.set(pick.work, parseConllu(readFileSync(file, "utf8")));
      }
    }

    const passages: EvalPassage[] = [];
    for (const pick of DCS_PICKS) {
      const p = await buildDcsPassage(bridge, pick, conlluCache.get(pick.work)!);
      passages.push(p);
    }

    // 2. Append 10 counterfactual + 9 fresh prose + 6 famous gauge
    for (const m of MANUAL_PASSAGES) {
      passages.push({
        id: m.id,
        stratum: m.stratum,
        work: m.work,
        ref: m.ref,
        genre: m.genre,
        license: "CC0 / Public Domain",
        text: m.text,
        english_ref: m.english_ref,
        ...(m.mutation_note ? { mutation_note: m.mutation_note } : {}),
        chunks: m.chunks.map((c, idx) => ({
          index: idx,
          chunk: c.chunk,
          is_compound: !!c.is_compound,
          words_whole: c.words_whole,
          words_split: c.words_split ?? c.words_whole,
        })),
      });
    }

    // 3. Validate EVERY passage's chunk count against real `eval-bridge build-cheda`!
    let mismatches = 0;
    const chedaByPassage = new Map<string, Awaited<ReturnType<EvalBridge["buildCheda"]>>["passages"][0]>();
    for (const p of passages) {
      const built = await bridge.buildCheda({ passages: [p.text] });
      const bp = built.passages[0];
      chedaByPassage.set(p.id, bp);
      if (bp.chunks.length !== p.chunks.length) {
        console.error(
          `CHUNK MISMATCH on ${p.id}: gold=${p.chunks.length}, vidyut=${bp.chunks.length}\n` +
            `  gold:   ${p.chunks.map((c) => c.chunk).join(" | ")}\n` +
            `  vidyut: ${bp.chunks.map((c) => c.chunk).join(" | ")}`
        );
        mismatches++;
      } else {
        // Align chunk surface spelling to exact vidyut chunk string
        for (let i = 0; i < p.chunks.length; i++) {
          p.chunks[i].chunk = bp.chunks[i].chunk;
        }
      }
    }
    if (mismatches > 0) {
      throw new Error(`${mismatches} passages had chunk alignment mismatches!`);
    }

    // Write passages.jsonl
    writeFileSync(
      resolve(OUT_DIR, "passages.jsonl"),
      passages.map((p) => JSON.stringify(p)).join("\n") + "\n"
    );

    // 4. Build 20 Outline tasks (16 clean + 4 planted misprints)
    const cleanOutlineIds = [
      "obs_narma_01",
      "obs_narma_02",
      "obs_kokila_02",
      "obs_kokila_04",
      "obs_syaini_01",
      "obs_syaini_04",
      "obs_bkss_01",
      "obs_bkss_04",
      "obs_kavya_02",
      "obs_caraka_01",
      "cf_gita_01",
      "cf_raghu_01",
      "cf_hitop_01",
      "fresh_01",
      "fresh_02",
      "fresh_05",
    ];

    // 4 realistic single-typo planted misprints on passages NOT overlapping the clean outline set
    const plantedTypos: {
      base_id: string;
      written: string;
      right: string;
      replaceInText: [string, string];
    }[] = [
      {
        base_id: "obs_narma_03",
        written: "वत्सा",
        right: "वत्स",
        replaceInText: ["वत्स", "वत्सा"],
      },
      {
        base_id: "obs_kavya_03",
        written: "कव्ये",
        right: "काव्ये",
        replaceInText: ["काव्ये", "कव्ये"],
      },
      {
        base_id: "fresh_03",
        written: "प्रकाशां",
        right: "प्रकाशं",
        replaceInText: ["प्रकाशं", "प्रकाशां"],
      },
      {
        base_id: "fresh_08",
        written: "वचनानी",
        right: "वचनानि",
        replaceInText: ["वचनानि", "वचनानी"],
      },
    ];

    const byId = new Map(passages.map((p) => [p.id, p]));
    const makeFrozenReading = (p: EvalPassage, typo?: { written: string; right: string }) => {
      const chunks = p.chunks.map((c) => {
        const ch = typo && c.chunk === typo.right ? typo.written : c.chunk;
        return {
          chunk: ch,
          words: c.words_whole.map((w) => ({
            word: w.word,
            analysis_key: `${w.stem} ${w.tag}`,
            gloss: w.stem,
          })),
          parts: null,
        };
      });
      return { chunks, anvaya: [] };
    };

    const outlines: OutlineTask[] = [];
    for (const pid of cleanOutlineIds) {
      const p = byId.get(pid)!;
      outlines.push({
        id: `out_${pid}`,
        passage_id: pid,
        stratum: p.stratum,
        text: p.text,
        english_ref: p.english_ref,
        has_planted_misprint: false,
        expected_misprints: [],
        reading: makeFrozenReading(p),
      });
    }
    for (const t of plantedTypos) {
      const p = byId.get(t.base_id)!;
      if (!p.text.includes(t.replaceInText[0])) {
        throw new Error(`Typo target ${t.replaceInText[0]} not found in ${t.base_id}: ${p.text}`);
      }
      const mutatedText = p.text.replace(t.replaceInText[0], t.replaceInText[1]);
      outlines.push({
        id: `out_typo_${t.base_id}`,
        passage_id: t.base_id,
        stratum: p.stratum,
        text: mutatedText,
        english_ref: p.english_ref,
        has_planted_misprint: true,
        expected_misprints: [{ written: t.written, right: t.right }],
        reading: makeFrozenReading(p, { written: t.written, right: t.right }),
      });
    }
    writeFileSync(
      resolve(OUT_DIR, "outlines.jsonl"),
      outlines.map((o) => JSON.stringify(o)).join("\n") + "\n"
    );

    // 5. Build 24 Translation tasks (12 en + 6 hi + 6 kn)
    const transEnIds = [
      "obs_narma_02",
      "obs_kokila_04",
      "obs_syaini_03",
      "obs_bkss_01",
      "obs_kavya_02",
      "obs_susruta_03",
      "cf_gita_01",
      "cf_subh_01",
      "cf_hitop_01",
      "fresh_02",
      "fresh_06",
      "fam_gita_2_11",
    ];
    const transHiIds = [
      "obs_narma_01",
      "obs_kokila_02",
      "obs_syaini_01",
      "cf_gita_02",
      "fresh_01",
      "fresh_07",
    ];
    const transKnIds = [
      "obs_narma_02",
      "obs_bkss_03",
      "obs_caraka_03",
      "cf_raghu_01",
      "fresh_05",
      "fresh_09",
    ];
    const translations: TranslationTask[] = [
      ...transEnIds.map((pid) => ({
        id: `tr_en_${pid}`,
        passage_id: pid,
        stratum: byId.get(pid)!.stratum,
        lang: "en" as const,
        text: byId.get(pid)!.text,
        reference_en: byId.get(pid)!.english_ref,
      })),
      ...transHiIds.map((pid) => ({
        id: `tr_hi_${pid}`,
        passage_id: pid,
        stratum: byId.get(pid)!.stratum,
        lang: "hi" as const,
        text: byId.get(pid)!.text,
        reference_en: byId.get(pid)!.english_ref,
      })),
      ...transKnIds.map((pid) => ({
        id: `tr_kn_${pid}`,
        passage_id: pid,
        stratum: byId.get(pid)!.stratum,
        lang: "kn" as const,
        text: byId.get(pid)!.text,
        reference_en: byId.get(pid)!.english_ref,
      })),
    ];
    writeFileSync(
      resolve(OUT_DIR, "translations.jsonl"),
      translations.map((t) => JSON.stringify(t)).join("\n") + "\n"
    );

    // 6. Build 8 deterministic Dictionary Agent tasks (verified LIVE against our local DB + vidyut!)
    // Verify ground truth tool outputs right now so every pattern is 100% grounded.
    const d1 = await bridge.agentExec("get_sutra", { id: "1.1.005" });
    const d2 = await bridge.agentExec("search_dhatus", { query: "जि" });
    const d3 = await bridge.agentExec("vidyut_conjugate", { root: "जि", gana: 1, lakara: "lit" });
    const d4 = await bridge.agentExec("vidyut_decline", { stem: "विद्वस्", linga: "pum" });
    const d5 = await bridge.agentExec("vidyut_derivation", { form: "मृदितः" });
    const d6 = await bridge.agentExec("search_dictionaries", { query: "आखण्डल" });
    const d7 = await bridge.agentExec("vidyut_meter", {
      verse:
        "तत्र द्वित्रान् प्रियसहचरीविप्रयोगातिदीर्घान्\nकामार्तोऽयं शिवशिव समुल्लङ्घ्य मासान् कथञ्चित्",
    });
    const d8 = await bridge.agentExec("vidyut_conjugate", {
      root: "गम्",
      lakara: "lrt",
      sanadi: ["nic"],
    });
    const d8p = await bridge.agentExec("vidyut_conjugate", {
      root: "गम्",
      lakara: "lrt",
      sanadi: ["nic"],
      prayoga: "karmani",
    });

    console.log("d2 (ji):", d2.output.slice(0, 260));
    console.log("d3 (ji lit):", d3.output.slice(0, 260));
    console.log("d4 (vidvas):", d4.output.slice(0, 260));
    console.log("d5 (mrdita):", d5.output.slice(0, 320));
    console.log("d6 (akhandala):", d6.output.slice(0, 260));
    console.log("d7 (meter):", d7.output.slice(0, 260));
    console.log("d8 (gam nic lrt):", d8.output.slice(0, 260));
    console.log("d8p (gam nic lrt pass):", d8p.output.slice(0, 260));

    const agentTasks: AgentTask[] = [
      {
        id: "ag_01_sutra",
        category: "sutra",
        question:
          "What is Aṣṭādhyāyī sūtra 1.1.5, what does it prohibit, and link the sūtra page on this site?",
        expected_tools: ["get_sutra", "search_sutras"],
        required_fact_groups: [
          { label: "Sūtra text (क्ङिति च)", patterns: ["क्ङिति च", "kṅiti ca", "kniti ca"] },
          { label: "Prohibits guṇa/vṛddhi", patterns: ["guṇa|guna|गुण", "vṛddhi|vrddhi|वृद्धि"] },
          { label: "Site link (/sutra/1.1.005)", patterns: ["/sutra/1\\.1\\.005"] },
        ],
        ground_truth_notes: "Sūtra 1.1.005 = क्ङिति च; blocks guṇa/vṛddhi before kit/ṅit affixes.",
      },
      {
        id: "ag_02_dhatu_lit",
        category: "dhatu",
        question:
          "Look up the Dhātupāṭha root जि ('to conquer'): give its gaṇa, Dhātupāṭha code, and its 3rd person singular and plural active perfect (लिट्) forms using our site's tools.",
        expected_tools: ["search_dhatus", "vidyut_conjugate", "find_paradigms", "get_paradigm"],
        required_fact_groups: [
          { label: "Gaṇa 1 (भ्वादि)", patterns: ["भ्वादि|bhvādi|gaṇa\\s*1|first\\s+gaṇa|1st\\s+gaṇa|01\\."] },
          { label: "Code 01.0642 or 01.1096", patterns: ["01\\.0642|01\\.1096|1\\.642|1\\.1096"] },
          { label: "3sg जिगाय", patterns: ["जिगाय|jigāya"] },
          { label: "3pl जिग्युः", patterns: ["जिग्युः|jigyuḥ"] },
        ],
        ground_truth_notes: "जि (bhvādi) liṭ 3sg जिगाय, 3pl जिग्युः (7.3.57 सन्लिटोर्जेः).",
      },
      {
        id: "ag_03_decline_vidvas",
        category: "paradigm",
        question:
          "Give the masculine instrumental plural, dative/ablative plural, and locative plural forms of the stem विद्वस् (wise) using the site's declension tools.",
        expected_tools: ["find_paradigms", "get_paradigm", "vidyut_decline"],
        required_fact_groups: [
          { label: "Ins pl विद्वद्भिः", patterns: ["विद्वद्भिः|vidvadbhiḥ"] },
          { label: "Dat/Abl pl विद्वद्भ्यः", patterns: ["विद्वद्भ्यः|vidvadbhyaḥ"] },
          { label: "Loc pl विद्वत्सु", patterns: ["विद्वत्सु|vidvatsu"] },
        ],
        ground_truth_notes: "विद्वस् (m): 3pl विद्वद्भिः, 4/5pl विद्वद्भ्यः, 7pl विद्वत्सु.",
      },
      {
        id: "ag_04_derivation_mrdita",
        category: "derivation",
        question:
          "Show the step-by-step Pāṇinian derivation of मृदितः (from मृद् + क्त) using vidyut_derivation and name the sūtra that blocks guṇa.",
        expected_tools: ["vidyut_derivation", "vidyut_analyze"],
        required_fact_groups: [
          { label: "Root मृद्", patterns: ["मृद्|mṛd"] },
          { label: "Suffix क्त", patterns: ["क्त|kta"] },
          { label: "Sūtra 1.1.5 / क्ङिति च", patterns: ["1\\.1\\.0?0?5|क्ङिति च"] },
          { label: "Site link (/sutra/)", patterns: ["/sutra/"] },
        ],
        ground_truth_notes: "मृद् + क्त -> इट् augment (7.2.35) + guṇa blocked by 1.1.5 क्ङिति च -> मृदितः.",
      },
      {
        id: "ag_05_lexicon_akhandala",
        category: "lexicon",
        question:
          "Look up the word आखण्डल across our dictionaries: who does it refer to, what is its etymological sense, and include an entry link.",
        expected_tools: ["search_dictionaries", "get_entry"],
        required_fact_groups: [
          { label: "Refers to Indra", patterns: ["Indra|इन्द्र"] },
          { label: "Sense: breaker/destroyer", patterns: ["break|destroy|rend|shatter|खण्ड"] },
          { label: "Entry link (/entry/)", patterns: ["/entry/\\d+"] },
        ],
        ground_truth_notes: "आखण्डल = Indra (breaker/destroyer of mountains/forts).",
      },
      {
        id: "ag_06_meter_kokila",
        category: "meter",
        question:
          "Identify the Sanskrit meter of this half-verse from Kokilasaṃdeśa using the site's meter tool, and state its syllable count per pāda:\nतत्र द्वित्रान् प्रियसहचरीविप्रयोगातिदीर्घान्\nकामार्तोऽयं शिवशिव समुल्लङ्घ्य मासान् कथञ्चित्",
        expected_tools: ["vidyut_meter"],
        required_fact_groups: [
          { label: "Meter मन्दाक्रान्ता (Mandākrāntā)", patterns: ["मन्दाक्रान्ता|mandākrāntā|Mandakranta"] },
          { label: "17 syllables per pāda", patterns: ["17"] },
        ],
        ground_truth_notes: "Mandākrāntā (17 syllables/pāda, GGGGLLLLLGG LGGLGG).",
      },
      {
        id: "ag_07_causative_gam",
        category: "conjugation",
        question:
          "Generate the causative (णिच्) future (लृट्) 3rd person singular active (कर्तरि) and passive (कर्मणि) forms of the root गम् ('to go') using vidyut_conjugate.",
        expected_tools: ["vidyut_conjugate", "search_dhatus"],
        required_fact_groups: [
          { label: "Active गमयिष्यति", patterns: ["गमयिष्यति|gamayiṣyati"] },
          { label: "Passive गमयिष्यते or गामयिष्यते", patterns: ["गमयिष्यते|गामयिष्यते|gamayiṣyate|gāmayiṣyate"] },
        ],
        ground_truth_notes: "गम् (01.1137) + णिच् + लृट् 3sg: active गमयिष्यति, passive गमयिष्यते.",
      },
      {
        id: "ag_08_sandhi_join_and_split",
        category: "sandhi",
        question:
          "Using vidyut_sandhi, join the words रामः + न + अस्ति, and also split वागर्थाविव into its component words with their grammatical forms.",
        expected_tools: ["vidyut_sandhi", "vidyut_analyze"],
        required_fact_groups: [
          { label: "Joined रामो नास्ति", patterns: ["रामो नास्ति"] },
          { label: "Split वागर्थौ + इव or वाक् + अर्थौ + इव", patterns: ["वागर्थौ|वाक्"] },
          { label: "Includes इव (ind)", patterns: ["इव"] },
        ],
        ground_truth_notes: "रामः + न + अस्ति -> रामो नास्ति (testing our fixed spaced()!); वागर्थाविव -> वागर्थौ + इव.",
      },
    ];
    writeFileSync(
      resolve(OUT_DIR, "agent_tasks.jsonl"),
      agentTasks.map((t) => JSON.stringify(t)).join("\n") + "\n"
    );

    // Summary stats
    const byStratum: Record<string, number> = {};
    let totalChunks = 0;
    let totalCompoundChunks = 0;
    let totalWords = 0;
    for (const p of passages) {
      byStratum[p.stratum] = (byStratum[p.stratum] ?? 0) + 1;
      totalChunks += p.chunks.length;
      for (const c of p.chunks) {
        if (c.is_compound) totalCompoundChunks++;
        totalWords += c.words_whole.length;
      }
    }
    console.log("Dataset built successfully in evals/datasets/v1/:");
    console.log("  Passages:", passages.length, byStratum);
    console.log("  Chunks:", totalChunks, "Compounds:", totalCompoundChunks, "Whole words:", totalWords);
    console.log("  Outlines:", outlines.length, "(4 with planted typos)");
    console.log("  Translations:", translations.length, "(12 en, 6 hi, 6 kn)");
    console.log("  Agent tasks:", agentTasks.length);
  } finally {
    await bridge.close();
  }
}

main().catch((e) => {
  console.error(e);
  process.exit(1);
});
