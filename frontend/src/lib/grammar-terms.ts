// The Sanskrit grammatical terms the site prints, explained in English and Hindi. Sūtras cited in
// notes are quoted from the Aṣṭādhyāyī as the site has it.

export interface GrammarTermInfo {
  key: string;
  /** Devanagari name. */
  sa: string;
  iast?: string;
  en: string;
  hi: string;
  /** What kind of term it is, in English: `Vibhakti · case`. */
  category: string;
  note?: string;
}

interface TermDef extends GrammarTermInfo {
  /** Other spellings the site or its data uses (`प्रथम॰`, `पुमान्`, `P`). */
  aliases?: string[];
}

export interface GanaInfo {
  /** 1–10. */
  gana: number;
  sa: string;
  iast: string;
  /** `1st class (bhū etc.)` */
  en: string;
  hi: string;
  /** The class sign, as grammars write it. */
  vikarana: string;
  /** What the class sign does to the stem. */
  effect: string;
  /** `भू → भवति` */
  example: string;
  /** The sūtra that teaches the class sign. */
  sutra: string;
}

/** The ten gaṇas in order: `GANA_INFO[dhatu.gana - 1]`. */
export const GANA_INFO: readonly GanaInfo[] = [
  {
    gana: 1,
    sa: 'भ्वादिः',
    iast: 'bhvādiḥ',
    en: '1st class (bhū etc.)',
    hi: 'पहला गण: भू आदि धातुएँ',
    vikarana: 'शप्',
    effect: 'adds अ, with guṇa of the root vowel',
    example: 'भू → भवति',
    sutra: 'कर्तरि शप् (3.1.68)'
  },
  {
    gana: 2,
    sa: 'अदादिः',
    iast: 'adādiḥ',
    en: '2nd class (ad etc.)',
    hi: 'दूसरा गण: अद् आदि धातुएँ',
    vikarana: 'शप् (लुक्)',
    effect: 'शप् is elided: endings join the root directly',
    example: 'अद् → अत्ति',
    sutra: 'अदिप्रभृतिभ्यः शपः (2.4.72)'
  },
  {
    gana: 3,
    sa: 'जुहोत्यादिः',
    iast: 'juhotyādiḥ',
    en: '3rd class (hu etc.)',
    hi: 'तीसरा गण: हु आदि धातुएँ',
    vikarana: 'श्लु',
    effect: 'शप् is elided and the root is reduplicated',
    example: 'हु → जुहोति',
    sutra: 'जुहोत्यादिभ्यः श्लुः (2.4.75)'
  },
  {
    gana: 4,
    sa: 'दिवादिः',
    iast: 'divādiḥ',
    en: '4th class (div etc.)',
    hi: 'चौथा गण: दिव् आदि धातुएँ',
    vikarana: 'श्यन्',
    effect: 'adds य, without guṇa',
    example: 'दिव् → दीव्यति',
    sutra: 'दिवादिभ्यः श्यन् (3.1.69)'
  },
  {
    gana: 5,
    sa: 'स्वादिः',
    iast: 'svādiḥ',
    en: '5th class (su etc.)',
    hi: 'पाँचवाँ गण: सु आदि धातुएँ',
    vikarana: 'श्नु',
    effect: 'adds नु (नो before strong endings)',
    example: 'सु → सुनोति',
    sutra: 'स्वादिभ्यः श्नुः (3.1.73)'
  },
  {
    gana: 6,
    sa: 'तुदादिः',
    iast: 'tudādiḥ',
    en: '6th class (tud etc.)',
    hi: 'छठा गण: तुद् आदि धातुएँ',
    vikarana: 'श',
    effect: 'adds अ, without guṇa',
    example: 'तुद् → तुदति',
    sutra: 'तुदादिभ्यः शः (3.1.77)'
  },
  {
    gana: 7,
    sa: 'रुधादिः',
    iast: 'rudhādiḥ',
    en: '7th class (rudh etc.)',
    hi: 'सातवाँ गण: रुध् आदि धातुएँ',
    vikarana: 'श्नम्',
    effect: 'inserts न (or न्) after the root vowel',
    example: 'रुध् → रुणद्धि',
    sutra: 'रुधादिभ्यः श्नम् (3.1.78)'
  },
  {
    gana: 8,
    sa: 'तनादिः',
    iast: 'tanādiḥ',
    en: '8th class (tan etc.)',
    hi: 'आठवाँ गण: तन् आदि धातुएँ',
    vikarana: 'उ',
    effect: 'adds उ (ओ before strong endings)',
    example: 'तन् → तनोति',
    sutra: 'तनादिकृञ्भ्य उः (3.1.79)'
  },
  {
    gana: 9,
    sa: 'क्र्यादिः',
    iast: 'kryādiḥ',
    en: '9th class (krī etc.)',
    hi: 'नौवाँ गण: क्री आदि धातुएँ',
    vikarana: 'श्ना',
    effect: 'adds ना (नी or न् before weak endings)',
    example: 'क्री → क्रीणाति',
    sutra: 'क्र्यादिभ्यः श्ना (3.1.81)'
  },
  {
    gana: 10,
    sa: 'चुरादिः',
    iast: 'curādiḥ',
    en: '10th class (cur etc.)',
    hi: 'दसवाँ गण: चुर् आदि धातुएँ',
    vikarana: 'णिच्',
    effect: 'adds णिच् to the root itself, then शप् (अय)',
    example: 'चुर् → चोरयति',
    sutra: '3.1.25'
  }
];

const DIGITS = '०१२३४५६७८९';
const deva = (n: number) => String(n).replace(/\d/g, (d) => DIGITS[Number(d)]!);

const CASE = 'Vibhakti · case';
const NUMBER = 'Vacana · number';
const PERSON = 'Puruṣa · person';
const GENDER = 'Liṅga · gender';
const LAKARA = 'Lakāra · tense / mood';
const GANA = 'Gaṇa · root class';
const VIKARANA = 'Vikaraṇa · class sign';
const PADA = 'Pada · voice of endings';
const PRAYOGA = 'Prayoga · construction';
const DHATU = 'Dhātu · verbal root';
const SANADI = 'Sanādi · derived root';
const WORD = 'Word class';
const SAMASA = 'Samāsa · compound';
const KRT = 'Kṛt · primary suffix';
const SUTRA = 'Aṣṭādhyāyī';
const SUTRA_TYPE = 'Kind of sūtra';
const TEXT = 'Text & analysis';

/** The names of a lakāra: `लट्`, `लट्लकारः`, `लट् लकार`. */
function lakara(d: Omit<TermDef, 'category'>): TermDef {
  return {
    ...d,
    category: LAKARA,
    aliases: [...(d.aliases ?? []), `${d.sa}लकारः`, `${d.sa} लकारः`]
  };
}

