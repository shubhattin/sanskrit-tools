// Devanagari names for the grammatical categories the vidyut API uses as ids.
import type {
  LakaraId,
  PadaInfo,
  LingaId,
  PadaId,
  PrayogaId,
  PurushaId,
  SamasaKind,
  SanadiId,
  VacanaId,
  VibhaktiId
} from './api';

export const LAKARAS: { id: LakaraId; label: string; hint: string }[] = [
  { id: 'lat', label: 'लट्', hint: 'present' },
  { id: 'lit', label: 'लिट्', hint: 'perfect' },
  { id: 'lut', label: 'लुट्', hint: 'periphrastic future' },
  { id: 'lrt', label: 'लृट्', hint: 'simple future' },
  { id: 'lot', label: 'लोट्', hint: 'imperative' },
  { id: 'lan', label: 'लङ्', hint: 'imperfect' },
  { id: 'vidhi_lin', label: 'विधिलिङ्', hint: 'optative' },
  { id: 'ashir_lin', label: 'आशीर्लिङ्', hint: 'benedictive' },
  { id: 'lun', label: 'लुङ्', hint: 'aorist' },
  { id: 'lrn', label: 'लृङ्', hint: 'conditional' }
];
export const LAKARA_LABEL = Object.fromEntries(LAKARAS.map((l) => [l.id, l.label])) as Record<
  LakaraId,
  string
>;

export const PRAYOGAS: { id: PrayogaId; label: string; hint: string }[] = [
  { id: 'kartari', label: 'कर्तरि', hint: 'active' },
  { id: 'karmani', label: 'कर्मणि', hint: 'passive' },
  { id: 'bhave', label: 'भावे', hint: 'impersonal' }
];

export const PADA_LABEL: Record<PadaId, string> = {
  parasmaipada: 'परस्मैपदम्',
  atmanepada: 'आत्मनेपदम्'
};

export const PURUSHAS: { id: PurushaId; label: string }[] = [
  { id: 'prathama', label: 'प्रथमपुरुषः' },
  { id: 'madhyama', label: 'मध्यमपुरुषः' },
  { id: 'uttama', label: 'उत्तमपुरुषः' }
];

export const VACANAS: { id: VacanaId; label: string }[] = [
  { id: 'eka', label: 'एकवचनम्' },
  { id: 'dvi', label: 'द्विवचनम्' },
  { id: 'bahu', label: 'बहुवचनम्' }
];

export const VIBHAKTIS: { id: VibhaktiId; label: string }[] = [
  { id: 'prathama', label: 'प्रथमा' },
  { id: 'dvitiya', label: 'द्वितीया' },
  { id: 'trtiya', label: 'तृतीया' },
  { id: 'caturthi', label: 'चतुर्थी' },
  { id: 'panchami', label: 'पञ्चमी' },
  { id: 'sasthi', label: 'षष्ठी' },
  { id: 'saptami', label: 'सप्तमी' },
  { id: 'sambodhana', label: 'सम्बोधनम्' }
];

export const LINGAS: { id: LingaId; label: string; short: string }[] = [
  { id: 'pum', label: 'पुंलिङ्गम्', short: 'पुं' },
  { id: 'stri', label: 'स्त्रीलिङ्गम्', short: 'स्त्री' },
  { id: 'napumsaka', label: 'नपुंसकलिङ्गम्', short: 'नपुं' }
];
export const LINGA_LABEL = Object.fromEntries(LINGAS.map((l) => [l.id, l.label])) as Record<
  LingaId,
  string
>;

export const SANADIS: { id: SanadiId; label: string; hint: string }[] = [
  { id: 'nic', label: 'णिच्', hint: 'causative' },
  { id: 'san', label: 'सन्', hint: 'desiderative' },
  { id: 'yan', label: 'यङ्', hint: 'intensive' },
  { id: 'yan_luk', label: 'यङ्लुक्', hint: 'intensive' }
];
export const SANADI_LABEL = Object.fromEntries(SANADIS.map((s) => [s.id, s.label])) as Record<
  SanadiId,
  string
>;

export const UPASARGAS = [
  'प्र',
  'परा',
  'अप',
  'सम्',
  'अनु',
  'अव',
  'निस्',
  'निर्',
  'दुस्',
  'दुर्',
  'वि',
  'आङ्',
  'नि',
  'अधि',
  'अपि',
  'अति',
  'सु',
  'उद्',
  'अभि',
  'प्रति',
  'परि',
  'उप'
] as const;

export const SAMASAS: { id: SamasaKind; label: string; hint: string }[] = [
  { id: 'tatpurusha', label: 'तत्पुरुषः', hint: 'determinative' },
  { id: 'karmadharaya', label: 'कर्मधारयः', hint: 'descriptive' },
  { id: 'dvigu', label: 'द्विगुः', hint: 'numeral' },
  { id: 'bahuvrihi', label: 'बहुव्रीहिः', hint: 'possessive' },
  { id: 'dvandva', label: 'द्वन्द्वः', hint: 'copulative' },
  { id: 'samahara_dvandva', label: 'समाहारद्वन्द्वः', hint: 'collective' },
  { id: 'avyayibhava', label: 'अव्ययीभावः', hint: 'adverbial' }
];

export const GANAS = [
  'भ्वादिः',
  'अदादिः',
  'जुहोत्यादिः',
  'दिवादिः',
  'स्वादिः',
  'तुदादिः',
  'रुधादिः',
  'तनादिः',
  'क्र्यादिः',
  'चुरादिः'
] as const;

const DIGITS = '०१२३४५६७८९';
/** 12 → १२ */
export function devaNum(n: number | string): string {
  return String(n).replace(/[0-9]/g, (d) => DIGITS[Number(d)]!);
}

/** Site Dhātupāṭha number → vidyut code: `1.10` → `01.0010`. Keeps URLs stable (TanStack Router
 * would read `?code=1.10` as the number 1.1). */
export function padCode(number: string): string {
  const [g, n] = number.split('.');
  return `${(g ?? '').padStart(2, '0')}.${(n ?? '').padStart(4, '0')}`;
}

const VACANA_SHORT: Record<VacanaId, string> = { eka: 'एक॰', dvi: 'द्वि॰', bahu: 'बहु॰' };
const PURUSHA_SHORT: Record<PurushaId, string> = {
  prathama: 'प्रथम॰',
  madhyama: 'मध्यम॰',
  uttama: 'उत्तम॰'
};
const VIBHAKTI_LABEL = Object.fromEntries(VIBHAKTIS.map((v) => [v.id, v.label])) as Record<
  VibhaktiId,
  string
>;
const LINGA_SHORT = Object.fromEntries(LINGAS.map((l) => [l.id, l.short])) as Record<
  LingaId,
  string
>;

/** A word's stem with its kṛt origin: `उद्भवन (उद्भू + ल्युट्)`. */
export function padaLemma(a: PadaInfo): string {
  return a.dhatu && a.krt ? `${a.lemma} (${a.dhatu} + ${a.krt})` : a.lemma;
}

/** A form's grammar in brief: `नपुं प्रथमा एक॰`, `लट् प्रथम॰ एक॰`, `अव्ययम्`. */
export function padaTags(a: PadaInfo): string {
  if (a.kind === 'avyaya') return 'अव्ययम्';
  if (a.kind === 'tinanta')
    return [
      a.lakara ? LAKARA_LABEL[a.lakara] : null,
      a.purusha ? PURUSHA_SHORT[a.purusha] : null,
      a.vacana ? VACANA_SHORT[a.vacana] : null,
      a.prayoga && a.prayoga !== 'kartari' ? PRAYOGAS.find((p) => p.id === a.prayoga)?.label : null
    ]
      .filter(Boolean)
      .join(' ');
  return [
    a.linga ? LINGA_SHORT[a.linga] : null,
    a.vibhakti ? VIBHAKTI_LABEL[a.vibhakti] : null,
    a.vacana ? VACANA_SHORT[a.vacana] : null
  ]
    .filter(Boolean)
    .join(' ');
}