const TERMS: TermDef[] = [
  // ── Vibhaktis ──────────────────────────────────────────────────────────────────────────────
  {
    key: 'prathama-vibhakti',
    sa: 'प्रथमा',
    iast: 'prathamā',
    en: 'Nominative (Subject)',
    hi: 'कर्ता कारक (ने)',
    category: CASE,
    note: '1st case: names the thing itself, as the subject of an active verb. रामः गच्छति',
    aliases: ['प्रथमाविभक्तिः', 'प्रथमा विभक्तिः']
  },
  {
    key: 'dvitiya-vibhakti',
    sa: 'द्वितीया',
    iast: 'dvitīyā',
    en: 'Accusative (Object)',
    hi: 'कर्म कारक (को)',
    category: CASE,
    note: '2nd case: what the action reaches. ग्रामं गच्छति. कर्मणि द्वितीया (2.3.2)',
    aliases: ['द्वितीयाविभक्तिः', 'द्वितीया विभक्तिः']
  },
  {
    key: 'trtiya-vibhakti',
    sa: 'तृतीया',
    iast: 'tṛtīyā',
    en: 'Instrumental (By / With)',
    hi: 'करण कारक (से, के द्वारा)',
    category: CASE,
    note: '3rd case: the instrument, and the agent of a passive. कर्तृकरणयोस्तृतीया (2.3.18)',
    aliases: ['तृतीयाविभक्तिः', 'तृतीया विभक्तिः']
  },
  {
    key: 'caturthi-vibhakti',
    sa: 'चतुर्थी',
    iast: 'caturthī',
    en: 'Dative (To / For)',
    hi: 'सम्प्रदान कारक (को, के लिए)',
    category: CASE,
    note: '4th case: the recipient or purpose. विप्राय गां ददाति. चतुर्थी सम्प्रदाने (2.3.13)',
    aliases: ['चतुर्थीविभक्तिः', 'चतुर्थी विभक्तिः']
  },
  {
    key: 'pancami-vibhakti',
    sa: 'पञ्चमी',
    iast: 'pañcamī',
    en: 'Ablative (From)',
    hi: 'अपादान कारक (से, अलग होने में)',
    category: CASE,
    note: '5th case: the point of departure. वृक्षात् पर्णं पतति. अपादाने पञ्चमी (2.3.28)',
    aliases: ['पंचमी', 'पञ्चमीविभक्तिः', 'पञ्चमी विभक्तिः']
  },
  {
    key: 'sasthi-vibhakti',
    sa: 'षष्ठी',
    iast: 'ṣaṣṭhī',
    en: 'Genitive (Of)',
    hi: 'सम्बन्ध (का, के, की)',
    category: CASE,
    note: '6th case: any other relation between nouns, so not itself a kāraka. षष्ठी शेषे (2.3.50)',
    aliases: ['षष्ठीविभक्तिः', 'षष्ठी विभक्तिः']
  },
  {
    key: 'saptami-vibhakti',
    sa: 'सप्तमी',
    iast: 'saptamī',
    en: 'Locative (In / On / At)',
    hi: 'अधिकरण कारक (में, पर)',
    category: CASE,
    note: '7th case: the place or time of the action. सप्तम्यधिकरणे च (2.3.36)',
    aliases: ['सप्तमीविभक्तिः', 'सप्तमी विभक्तिः']
  },
  {
    key: 'sambodhana',
    sa: 'सम्बोधनम्',
    iast: 'sambodhanam',
    en: 'Vocative (O …!)',
    hi: 'सम्बोधन (हे, अरे)',
    category: CASE,
    note: 'Calling someone. A use of the 1st case, not an eighth one. सम्बोधने च (2.3.47)',
    aliases: ['संबोधनम्', 'सम्बोधनप्रथमा', 'सम्बुद्धिः']
  },

  // ── Vacanas ────────────────────────────────────────────────────────────────────────────────
  {
    key: 'ekavacana',
    sa: 'एकवचनम्',
    iast: 'ekavacanam',
    en: 'Singular (one)',
    hi: 'एकवचन (एक)',
    category: NUMBER,
    aliases: ['एकः', 'एक']
  },
  {
    key: 'dvivacana',
    sa: 'द्विवचनम्',
    iast: 'dvivacanam',
    en: 'Dual (exactly two)',
    hi: 'द्विवचन (दो)',
    category: NUMBER,
    note: 'A number of its own in Sanskrit: रामौ, “the two Rāmas”.',
    aliases: ['द्वौ', 'द्वि']
  },
  {
    key: 'bahuvacana',
    sa: 'बहुवचनम्',
    iast: 'bahuvacanam',
    en: 'Plural (three or more)',
    hi: 'बहुवचन (तीन या अधिक)',
    category: NUMBER,
    aliases: ['बहवः', 'बहु']
  },

  // ── Puruṣas ────────────────────────────────────────────────────────────────────────────────
  {
    key: 'prathama-purusha',
    sa: 'प्रथमपुरुषः',
    iast: 'prathamapuruṣaḥ',
    en: 'Third person (he, she, it, they)',
    hi: 'अन्य पुरुष (वह, वे)',
    category: PERSON,
    note: 'Called “first” in Sanskrit: grammars count from the person spoken about.',
    aliases: ['प्रथमः', 'प्रथम']
  },
  {
    key: 'madhyama-purusha',
    sa: 'मध्यमपुरुषः',
    iast: 'madhyamapuruṣaḥ',
    en: 'Second person (you)',
    hi: 'मध्यम पुरुष (तू, तुम, आप)',
    category: PERSON,
    note: 'With त्वम्, युवाम्, यूयम्. The polite भवान् takes the third person.',
    aliases: ['मध्यमः', 'मध्यम']
  },
  {
    key: 'uttama-purusha',
    sa: 'उत्तमपुरुषः',
    iast: 'uttamapuruṣaḥ',
    en: 'First person (I, we)',
    hi: 'उत्तम पुरुष (मैं, हम)',
    category: PERSON,
    note: 'With अहम्, आवाम्, वयम्. “Last” of the three in Sanskrit counting.',
    aliases: ['उत्तमः', 'उत्तम']
  },

  // ── Liṅgas ─────────────────────────────────────────────────────────────────────────────────
  {
    key: 'pumlinga',
    sa: 'पुंलिङ्गम्',
    iast: 'puṃliṅgam',
    en: 'Masculine',
    hi: 'पुंलिंग',
    category: GENDER,
    note: 'Gender belongs to the word, not the thing: दाराः “wife” is masculine.',
    aliases: ['पुमान्', 'पुं', 'पुंलिङ्गः', 'पुंल्लिङ्गम्', 'पुल्लिङ्गम्', 'पुंसि']
  },
  {
    key: 'strilinga',
    sa: 'स्त्रीलिङ्गम्',
    iast: 'strīliṅgam',
    en: 'Feminine',
    hi: 'स्त्रीलिंग',
    category: GENDER,
    aliases: ['स्त्रीः', 'स्त्री', 'स्त्रीलिङ्गः', 'स्त्रियाम्']
  },
  {
    key: 'napumsakalinga',
    sa: 'नपुंसकलिङ्गम्',
    iast: 'napuṃsakaliṅgam',
    en: 'Neuter',
    hi: 'नपुंसकलिंग',
    category: GENDER,
    note: 'Its 1st and 2nd case forms are always the same.',
    aliases: ['नपुंसकम्', 'नपुं', 'नपुंसकलिङ्गः', 'क्लीबम्']
  },

  // ── Lakāras ────────────────────────────────────────────────────────────────────────────────
  lakara({
    key: 'lat',
    sa: 'लट्',
    iast: 'laṭ',
    en: 'Present tense',
    hi: 'वर्तमान काल',
    note: 'भवति “is, becomes”. वर्तमाने लट् (3.2.123)'
  }),
  lakara({
    key: 'lit',
    sa: 'लिट्',
    iast: 'liṭ',
    en: 'Perfect (remote past, unwitnessed)',
    hi: 'परोक्ष भूतकाल',
    note: 'बभूव “was, they say”. परोक्षे लिट् (3.2.115)'
  }),
  lakara({
    key: 'lut',
    sa: 'लुट्',
    iast: 'luṭ',
    en: 'Periphrastic future (not today)',
    hi: 'अनद्यतन भविष्यत् काल',
    note: 'भविता “will be (tomorrow or later)”. अनद्यतने लुट् (3.3.15)'
  }),
  lakara({
    key: 'lrt',
    sa: 'लृट्',
    iast: 'lṛṭ',
    en: 'Simple future',
    hi: 'सामान्य भविष्यत् काल',
    note: 'भविष्यति “will be”. लृट् शेषे च (3.3.13)'
  }),
  lakara({
    key: 'lot',
    sa: 'लोट्',
    iast: 'loṭ',
    en: 'Imperative (command, wish)',
    hi: 'आज्ञार्थक (आज्ञा, प्रार्थना)',
    note: 'भवतु “let it be”. लोट् च (3.3.162)'
  }),
  lakara({
    key: 'lan',
    sa: 'लङ्',
    iast: 'laṅ',
    en: 'Imperfect (past, before today)',
    hi: 'अनद्यतन भूतकाल',
    note: 'अभवत् “was”. अनद्यतने लङ् (3.2.111)'
  }),
  lakara({
    key: 'vidhi-lin',
    sa: 'विधिलिङ्',
    iast: 'vidhiliṅ',
    en: 'Optative (should, may)',
    hi: 'विध्यर्थक (चाहिए, सम्भावना)',
    note: 'भवेत् “should be, may be”.',
    aliases: ['लिङ्']
  }),
  lakara({
    key: 'ashir-lin',
    sa: 'आशीर्लिङ्',
    iast: 'āśīrliṅ',
    en: 'Benedictive (blessing)',
    hi: 'आशीर्वादार्थक',
    note: 'भूयात् “may it be!”. आशिषि लिङ्लोटौ (3.3.173)',
    aliases: ['आशिषि लिङ्', 'आशीः']
  }),
  lakara({
    key: 'lun',
    sa: 'लुङ्',
    iast: 'luṅ',
    en: 'Aorist (past in general)',
    hi: 'सामान्य भूतकाल',
    note: 'अभूत् “was, has been”. लुङ् (3.2.110)'
  }),
  lakara({
    key: 'lrn',
    sa: 'लृङ्',
    iast: 'lṛṅ',
    en: 'Conditional (would have)',
    hi: 'हेतुहेतुमद् भूत (यदि ऐसा होता तो)',
    note: 'अभविष्यत् “would have been”. लिङ्निमित्ते लृङ् क्रियातिपत्तौ (3.3.139)'
  }),
  {
    key: 'injunctive',
    sa: 'आगमाभावयुक्तलुङ्',
    iast: 'āgamābhāvayuktaluṅ',
    en: 'Injunctive (aorist without its augment)',
    hi: 'अट्-आगम रहित लुङ् (मा के साथ निषेध)',
    category: LAKARA,
    note: 'After मा for prohibitions: मा भूत् “let it not be”. न माङ्योगे (6.4.74)'
  },
  {
    key: 'lakara',
    sa: 'लकारः',
    iast: 'lakāraḥ',
    en: 'Tense or mood (one of the ten l-suffixes)',
    hi: 'काल या अर्थ बताने वाला प्रत्यय',
    category: 'Verb',
    note: 'Named after their markers: ल् with ट् (लट्, लिट्…) or ङ् (लङ्, लुङ्…).'
  },

  // ── Gaṇas and their class signs ────────────────────────────────────────────────────────────
  ...GANA_INFO.map((g): TermDef => ({
    key: `gana-${g.gana}`,
    sa: g.sa,
    iast: g.iast,
    en: g.en,
    hi: g.hi,
    category: GANA,
    note: `Class sign ${g.vikarana}: ${g.effect}. ${g.example}`,
    aliases: [
      `${g.sa.slice(0, -1)}गणः`,
      String(g.gana),
      deva(g.gana),
      `गणः ${g.gana}`,
      `गणः ${deva(g.gana)}`
    ]
  })),
  {
    key: 'sap',
    sa: 'शप्',
    iast: 'śap',
    en: 'Class sign अ of the 1st class (and the default)',
    hi: 'भ्वादि गण का विकरण प्रत्यय (अ)',
    category: VIKARANA,
    note: 'भू + शप् + ति → भवति. कर्तरि शप् (3.1.68)',
    aliases: ['शप् (लुक्)']
  },
  {
    key: 'slu',
    sa: 'श्लु',
    iast: 'ślu',
    en: 'Elision of शप् with reduplication (3rd class)',
    hi: 'शप् का लोप और धातु का द्वित्व (जुहोत्यादि गण)',
    category: VIKARANA,
    note: 'हु → जुहोति. जुहोत्यादिभ्यः श्लुः (2.4.75)',
    aliases: ['श्लुः']
  },
  {
    key: 'syan',
    sa: 'श्यन्',
    iast: 'śyan',
    en: 'Class sign य of the 4th class',
    hi: 'दिवादि गण का विकरण प्रत्यय (य)',
    category: VIKARANA,
    note: 'दिवादिभ्यः श्यन् (3.1.69)'
  },
  {
    key: 'snu',
    sa: 'श्नु',
    iast: 'śnu',
    en: 'Class sign नु of the 5th class',
    hi: 'स्वादि गण का विकरण प्रत्यय (नु)',
    category: VIKARANA,
    note: 'स्वादिभ्यः श्नुः (3.1.73)',
    aliases: ['श्नुः']
  },
  {
    key: 'sa-vikarana',
    sa: 'श',
    iast: 'śa',
    en: 'Class sign अ (without guṇa) of the 6th class',
    hi: 'तुदादि गण का विकरण प्रत्यय (अ, गुण के बिना)',
    category: VIKARANA,
    note: 'तुदादिभ्यः शः (3.1.77). A kṛt suffix श also makes nouns: कृ → क्रिया.',
    aliases: ['शः']
  },
  {
    key: 'snam',
    sa: 'श्नम्',
    iast: 'śnam',
    en: 'Infix न of the 7th class',
    hi: 'रुधादि गण का विकरण (धातु के बीच में न)',
    category: VIKARANA,
    note: 'रुधादिभ्यः श्नम् (3.1.78)'
  },
  {
    key: 'u-vikarana',
    sa: 'उ',
    iast: 'u',
    en: 'Class sign उ of the 8th class',
    hi: 'तनादि गण का विकरण प्रत्यय (उ)',
    category: VIKARANA,
    note: 'तनादिकृञ्भ्य उः (3.1.79)',
    aliases: ['उः']
  },
  {
    key: 'sna',
    sa: 'श्ना',
    iast: 'śnā',
    en: 'Class sign ना of the 9th class',
    hi: 'क्र्यादि गण का विकरण प्रत्यय (ना)',
    category: VIKARANA,
    note: 'क्र्यादिभ्यः श्ना (3.1.81)'
  },
  {
    key: 'vikarana',
    sa: 'विकरणम्',
    iast: 'vikaraṇam',
    en: 'Class sign between root and ending',
    hi: 'धातु और तिङ् के बीच आने वाला प्रत्यय',
    category: DHATU,
    note: 'It is what tells the ten gaṇas apart: भू + अ + ति.',
    aliases: ['विकरणः', 'विकरणप्रत्ययः']
  },

  // ── Padas and prayogas ─────────────────────────────────────────────────────────────────────
  {
    key: 'parasmaipada',
    sa: 'परस्मैपदम्',
    iast: 'parasmaipadam',
    en: 'Active endings (“word for another”)',
    hi: 'परस्मैपद: ति, तः, अन्ति … प्रत्यय',
    category: PADA,
    note: 'पचति. For उभयपदी roots: when the fruit of the action goes to someone else.',
    aliases: ['परस्मैपदे', 'पर', 'पर॰']
  },
  {
    key: 'parasmaipadi',
    sa: 'परस्मैपदी',
    iast: 'parasmaipadī',
    en: 'Root that takes parasmaipada (active) endings',
    hi: 'जिस धातु से परस्मैपद के प्रत्यय लगते हैं',
    category: PADA,
    note: 'भू → भवति. शेषात् कर्तरि परस्मैपदम् (1.3.78)',
    aliases: ['P', 'परस्मैपदिनः']
  },
  {
    key: 'atmanepada',
    sa: 'आत्मनेपदम्',
    iast: 'ātmanepadam',
    en: 'Middle endings (“word for oneself”)',
    hi: 'आत्मनेपद: ते, आते, अन्ते … प्रत्यय',
    category: PADA,
    note: 'Also the endings of every passive and impersonal form. भावकर्मणोः (1.3.13)',
    aliases: ['आत्मनेपदे', 'आत्म', 'आत्म॰', 'तङ्']
  },
  {
    key: 'atmanepadi',
    sa: 'आत्मनेपदी',
    iast: 'ātmanepadī',
    en: 'Root that takes ātmanepada (middle) endings',
    hi: 'जिस धातु से आत्मनेपद के प्रत्यय लगते हैं',
    category: PADA,
    note: 'एध् → एधते. अनुदात्तङित आत्मनेपदम् (1.3.12)',
    aliases: ['A', 'आत्मनेपदिनः']
  },
  {
    key: 'ubhayapadi',
    sa: 'उभयपदी',
    iast: 'ubhayapadī',
    en: 'Root that takes both sets of endings',
    hi: 'जिस धातु से दोनों पदों के प्रत्यय लगते हैं',
    category: PADA,
    note: 'पच् → पचति, पचते. स्वरितञितः कर्त्रभिप्राये क्रियाफले (1.3.72)',
    aliases: ['U', 'उभयपदम्', 'उभयपदिनः']
  },
  {
    key: 'kartari',
    sa: 'कर्तरि',
    iast: 'kartari',
    en: 'Active: the verb agrees with the agent',
    hi: 'कर्तृवाच्य',
    category: PRAYOGA,
    note: 'रामः ग्रामं गच्छति “Rāma goes to the village”.',
    aliases: ['कर्तरिप्रयोगः', 'कर्तरि प्रयोगः']
  },
  {
    key: 'karmani',
    sa: 'कर्मणि',
    iast: 'karmaṇi',
    en: 'Passive: the verb agrees with the object',
    hi: 'कर्मवाच्य',
    category: PRAYOGA,
    note: 'रामेण ग्रामः गम्यते “the village is gone to by Rāma”.',
    aliases: ['कर्मणिप्रयोगः', 'कर्मणि प्रयोगः']
  },
  {
    key: 'bhave',
    sa: 'भावे',
    iast: 'bhāve',
    en: 'Impersonal: the verb states the bare action',
    hi: 'भाववाच्य',
    category: PRAYOGA,
    note: 'Of intransitive roots, always third person singular: तेन सुप्यते “he sleeps”.',
    aliases: ['भावेप्रयोगः', 'भावे प्रयोगः']
  },
  {
    key: 'bhavakarmanoh',
    sa: 'भावकर्मणोः',
    iast: 'bhāvakarmaṇoḥ',
    en: 'Impersonal and passive together',
    hi: 'भाववाच्य और कर्मवाच्य दोनों में',
    category: PRAYOGA,
    note: 'The two share their forms: य with ātmanepada endings. भावकर्मणोः (1.3.13)',
    aliases: ['भावकर्मणी']
  },
  {
    key: 'prayoga',
    sa: 'प्रयोगः',
    iast: 'prayogaḥ',
    en: 'Construction: what the verb agrees with',
    hi: 'वाच्य',
    category: 'Verb'
  },

  // ── Dhātu metadata ─────────────────────────────────────────────────────────────────────────
  {
    key: 'set',
    sa: 'सेट्',
    iast: 'seṭ',
    en: 'Takes the link vowel इ',
    hi: 'इट् (इ) आगम सहित धातु',
    category: DHATU,
    note: 'स + इट्: भू + तुम् → भवितुम्. आर्धधातुकस्येड् वलादेः (7.2.35)'
  },
  {
    key: 'anit',
    sa: 'अनिट्',
    iast: 'aniṭ',
    en: 'Takes no link vowel इ',
    hi: 'इट् (इ) आगम रहित धातु',
    category: DHATU,
    note: 'कृ + तुम् → कर्तुम्. एकाच उपदेशेऽनुदात्तात् (7.2.10)'
  },
  {
    key: 'vet',
    sa: 'वेट्',
    iast: 'veṭ',
    en: 'Takes the link vowel इ optionally',
    hi: 'विकल्प से इट् (इ) आगम वाली धातु',
    category: DHATU,
    note: 'वा + इट्, so two forms side by side: गोपिता, गोप्ता.'
  },
  {
    key: 'it-agama',
    sa: 'इट्',
    iast: 'iṭ',
    en: 'The link vowel इ before a suffix',
    hi: 'प्रत्यय से पहले आने वाला इ आगम',
    category: DHATU,
    note: 'Roots are सेट्, अनिट् or वेट् by whether they take it. आर्धधातुकस्येड् वलादेः (7.2.35)',
    aliases: ['इडागमः', 'इट् आगमः']
  },
  {
    key: 'it-marker',
    sa: 'इत्',
    iast: 'it',
    en: 'Marker letter, dropped before use',
    hi: 'अनुबन्ध: कार्य बताने वाला वर्ण, जिसका लोप होता है',
    category: DHATU,
    note: 'डुकृञ् is कृ with the markers डु and ञ्. तस्य लोपः (1.3.9)',
    aliases: ['अनुबन्धः', 'इत्संज्ञा', 'इत्संज्ञकः']
  },
  {
    key: 'upadesha',
    sa: 'उपदेशः',
    iast: 'upadeśaḥ',
    en: 'Form as first taught, with its markers',
    hi: 'धातु या प्रत्यय का मूल पठित रूप',
    category: DHATU,
    note: 'डुकृञ् in the Dhātupāṭha; what remains without the markers is the root कृ.',
    aliases: ['औपदेशिकम्', 'औपदेशिकः']
  },
  {
    key: 'dhatu',
    sa: 'धातुः',
    iast: 'dhātuḥ',
    en: 'Verbal root',
    hi: 'क्रिया का मूल रूप',
    category: DHATU,
    note: 'भूवादयो धातवः (1.3.1), and roots derived with सन् etc. (3.1.32)'
  },
  {
    key: 'gana',
    sa: 'गणः',
    iast: 'gaṇaḥ',
    en: 'Class of roots (ten in the Dhātupāṭha)',
    hi: 'धातुओं का वर्ग (कुल दस)',
    category: DHATU,
    note: 'Each class has its own sign (vikaraṇa) in the present system.'
  },
  {
    key: 'pada',
    sa: 'पदम्',
    iast: 'padam',
    en: 'Set of verb endings; also a finished word',
    hi: 'धातु के प्रत्ययों का वर्ग; विभक्ति-युक्त शब्द भी',
    category: DHATU,
    note: 'Of a root: परस्मैपदम् or आत्मनेपदम्. Of a word: ending in sup or tiṅ. सुप्तिङन्तं पदम् (1.4.14)'
  },
  {
    key: 'artha',
    sa: 'अर्थः',
    iast: 'arthaḥ',
    en: 'Meaning',
    hi: 'अर्थ',
    category: DHATU,
    note: 'The Dhātupāṭha gives it in the locative: भू सत्तायाम् “bhū, in the sense of being”.'
  },
  {
    key: 'dhatupatha',
    sa: 'धातुपाठः',
    iast: 'dhātupāṭhaḥ',
    en: 'Pāṇini’s list of roots',
    hi: 'पाणिनि की धातुओं की सूची',
    category: DHATU,
    note: 'About 2000 roots in ten classes, each with its meaning.'
  },
  {
    key: 'upasarga',
    sa: 'उपसर्गः',
    iast: 'upasargaḥ',
    en: 'Verbal prefix (preverb)',
    hi: 'क्रिया से पहले लगने वाला उपसर्ग',
    category: DHATU,
    note: 'प्र, परा, अप, सम् …: गम् “go”, आ + गम् “come”. उपसर्गाः क्रियायोगे (1.4.59)',
    aliases: ['उपसर्गाः']
  },
  {
    key: 'sakarmaka',
    sa: 'सकर्मकः',
    iast: 'sakarmakaḥ',
    en: 'Transitive: takes an object',
    hi: 'सकर्मक धातु',
    category: DHATU
  },
  {
    key: 'akarmaka',
    sa: 'अकर्मकः',
    iast: 'akarmakaḥ',
    en: 'Intransitive: takes no object',
    hi: 'अकर्मक धातु',
    category: DHATU
  },
  {
    key: 'dvikarmaka',
    sa: 'द्विकर्मकः',
    iast: 'dvikarmakaḥ',
    en: 'Takes two objects',
    hi: 'द्विकर्मक धातु',
    category: DHATU,
    note: 'गां दोग्धि पयः “milks the cow (of) milk”.'
  },
  {
    key: 'ganasutra',
    sa: 'गणसूत्रम्',
    iast: 'gaṇasūtram',
    en: 'Rule stated inside the Dhātupāṭha',
    hi: 'धातुपाठ के भीतर दिया गया नियम',
    category: DHATU
  },

  // ── Sanādi ─────────────────────────────────────────────────────────────────────────────────
  {
    key: 'nic',
    sa: 'णिच्',
    iast: 'ṇic',
    en: 'Causative (“makes … do”)',
    hi: 'प्रेरणार्थक (करवाना)',
    category: SANADI,
    note: 'कृ → कारयति “has (it) done”. हेतुमति च (3.1.26). Also the sign of the 10th class.',
    aliases: ['णिजन्तः', 'ण्यन्तः']
  },
  {
    key: 'san',
    sa: 'सन्',
    iast: 'san',
    en: 'Desiderative (“wants to …”)',
    hi: 'इच्छार्थक (करना चाहना)',
    category: SANADI,
    note: 'कृ → चिकीर्षति “wants to do”. Reduplicates the root (3.1.7).',
    aliases: ['सन्नन्तः']
  },
  {
    key: 'yan',
    sa: 'यङ्',
    iast: 'yaṅ',
    en: 'Intensive / frequentative (“again and again”)',
    hi: 'बार-बार या अतिशय करना',
    category: SANADI,
    note: 'भू → बोभूयते. Always ātmanepada (3.1.22).',
    aliases: ['यङन्तः']
  },
  {
    key: 'yan-luk',
    sa: 'यङ्लुक्',
    iast: 'yaṅluk',
    en: 'Intensive with यङ् elided',
    hi: 'यङ् के लोप वाला अतिशयार्थक रूप',
    category: SANADI,
    note: 'भू → बोभवीति, बोभोति: parasmaipada endings. यङोऽचि च (2.4.74)',
    aliases: ['यङ्लुगन्तः']
  },
  {
    key: 'sanadi',
    sa: 'सनादि',
    iast: 'sanādi',
    en: 'Suffixes that make a new root from a root or noun',
    hi: 'सन् आदि प्रत्यय, जिनसे नई धातु बनती है',
    category: SANADI,
    note: 'सन्, णिच्, यङ् and others. सनाद्यन्ता धातवः (3.1.32)',
    aliases: ['सनादिः', 'सनादयः', 'सनाद्यन्तः']
  },
  {
    key: 'primary-root',
    sa: 'अप्रत्ययान्तधातुः',
    iast: 'apratyayāntadhātuḥ',
    en: 'Primary root, without a derivational suffix',
    hi: 'मूल धातु (सन् आदि प्रत्यय के बिना)',
    category: SANADI
  },

  // ── Word classes ───────────────────────────────────────────────────────────────────────────
  {
    key: 'tinanta',
    sa: 'तिङन्तम्',
    iast: 'tiṅantam',
    en: 'Finite verb form',
    hi: 'क्रियापद (धातु + तिङ् प्रत्यय)',
    category: WORD,
    note: 'Root + one of the 18 tiṅ endings: भवति, एधते.',
    aliases: ['तिङन्तः', 'क्रियापदम्', 'धातुरूपाणि', 'तिङन्तरूपाणि']
  },
  {
    key: 'krdanta',
    sa: 'कृदन्तम्',
    iast: 'kṛdantam',
    en: 'Noun, participle or indeclinable made from a root',
    hi: 'धातु से कृत् प्रत्यय लगाकर बना शब्द',
    category: WORD,
    note: 'कृ + क्त → कृत “done”; गम् + तुमुन् → गन्तुम् “to go”.',
    aliases: ['कृदन्तः', 'कृदन्तरूपाणि', 'कृत्', 'कृत्प्रत्ययः']
  },
  {
    key: 'subanta',
    sa: 'सुबन्तम्',
    iast: 'subantam',
    en: 'Declined form: noun, pronoun or adjective',
    hi: 'विभक्ति-युक्त पद (प्रातिपदिक + सुप्)',
    category: WORD,
    note: 'Stem + one of the 21 sup endings: रामः, रामौ, रामाः.',
    aliases: ['सुबन्तः', 'शब्दरूपाणि', 'सुबन्तरूपाणि', 'नाम']
  },
  {
    key: 'taddhitanta',
    sa: 'तद्धितान्तम्',
    iast: 'taddhitāntam',
    en: 'Noun made from another noun (secondary derivative)',
    hi: 'संज्ञा से तद्धित प्रत्यय लगाकर बना शब्द',
    category: WORD,
    note: 'दशरथ + इञ् → दाशरथि “son of Daśaratha”. तद्धिताः (4.1.76)',
    aliases: ['तद्धितान्तः', 'तद्धितः', 'तद्धिताः', 'तद्धितप्रत्ययः']
  },
  {
    key: 'stri-pratyaya',
    sa: 'स्त्रीप्रत्ययः',
    iast: 'strīpratyayaḥ',
    en: 'Suffix that makes a feminine stem',
    hi: 'स्त्रीलिंग बनाने वाला प्रत्यय',
    category: WORD,
    note: 'टाप्, ङीप् and others: अज → अजा, नद → नदी. स्त्रियाम् (4.1.3)',
    aliases: ['स्त्रीप्रत्ययाः', 'स्त्रीप्रत्ययान्तः']
  },
  {
    key: 'avyaya',
    sa: 'अव्ययम्',
    iast: 'avyayam',
    en: 'Indeclinable: one form in every case, number and gender',
    hi: 'अव्यय: जिसका रूप नहीं बदलता',
    category: WORD,
    note: 'च, एव, उच्चैः, कृत्वा, गन्तुम्. स्वरादिनिपातमव्ययम् (1.1.37)',
    aliases: ['अव्ययानि']
  },
  {
    key: 'pratipadika',
    sa: 'प्रातिपदिकम्',
    iast: 'prātipadikam',
    en: 'Nominal stem, before any case ending',
    hi: 'विभक्ति से रहित मूल शब्द',
    category: WORD,
    note: 'राम, मति, राजन्: the form dictionaries list. कृत्तद्धितसमासाश्च (1.2.46)',
    aliases: ['प्रातिपदिकः']
  },
  {
    key: 'pratyaya',
    sa: 'प्रत्ययः',
    iast: 'pratyayaḥ',
    en: 'Suffix',
    hi: 'शब्द या धातु के बाद लगने वाला प्रत्यय',
    category: WORD,
    note: 'प्रत्ययः (3.1.1) heads the rules up to the end of adhyāya 5.'
  },
  {
    key: 'vibhakti',
    sa: 'विभक्तिः',
    iast: 'vibhaktiḥ',
    en: 'Case (of a noun)',
    hi: 'कारक-चिह्न, विभक्ति',
    category: WORD,
    note: 'Seven, each with three numbers. विभक्तिश्च (1.4.104) covers the verb endings too.'
  },
  {
    key: 'vacana',
    sa: 'वचनम्',
    iast: 'vacanam',
    en: 'Number: singular, dual or plural',
    hi: 'वचन: एक, द्वि या बहु',
    category: WORD
  },
  {
    key: 'purusha',
    sa: 'पुरुषः',
    iast: 'puruṣaḥ',
    en: 'Person (of a verb)',
    hi: 'पुरुष: अन्य, मध्यम या उत्तम',
    category: WORD
  },
  {
    key: 'linga',
    sa: 'लिङ्गम्',
    iast: 'liṅgam',
    en: 'Grammatical gender',
    hi: 'लिंग: पुं, स्त्री या नपुंसक',
    category: WORD
  },

  // ── Samāsas ────────────────────────────────────────────────────────────────────────────────
  {
    key: 'samasa',
    sa: 'समासः',
    iast: 'samāsaḥ',
    en: 'Compound: several words joined into one',
    hi: 'समास: कई पदों का एक पद बनना',
    category: SAMASA,
    note: 'The members drop their case endings: राज्ञः पुरुषः → राजपुरुषः. समर्थः पदविधिः (2.1.1)'
  },
  {
    key: 'tatpurusha',
    sa: 'तत्पुरुषः',
    iast: 'tatpuruṣaḥ',
    en: 'Determinative: the first member qualifies the last by a case',
    hi: 'उत्तरपद प्रधान, पूर्वपद में विभक्ति का लोप',
    category: SAMASA,
    note: 'राजपुरुषः = राज्ञः पुरुषः “the king’s man”. तत्पुरुषः (2.1.22)'
  },
  {
    key: 'karmadharaya',
    sa: 'कर्मधारयः',
    iast: 'karmadhārayaḥ',
    en: 'Descriptive: both members name the same thing',
    hi: 'विशेषण और विशेष्य का समास',
    category: SAMASA,
    note: 'नीलोत्पलम् = नीलम् उत्पलम् “blue lotus”. A kind of tatpuruṣa (1.2.42).'
  },
  {
    key: 'dvigu',
    sa: 'द्विगुः',
    iast: 'dviguḥ',
    en: 'Numeral: the first member is a number',
    hi: 'संख्या पूर्वपद वाला समास',
    category: SAMASA,
    note: 'त्रिलोकी = त्रयाणां लोकानां समाहारः. सङ्ख्यापूर्वो द्विगुः (2.1.52)'
  },
  {
    key: 'bahuvrihi',
    sa: 'बहुव्रीहिः',
    iast: 'bahuvrīhiḥ',
    en: 'Possessive: describes something outside the compound',
    hi: 'अन्य पद प्रधान',
    category: SAMASA,
    note: 'पीताम्बरः “whose garment is yellow”, Viṣṇu. अनेकमन्यपदार्थे (2.2.24)'
  },
  {
    key: 'dvandva',
    sa: 'द्वन्द्वः',
    iast: 'dvandvaḥ',
    en: 'Copulative: the members are joined by “and”',
    hi: 'दोनों पद प्रधान (और)',
    category: SAMASA,
    note: 'रामलक्ष्मणौ = रामः च लक्ष्मणः च. चार्थे द्वन्द्वः (2.2.29)',
    aliases: ['इतरेतरद्वन्द्वः']
  },
  {
    key: 'samahara-dvandva',
    sa: 'समाहारद्वन्द्वः',
    iast: 'samāhāradvandvaḥ',
    en: 'Collective: “and” taken as one group, neuter singular',
    hi: 'समूह का बोध, नपुंसकलिंग एकवचन',
    category: SAMASA,
    note: 'पाणिपादम् “hands and feet”. द्वन्द्वश्च प्राणितूर्यसेनाङ्गानाम् (2.4.2)'
  },
  {
    key: 'avyayibhava',
    sa: 'अव्ययीभावः',
    iast: 'avyayībhāvaḥ',
    en: 'Adverbial: an indeclinable leads and the whole is one',
    hi: 'पूर्वपद (अव्यय) प्रधान, पूरा पद अव्यय',
    category: SAMASA,
    note: 'यथाशक्ति “according to one’s power”, उपकृष्णम् “near Kṛṣṇa”. अव्ययीभावः (2.1.5)'
  },

  // ── Kṛt suffixes ───────────────────────────────────────────────────────────────────────────
  {
    key: 'shatr',
    sa: 'शतृ',
    iast: 'śatṛ',
    en: 'Present active participle (“doing”)',
    hi: 'वर्तमान कृदन्त, परस्मैपद (करता हुआ)',
    category: KRT,
    note: 'गम् → गच्छत् “going”. लटः शतृशानचावप्रथमासमानाधिकरणे (3.2.124)'
  },
  {
    key: 'shanac',
    sa: 'शानच्',
    iast: 'śānac',
    en: 'Present middle participle (“doing”)',
    hi: 'वर्तमान कृदन्त, आत्मनेपद (करता हुआ)',
    category: KRT,
    note: 'एध् → एधमान “growing”. Also passive: क्रियमाण “being done”.'
  },
  {
    key: 'shanac-karmani',
    sa: 'शानच् (कर्मणि)',
    iast: 'śānac (karmaṇi)',
    en: 'Present passive participle (“being done”)',
    hi: 'वर्तमान कृदन्त, कर्मवाच्य (किया जाता हुआ)',
    category: KRT,
    note: 'कृ → क्रियमाण “being done”.',
    aliases: ['शानच् कर्मणि']
  },
  {
    key: 'shatr-lrt',
    sa: 'शतृ (लृट्)',
    iast: 'śatṛ (lṛṭ)',
    en: 'Future active participle (“about to do”)',
    hi: 'भविष्यत् कृदन्त, परस्मैपद (जो करने वाला है)',
    category: KRT,
    note: 'कृ → करिष्यत्. लृटः सद्वा (3.3.14)',
    // Heritage's name for it.
    aliases: ['लुटादेश पर', 'शतृ लृट्']
  },
  {
    key: 'shanac-lrt',
    sa: 'शानच् (लृट्)',
    iast: 'śānac (lṛṭ)',
    en: 'Future middle or passive participle (“about to do / be done”)',
    hi: 'भविष्यत् कृदन्त, आत्मनेपद (जो करने वाला है)',
    category: KRT,
    note: 'कृ → करिष्यमाण. लृटः सद्वा (3.3.14)',
    aliases: ['लुटादेश आत्म', 'शानच् लृट्']
  },
  {
    key: 'kta',
    sa: 'क्त',
    iast: 'kta',
    en: 'Past passive participle (“done”)',
    hi: 'भूतकालिक कृदन्त, कर्म में (किया हुआ)',
    category: KRT,
    note: 'कृ → कृत “done”; of going and intransitive roots also active: गत “gone”.'
  },
  {
    key: 'ktavatu',
    sa: 'क्तवतु',
    iast: 'ktavatu',
    en: 'Past active participle (“having done”)',
    hi: 'भूतकालिक कृदन्त, कर्ता में (जिसने किया)',
    category: KRT,
    note: 'कृ → कृतवत्: सः कृतवान् “he did”. क्तक्तवतू निष्ठा (1.1.26)',
    aliases: ['क्तवत्']
  },
  {
    key: 'tavyat',
    sa: 'तव्यत्',
    iast: 'tavyat',
    en: 'Gerundive (“to be done, must be done”)',
    hi: 'विध्यर्थक कृदन्त (करने योग्य, करना चाहिए)',
    category: KRT,
    note: 'कृ → कर्तव्य. तव्यत्तव्यानीयरः (3.1.96)',
    aliases: ['तव्य']
  },
  {
    key: 'aniyar',
    sa: 'अनीयर्',
    iast: 'anīyar',
    en: 'Gerundive (“to be done, worth doing”)',
    hi: 'विध्यर्थक कृदन्त (करने योग्य)',
    category: KRT,
    note: 'कृ → करणीय. तव्यत्तव्यानीयरः (3.1.96)',
    aliases: ['अनीय']
  },
  {
    key: 'yat',
    sa: 'यत्',
    iast: 'yat',
    en: 'Gerundive in य (“to be …”)',
    hi: 'विध्यर्थक कृदन्त (योग्य), अजन्त धातु से',
    category: KRT,
    note: 'Of roots in a vowel: दा → देय “to be given”. अचो यत् (3.1.97)'
  },
  {
    key: 'nyat',
    sa: 'ण्यत्',
    iast: 'ṇyat',
    en: 'Gerundive in य, with vṛddhi',
    hi: 'विध्यर्थक कृदन्त (योग्य), वृद्धि सहित',
    category: KRT,
    note: 'कृ → कार्य “to be done, a task”. ऋहलोर्ण्यत् (3.1.124)'
  },
  {
    key: 'kyap',
    sa: 'क्यप्',
    iast: 'kyap',
    en: 'Gerundive in य, without guṇa',
    hi: 'विध्यर्थक कृदन्त (योग्य), गुण के बिना',
    category: KRT,
    note: 'स्तु → स्तुत्य “to be praised”. एतिस्तुशास्वृदृजुषः क्यप् (3.1.109)'
  },
  {
    key: 'tumun',
    sa: 'तुमुन्',
    iast: 'tumun',
    en: 'Infinitive (“in order to do”)',
    hi: 'हेत्वर्थक कृदन्त (करने के लिए)',
    category: KRT,
    note: 'गम् → गन्तुम्. Indeclinable (3.3.10).',
    aliases: ['तुम्']
  },
  {
    key: 'ktva',
    sa: 'क्त्वा',
    iast: 'ktvā',
    en: 'Absolutive (“having done”)',
    hi: 'पूर्वकालिक कृदन्त (करके)',
    category: KRT,
    note: 'गम् → गत्वा. The earlier of two acts by one agent. समानकर्तृकयोः पूर्वकाले (3.4.21)'
  },
  {
    key: 'lyap',
    sa: 'ल्यप्',
    iast: 'lyap',
    en: 'Absolutive after a prefix (“having done”)',
    hi: 'पूर्वकालिक कृदन्त, उपसर्ग के साथ (करके)',
    category: KRT,
    note: 'आ + गम् → आगम्य, आगत्य. समासेऽनञ्पूर्वे क्त्वो ल्यप् (7.1.37)'
  },
  {
    key: 'lyut',
    sa: 'ल्युट्',
    iast: 'lyuṭ',
    en: 'Action or instrument noun in अन (neuter)',
    hi: 'भाव या करण अर्थ में अन (नपुंसकलिंग)',
    category: KRT,
    note: 'गम् → गमनम् “going”. ल्युट् च (3.3.115)'
  },
  {
    key: 'trc',
    sa: 'तृच्',
    iast: 'tṛc',
    en: 'Agent noun (“doer”)',
    hi: 'कर्ता अर्थ में (करने वाला)',
    category: KRT,
    note: 'कृ → कर्तृ “doer”. ण्वुल्तृचौ (3.1.133)'
  },
  {
    key: 'trn',
    sa: 'तृन्',
    iast: 'tṛn',
    en: 'Agent noun of habit (“one who usually does”)',
    hi: 'स्वभाव अर्थ में कर्ता (करने का आदी)',
    category: KRT,
    note: 'Same shape as तृच्, with a different accent. तृन् (3.2.135)'
  },
  {
    key: 'nvul',
    sa: 'ण्वुल्',
    iast: 'ṇvul',
    en: 'Agent noun in अक (“doer”)',
    hi: 'कर्ता अर्थ में अक (करने वाला)',
    category: KRT,
    note: 'कृ → कारक, पठ् → पाठक “reader”. ण्वुल्तृचौ (3.1.133)'
  },
  {
    key: 'ghan',
    sa: 'घञ्',
    iast: 'ghañ',
    en: 'Action noun in अ (masculine)',
    hi: 'भाव अर्थ में अ (पुंलिंग)',
    category: KRT,
    note: 'पच् → पाकः “cooking”, भू → भावः. भावे (3.3.18)'
  },
  {
    key: 'ktin',
    sa: 'क्तिन्',
    iast: 'ktin',
    en: 'Action noun in ति (feminine)',
    hi: 'भाव अर्थ में ति (स्त्रीलिंग)',
    category: KRT,
    note: 'गम् → गतिः, मन् → मतिः. स्त्रियां क्तिन् (3.3.94)'
  },
  {
    key: 'kvasu',
    sa: 'क्वसु',
    iast: 'kvasu',
    en: 'Perfect active participle (“who has done”)',
    hi: 'परोक्ष भूत कृदन्त, परस्मैपद (जिसने किया)',
    category: KRT,
    note: 'भू → बभूवस् “who has been”. क्वसुश्च (3.2.107)',
    aliases: ['कसु', 'लिडादेश पर']
  },
  {
    key: 'kanac',
    sa: 'कानच्',
    iast: 'kānac',
    en: 'Perfect middle participle (“who has done”)',
    hi: 'परोक्ष भूत कृदन्त, आत्मनेपद',
    category: KRT,
    note: 'कृ → चक्राण. लिटः कानज्वा (3.2.106)',
    aliases: ['लिडादेश आत्म']
  },
  {
    key: 'namul',
    sa: 'णमुल्',
    iast: 'ṇamul',
    en: 'Absolutive of repetition (“doing again and again”)',
    hi: 'बार-बार करते हुए (अव्यय)',
    category: KRT,
    note: 'स्मृ → स्मारं स्मारम् “remembering over and over”. आभीक्ष्ण्ये णमुल् च (3.4.22)'
  },
  {
    key: 'nini',
    sa: 'णिनि',
    iast: 'ṇini',
    en: 'Agent noun of habit in इन्',
    hi: 'स्वभाव अर्थ में इन् (करने वाला)',
    category: KRT,
    note: 'उष्णभोजिन् “who eats (it) hot”. सुप्यजातौ णिनिस्ताच्छील्ये (3.2.78)'
  },
  {
    key: 'ac',
    sa: 'अच्',
    iast: 'ac',
    en: 'Agent or action noun in अ',
    hi: 'कर्ता या भाव अर्थ में अ',
    category: KRT,
    note: 'जि → जयः “victory”. एरच् (3.3.56). As a pratyāhāra, अच् is the set of all vowels.'
  },
  {
    key: 'ap',
    sa: 'अप्',
    iast: 'ap',
    en: 'Action noun in अ, of roots in ॠ or उ',
    hi: 'भाव अर्थ में अ (ॠ, उ अन्त वाली धातु से)',
    category: KRT,
    note: 'स्तु → स्तवः “praise”. ॠदोरप् (3.3.57)'
  },

  // ── Sūtra and Aṣṭādhyāyī ───────────────────────────────────────────────────────────────────
  {
    key: 'ashtadhyayi',
    sa: 'अष्टाध्यायी',
    iast: 'aṣṭādhyāyī',
    en: 'Pāṇini’s grammar “in eight chapters”',
    hi: 'पाणिनि का आठ अध्यायों वाला व्याकरण',
    category: SUTRA,
    note: 'About 4000 sūtras: 8 adhyāyas of 4 pādas each.'
  },
  {
    key: 'adhyaya',
    sa: 'अध्यायः',
    iast: 'adhyāyaḥ',
    en: 'Chapter: one of the eight',
    hi: 'अध्याय (कुल आठ)',
    category: SUTRA,
    note: 'The first number of a reference: 6 in 6.1.77.'
  },
  {
    key: 'pada-quarter',
    sa: 'पादः',
    iast: 'pādaḥ',
    en: 'Quarter: four to a chapter (or to a verse)',
    hi: 'अध्याय (या श्लोक) का चौथा भाग',
    category: SUTRA,
    note: 'The second number of a reference: 1 in 6.1.77.'
  },
  {
    key: 'sutra',
    sa: 'सूत्रम्',
    iast: 'sūtram',
    en: 'Aphorism: a rule in the fewest words',
    hi: 'सूत्र: अत्यन्त संक्षिप्त नियम',
    category: SUTRA,
    note: 'The last number of a reference: 77 in 6.1.77 इको यणचि.',
    aliases: ['सूत्राणि']
  },
  {
    key: 'anuvrtti',
    sa: 'अनुवृत्तिः',
    iast: 'anuvṛttiḥ',
    en: 'Words carried down from earlier sūtras',
    hi: 'पिछले सूत्रों से आने वाले पद',
    category: SUTRA,
    note: 'A sūtra is read with them; without them it often has no verb or subject.'
  },
  {
    key: 'adhikara',
    sa: 'अधिकारः',
    iast: 'adhikāraḥ',
    en: 'Heading rule: governs all that follow, up to a limit',
    hi: 'अधिकार सूत्र: आगे के सूत्रों में चलने वाला शीर्षक',
    category: SUTRA_TYPE,
    note: 'प्रत्ययः (3.1.1) governs up to the end of adhyāya 5.'
  },
  {
    key: 'samjna',
    sa: 'संज्ञा',
    iast: 'saṃjñā',
    en: 'Definition: gives a technical name',
    hi: 'संज्ञा सूत्र: पारिभाषिक नाम देने वाला',
    category: SUTRA_TYPE,
    note: 'वृद्धिरादैच् (1.1.1): आ, ऐ and औ are called वृद्धि.'
  },
  {
    key: 'paribhasha',
    sa: 'परिभाषा',
    iast: 'paribhāṣā',
    en: 'Metarule: how to read or apply other rules',
    hi: 'परिभाषा सूत्र: नियमों को समझने का नियम',
    category: SUTRA_TYPE,
    note: 'विप्रतिषेधे परं कार्यम् (1.4.2): in a conflict the later rule wins.'
  },
  {
    key: 'vidhi',
    sa: 'विधिः',
    iast: 'vidhiḥ',
    en: 'Operation: tells what to do',
    hi: 'विधि सूत्र: कार्य बताने वाला',
    category: SUTRA_TYPE,
    note: 'इको यणचि (6.1.77): इ, उ, ऋ, ऌ become य्, व्, र्, ल् before a vowel.'
  },
  {
    key: 'niyama',
    sa: 'नियमः',
    iast: 'niyamaḥ',
    en: 'Restriction: narrows a rule that already applies',
    hi: 'नियम सूत्र: पहले से प्राप्त कार्य को सीमित करने वाला',
    category: SUTRA_TYPE,
    note: 'पतिः समास एव (1.4.8): पति is called घि only in a compound.',
    aliases: ['नियमाः']
  },
  {
    key: 'atidesha',
    sa: 'अतिदेशः',
    iast: 'atideśaḥ',
    en: 'Extension: treats one thing like another',
    hi: 'अतिदेश सूत्र: एक के धर्म दूसरे में मानना',
    category: SUTRA_TYPE,
    note: 'स्थानिवदादेशोऽनल्विधौ (1.1.56): a substitute behaves like the original.'
  },
  {
    key: 'shivasutrani',
    sa: 'शिवसूत्राणि',
    iast: 'śivasūtrāṇi',
    en: 'The 14 sūtras that list the sounds',
    hi: 'वर्णमाला के 14 सूत्र',
    category: SUTRA,
    note: 'अइउण्, ऋऌक् … हल्: said to be heard from Śiva’s drum. Source of the pratyāhāras.',
    aliases: ['शिवसूत्रम्', 'प्रत्याहारसूत्राणि', 'अक्षरसमाम्नायः']
  },
  {
    key: 'maheshvarasutrani',
    sa: 'माहेश्वरसूत्राणि',
    iast: 'māheśvarasūtrāṇi',
    en: 'Another name of the Śivasūtras',
    hi: 'शिवसूत्रों का दूसरा नाम',
    category: SUTRA,
    note: 'The 14 sūtras that list the sounds, from अइउण् to हल्.',
    aliases: ['माहेश्वरसूत्रम्', 'माहेश्वराणि सूत्राणि']
  },
  {
    key: 'pratyahara',
    sa: 'प्रत्याहारः',
    iast: 'pratyāhāraḥ',
    en: 'Abbreviation for a run of sounds (or suffixes)',
    hi: 'वर्णों (या प्रत्ययों) के समूह का संक्षेप',
    category: SUTRA,
    note: 'First sound + closing marker: अच् = all vowels, हल् = all consonants. आदिरन्त्येन सहेता (1.1.71)',
    aliases: ['प्रत्याहाराः']
  },
  {
    key: 'varttika',
    sa: 'वार्त्तिकम्',
    iast: 'vārttikam',
    en: 'Kātyāyana’s supplement to a sūtra',
    hi: 'सूत्र पर कात्यायन का पूरक नियम',
    category: SUTRA,
    note: 'Handed down in Patañjali’s Mahābhāṣya, which discusses them.',
    aliases: ['वार्तिकम्', 'वार्त्तिकानि', 'वार्तिकानि']
  },
  {
    key: 'dhatuvrttayah',
    sa: 'धातुवृत्तयः',
    iast: 'dhātuvṛttayaḥ',
    en: 'Commentaries on the Dhātupāṭha',
    hi: 'धातुपाठ की व्याख्याएँ',
    category: TEXT,
    note: 'माधवीया, क्षीरतरङ्गिणी and धातुप्रदीपः are the best known.',
    aliases: ['धातुवृत्तिः']
  },
  {
    key: 'vyakhya',
    sa: 'व्याख्या',
    iast: 'vyākhyā',
    en: 'Commentary, explanation',
    hi: 'व्याख्या, टीका',
    category: TEXT,
    aliases: ['व्याख्याः', 'व्याख्यानम्', 'टीका']
  },
  {
    key: 'unadipatha',
    sa: 'उणादिपाठः',
    iast: 'uṇādipāṭhaḥ',
    en: 'Rules for irregular nouns from roots (uṇ etc.)',
    hi: 'उण् आदि प्रत्ययों का पाठ',
    category: TEXT,
    note: 'An appendix to the grammar: कृ + उण् → कारुः “craftsman”.',
    aliases: ['उणादिः', 'उणादयः']
  },
  {
    key: 'linganushasana',
    sa: 'लिङ्गानुशासनम्',
    iast: 'liṅgānuśāsanam',
    en: 'Rules on the gender of nouns',
    hi: 'शब्दों के लिंग के नियम',
    category: TEXT
  },
  {
    key: 'phitsutra',
    sa: 'फिट्सूत्रम्',
    iast: 'phiṭsūtram',
    en: 'Śāntanava’s rules on the accent of stems',
    hi: 'प्रातिपदिकों के स्वर के नियम',
    category: TEXT,
    aliases: ['फिट्सूत्राणि']
  },

  // ── Analysis ───────────────────────────────────────────────────────────────────────────────
  {
    key: 'padaccheda',
    sa: 'पदच्छेदः',
    iast: 'padacchedaḥ',
    en: 'The words separated, with sandhi undone',
    hi: 'सन्धि तोड़कर अलग किए गए पद',
    category: TEXT,
    note: 'Beside a word, 1/1 means case 1, number 1.',
    aliases: ['विच्छेदः', 'सन्धिविच्छेदः']
  },
  {
    key: 'sampurnasutra',
    sa: 'सम्पूर्णसूत्रम्',
    iast: 'sampūrṇasūtram',
    en: 'The sūtra in full, with its carried-down words',
    hi: 'अनुवृत्ति सहित पूरा सूत्र',
    category: TEXT
  },
  {
    key: 'anvaya',
    sa: 'अन्वयः',
    iast: 'anvayaḥ',
    en: 'The words in prose order',
    hi: 'गद्य के क्रम में पद',
    category: TEXT
  },
  {
    key: 'khandanvaya',
    sa: 'खण्डान्वयः',
    iast: 'khaṇḍānvayaḥ',
    en: 'The sentence built up from its verb, each word placed under the word it explains',
    hi: 'क्रिया से आरम्भ कर हर पद को उसके विशेष्य के नीचे रखते हुए अन्वय',
    category: TEXT
  },
  {
    key: 'sandhi',
    sa: 'सन्धिः',
    iast: 'sandhiḥ',
    en: 'Sound change where two sounds meet',
    hi: 'दो वर्णों के मेल से होने वाला परिवर्तन',
    category: TEXT,
    note: 'तथा + एव → तथैव.',
    aliases: ['संधिः']
  },
  {
    key: 'prakriya',
    sa: 'प्रक्रिया',
    iast: 'prakriyā',
    en: 'Derivation of a word, rule by rule',
    hi: 'सूत्रों से शब्द बनने का क्रम',
    category: TEXT,
    aliases: ['रूपसिद्धिः']
  },
  {
    key: 'trishu',
    sa: 'त्रिषु',
    iast: 'triṣu',
    en: 'All three genders (same forms)',
    hi: 'तीनों लिङ्गों में समान रूप',
    category: GENDER,
    note: 'Pronouns such as अस्मद् (I/we) and युष्मद् (you) decline identically in masculine, feminine, and neuter.',
    aliases: ['त्रिलिङ्गम्']
  },
  {
    key: 'kvip',
    sa: 'क्विप्',
    iast: 'kvip',
    en: 'Zero primary suffix (root-noun)',
    hi: 'शून्य कृत् प्रत्यय (धातु-प्रातिपदिक)',
    category: KRT,
    note: 'Completely elided (6.1.67 वेरपृक्तस्य), turning a verbal root directly into a noun stem (e.g. भू, धी, दिश्).',
    aliases: ['क्व्प्']
  },
  {
    key: 'chandas',
    sa: 'छन्दः',
    iast: 'chandaḥ',
    en: 'Verse meter',
    hi: 'पद्य का छन्द',
    category: TEXT,
    note: 'A pattern of light (laghu) and heavy (guru) syllables, or a count of mātrās.',
    aliases: ['छन्दस्', 'वृत्तम्', 'वृत्तानि']
  }
];