/* ───────────────────────── Grammar in plain words ───────────────────────── */

/** One feature of a word, for reading: its everyday Sanskrit name, what it means, and the term the
 * glossary explains. */
export interface PadaFeature {
  /** Key for the glossary (`लट्`, `पञ्चमी`). */
  term: string;
  /** `वर्तमानकालः`, `पञ्चमी विभक्तिः`. */
  sa: string;
  en: string;
  hi: string;
}

const LAKARA_PLAIN: Record<LakaraId, Omit<PadaFeature, 'term'>> = {
  lat: { sa: 'वर्तमानकालः', en: 'present', hi: 'वर्तमान काल' },
  lit: { sa: 'परोक्षभूतकालः', en: 'past, long ago (perfect)', hi: 'भूतकाल (परोक्ष)' },
  lut: { sa: 'अनद्यतनभविष्यत्कालः', en: 'future, not today', hi: 'भविष्यत् काल (आज का नहीं)' },
  lrt: { sa: 'भविष्यत्कालः', en: 'future', hi: 'भविष्यत् काल' },
  lot: { sa: 'आज्ञार्थः', en: 'command, “let …”', hi: 'आज्ञा, प्रार्थना' },
  lan: { sa: 'भूतकालः (अनद्यतनः)', en: 'past, not today', hi: 'भूतकाल (आज का नहीं)' },
  vidhi_lin: { sa: 'विध्यर्थः', en: '“should, may, would”', hi: '“चाहिए”, विधि' },
  ashir_lin: { sa: 'आशीर्वादः', en: 'blessing, “may …”', hi: 'आशीर्वाद' },
  lun: { sa: 'भूतकालः (सामान्यः)', en: 'past (aorist)', hi: 'भूतकाल (सामान्य)' },
  lrn: { sa: 'सङ्केतार्थः', en: '“would have …, if”', hi: '“यदि … तो होता”' }
};

const VIBHAKTI_PLAIN: Record<VibhaktiId, Omit<PadaFeature, 'term'>> = {
  prathama: { sa: 'प्रथमा विभक्तिः', en: 'who / what (subject)', hi: 'कर्ता: “ने”, कौन' },
  dvitiya: { sa: 'द्वितीया विभक्तिः', en: 'whom / what (object), to', hi: 'कर्म: “को”' },
  trtiya: { sa: 'तृतीया विभक्तिः', en: 'by, with, through', hi: 'करण: “से, के द्वारा”' },
  caturthi: { sa: 'चतुर्थी विभक्तिः', en: 'for, to', hi: 'सम्प्रदान: “के लिए”' },
  panchami: { sa: 'पञ्चमी विभक्तिः', en: 'from, because of', hi: 'अपादान: “से” (अलग होना)' },
  sasthi: { sa: 'षष्ठी विभक्तिः', en: 'of, ’s', hi: 'सम्बन्ध: “का, के, की”' },
  saptami: { sa: 'सप्तमी विभक्तिः', en: 'in, on, at, when', hi: 'अधिकरण: “में, पर”' },
  sambodhana: { sa: 'सम्बोधनम्', en: 'calling: “O …!”', hi: 'सम्बोधन: “हे …!”' }
};

const LINGA_PLAIN: Record<LingaId, Omit<PadaFeature, 'term'>> = {
  pum: { sa: 'पुंलिङ्गम्', en: 'masculine', hi: 'पुल्लिंग' },
  stri: { sa: 'स्त्रीलिङ्गम्', en: 'feminine', hi: 'स्त्रीलिंग' },
  napumsaka: { sa: 'नपुंसकलिङ्गम्', en: 'neuter', hi: 'नपुंसकलिंग' }
};