/** Trailing punctuation and abbreviation marks: `:`, `।`, `॥`, `॰`, `.`, `,`. */
const TRAILING = /[\s:।॥॰.,;]+$/u;

/** One spelling for look-up: NFC, single spaces, no closing punctuation, final ं as म्. */
function normalize(raw: string): string {
  return raw
    .normalize('NFC')
    .replace(/[\u200B-\u200D\uFEFF]/g, '')
    .replace(/\s+/g, ' ')
    .trim()
    .replace(TRAILING, '')
    .replace(/ं$/u, 'म्')
    .toLowerCase();
}

/** Without the case ending of the citation form: `तत्पुरुषः` → `तत्पुरुष`, `sūtram` → `sūtra`. */
const bare = (s: string) => s.replace(/(?:ः|म्|ḥ)$/u, '').replace(/am$/u, 'a');

/** Exact names win over IAST ones, and both over names without their case ending. */
const INDEX = (() => {
  const map = new Map<string, GrammarTermInfo>();
  const add = (name: string, t: GrammarTermInfo) => {
    if (name && !map.has(name)) map.set(name, t);
  };
  const entries = TERMS.map(({ aliases = [], ...info }) => ({ info, aliases }));
  for (const { info } of entries) add(normalize(info.sa), info);
  for (const { info, aliases } of entries) for (const a of aliases) add(normalize(a), info);
  for (const { info } of entries) if (info.iast) add(normalize(info.iast), info);
  for (const { info, aliases } of entries)
    for (const name of [info.sa, info.iast ?? '', ...aliases]) add(bare(normalize(name)), info);
  return map;
})();

/**
 * The glossary entry of a term as the site prints it: `प्रथमा`, `प्रथम॰`, `गणः १`, `लट्लकारः`,
 * `पुमान्`, `adhyāya`, or the Dhātupāṭha's `P` / `A` / `U`. A bare number is a gaṇa.
 */
export function lookupGrammarTerm(raw: string): GrammarTermInfo | undefined {
  const name = normalize(raw);
  return INDEX.get(name) ?? INDEX.get(bare(name));
}

/** Every entry, in teaching order. */
export const GRAMMAR_TERMS: readonly GrammarTermInfo[] = TERMS;