const VACANA_PLAIN: Record<VacanaId, Omit<PadaFeature, 'term'>> = {
  eka: { sa: 'एकवचनम्', en: 'one', hi: 'एकवचन' },
  dvi: { sa: 'द्विवचनम्', en: 'two', hi: 'द्विवचन' },
  bahu: { sa: 'बहुवचनम्', en: 'many', hi: 'बहुवचन' }
};

const PERSON: Record<PurushaId, Record<VacanaId, { en: string; hi: string }>> = {
  prathama: {
    eka: { en: 'he, she, it', hi: 'वह' },
    dvi: { en: 'they two', hi: 'वे दोनों' },
    bahu: { en: 'they', hi: 'वे' }
  },
  madhyama: {
    eka: { en: 'you', hi: 'तू, तुम' },
    dvi: { en: 'you two', hi: 'तुम दोनों' },
    bahu: { en: 'you all', hi: 'तुम सब' }
  },
  uttama: {
    eka: { en: 'I', hi: 'मैं' },
    dvi: { en: 'we two', hi: 'हम दोनों' },
    bahu: { en: 'we', hi: 'हम' }
  }
};

const PURUSHA_LABEL = Object.fromEntries(PURUSHAS.map((p) => [p.id, p.label])) as Record<
  PurushaId,
  string
>;
const VACANA_LABEL = Object.fromEntries(VACANAS.map((v) => [v.id, v.label])) as Record<
  VacanaId,
  string
>;

/** A word's grammar spelled out: `वर्तमानकालः` present · `प्रथमपुरुषः` he, she, it · `एकवचनम्` one. */
export function padaFeatures(a: PadaInfo): PadaFeature[] {
  const out: PadaFeature[] = [];
  if (a.kind === 'avyaya') {
    return [{ term: 'अव्ययम्', sa: 'अव्ययम्', en: 'never changes its form', hi: 'जिसका रूप नहीं बदलता' }];
  }
  if (a.kind === 'tinanta') {
    if (a.lakara) out.push({ term: LAKARA_LABEL[a.lakara], ...LAKARA_PLAIN[a.lakara] });
    if (a.purusha) {
      const who = PERSON[a.purusha][a.vacana ?? 'eka'];
      out.push({ term: PURUSHA_LABEL[a.purusha], sa: PURUSHA_LABEL[a.purusha], ...who });
    }
    if (a.vacana) out.push({ term: VACANA_LABEL[a.vacana], ...VACANA_PLAIN[a.vacana] });
    if (a.prayoga === 'karmani')
      out.push({ term: 'कर्मणि', sa: 'कर्मणि प्रयोगः', en: 'passive', hi: 'कर्मवाच्य' });
    if (a.prayoga === 'bhave')
      out.push({ term: 'भावे', sa: 'भावे प्रयोगः', en: 'impersonal', hi: 'भाववाच्य' });
    return out;
  }
  if (a.vibhakti) out.push({ term: VIBHAKTI_LABEL[a.vibhakti], ...VIBHAKTI_PLAIN[a.vibhakti] });
  if (a.vacana) out.push({ term: VACANA_LABEL[a.vacana], ...VACANA_PLAIN[a.vacana] });
  if (a.linga) out.push({ term: LINGA_LABEL[a.linga], ...LINGA_PLAIN[a.linga] });
  return out;
}

/** The same on one line: `वर्तमानकालः · प्रथमपुरुषः · एकवचनम्`. */
export function padaPlain(a: PadaInfo): string {
  return padaFeatures(a)
    .map((f) => f.sa)
    .join(' · ');
}

/** Whether a kṛdanta's origin says something: an intensive root behind an ordinary word (मामक from
 * मच् + यङ्लुक्) is a feat of the grammar, not where the word comes from. */
export function showsOrigin(a: PadaInfo): boolean {
  return !!a.dhatu && !!a.krt && !a.dhatu.includes('यङ्');
}
