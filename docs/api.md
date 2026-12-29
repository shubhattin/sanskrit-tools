# HTTP API contract (Rust axum, `/api/*`)

Dev: axum listens on `http://127.0.0.1:5780`; the Vite dev server proxies `/api` there.
All responses are JSON. Errors: `{ "error": string }` with a 4xx/5xx status.

Machine-readable spec: `frontend/openapi/schema.json` (utoipa, served from the
same `#[utoipa::path]` handlers — no drift by construction). Regenerate after
any route change with `bash scripts/sync-api.sh`; the frontend consumes only
the generated client in `frontend/src/lib/api/generated/`, with narrow
facades in `frontend/src/lib/api/types.ts`. `bun run check` fails if the
generated client is stale.

## Types

```ts
type DictKind = 'lexicon' | 'thesaurus' | 'dhatu_work' | 'sutra_commentary' | 'concordance';
type Lang = 'sa' | 'en' | 'hi' | 'kn' | 'ta';

interface Dictionary {
  id: number;
  slug: string;            // 'mw', 'apte', 'vacaspatyam', 'kashika', ...
  name: string;            // 'Monier-Williams Sanskrit-English Dictionary'
  short_name: string;      // 'MW'
  kind: DictKind;
  src_lang: Lang;
  tgt_lang: Lang;
  description: string | null;
  attribution: string | null;
  entry_count: number;
  sort_order: number;
}

interface Entry {
  id: number;
  dictionary_id: number;
  seq: number;              // book order inside its dictionary (0-based)
  headword: string;         // Devanagari; Latin only in English→Sanskrit works (src_lang 'en')
  // Each sense is a sanitized HTML fragment. Allowed tags: b, i, br, small, sup, sub,
  // span.page (page ref), span.ref (citation), span.sa (Devanagari run in Latin text),
  // span.lost[title] (◌ for a glyph lost in the source),
  // a[data-q] (cross reference: navigate to search with q=<data-q>, value is Devanagari),
  // a[href] (http/https external reference, e.g. sanskritsahitya.org prayoga citations).
  senses: string[];
  // Structured extras (synonym sets, RV location, ...), mostly the parsed form of what `senses`
  // prints; the UI shows only the rest (`frontend/src/components/dict/entry-data.tsx`).
  data: Record<string, unknown> | null;
  sutra_id: string | null;  // '1.1.001'
  dhatu_id: number | null;
}

interface EntryHit extends Entry {
  // exact: the headword, in any spelling (the one typed first); form: stem / root of the form, or another
  // ending; fuzzy: near spelling or same loose key. See "Spelling variants" below.
  match: 'exact' | 'form' | 'prefix' | 'fuzzy' | 'fulltext';
  snippet: string | null;   // fulltext mode: HTML with <mark>…</mark>
}

interface DictionaryHits {
  dictionary: Dictionary;
  entries: EntryHit[];
  total: number;            // hits in this dictionary (entries may be truncated)
}

interface FormAnalysis {     // inflected form → stem / root (inflection tables), once per stem however spelled
  form: string;              // Devanagari
  lemma: string;             // stem (declension) or root (conjugation)
  root: string | null;       // verbal root of a kṛdanta stem (गत → गम्)
  analysis: string;          // e.g. 'पुमान् · तृतीया · एकः; नपुंसकम् · तृतीया · एकः'
  source: ParadigmSource;
  paradigm_ids: number[];    // tables containing the form (first = primary)
  cells: number[][];         // cell numbers of the form, parallel to paradigm_ids
}

// ashtadhyayi_shabda: curated declensions of ashtadhyayi.com; heritage_*: Sanskrit Heritage
type ParadigmSource = 'ashtadhyayi_shabda' | 'heritage_decl' | 'heritage_kridanta' | 'heritage_conj';

interface ParadigmSummary { id: number; source: ParadigmSource; lemma: string; root: string | null;
  label: string | null; }   // label: gender (पुमान्/स्त्रीः/नपुंसकम्) or 'गणः १'
// ashtadhyayi_shabda: त्रिषु for अस्मद् / युष्मद्; when a stem has several tables of one gender, the gender is
// followed by a meaning ('पुमान् · अधस्तात्', 'पुमान् · अधरोष्ठमात्रम्'). The table's own label is always the bare gender.

// Cells are numbered 0,1,2,… row-major across `tables` in order; each list item is one cell.
type ParadigmTable =
  | { group: string | null; title: string | null; label: string | null;
      cols: string[]; rows: { label: string; cells: string[][] }[];    // a cell may hold 0..n forms
      note?: ParadigmNote }                                            // ashtadhyayi_shabda only
  | { group: string | null; title: string | null;
      list: { label: string; text: string; forms: string[] }[] };     // kṛdanta / avyaya lists
// What ashtadhyayi.com says about the word. A field is absent when the source has nothing.
interface ParadigmNote {
  artha?: string; artha_hi?: string; artha_en?: string;    // meanings, plain text
  vyutpatti?: string; notes?: string; info?: string;       // HTML with the tags of `senses`
  sk?: number[]; lsk?: number[];                           // Siddhānta- / Laghukaumudī numbers
  rules?: string[];          // sūtras and saṃjñās the forms depend on ('न भूसुधियोः', 'घि')
}
interface Paradigm extends ParadigmSummary { tables: ParadigmTable[]; }
// Conjugations: `group` = derivation (अप्रत्ययान्तधातु, णिच्, सन्, यङ्, कृदन्त, अव्यय …),
// `title` = lakāra (लट्, लङ् …), `label` = voice (परस्मैपदे / आत्मनेपदे / कर्मणि).

interface SearchResponse {
  query: string;
  slp1: string[];            // SLP1 candidate keys the query was interpreted as
  mode: 'sa' | 'en';
  groups: DictionaryHits[];  // ordered by dictionary sort_order
  forms: FormAnalysis[];     // by the inflection tables, curated ashtadhyayi_shabda first
  vidyut_forms: PadaInfo[];  // by vidyut's kosha, likeliest first, max 24 (PadaInfo: see "Vidyut" types below);
                             // [] in 'en' mode, with forms=0 and for a query of several words
  did_you_mean: string[];    // Devanagari headwords when nothing exact was found
}

interface Suggestion { headword: string; slp1: string;
  count: number; }           // entries under the headword in all its spellings

interface BrowseItem { id: number; seq: number; headword: string; }

interface Sutra { id: string; adhyaya: number; pada: number; num: number; text: string; }
interface SutraDetail { sutra: Sutra; prev: string | null; next: string | null;
  commentaries: { dictionary: Dictionary; entries: Entry[] }[]; }

interface Dhatu {
  id: number; number: string;        // '01.0001' (gaṇa.index; the codes of vidyut and ashtadhyayi.com)
  upadesha: string; root: string; artha: string;
  gana: number; pada: string | null; it: string | null; extra: string | null;
}
interface DhatuDetail { dhatu: Dhatu; works: { dictionary: Dictionary; entries: Entry[] }[]; }
```

## Endpoints

| Method | Path | Query | Response |
|---|---|---|---|
| GET | `/api/dictionaries` | – | `Dictionary[]` |
| GET | `/api/search` | `q` (required), `mode`=`sa`\|`en` (default `sa`), `dicts`=comma slugs (optional), `limit` per dict (default 20, max 100), `forms`=`0` to skip inflected-form analysis, tables and kosha (default on; ending variants like ज्ञानम् ↔ ज्ञान still match) | `SearchResponse` |
| GET | `/api/suggest` | `q`, `limit` (default 12, max 50) | `Suggestion[]` (prefix autocomplete, one per word: its spellings are merged) |
| GET | `/api/words/find` | `q` (required), and the options of [Words by akṣara](#words-by-akṣara-apiwordsfind) | `FindWordsResponse` |
| GET | `/api/entries/{id}` | – | `{ entry: Entry, dictionary: Dictionary }` |
| GET | `/api/dictionaries/{slug}/browse` | `seq` (center, default 0), `before` (default 15), `after` (default 30); or `q` to jump to a headword (as typed, else in another spelling, else loosely equal or starting with it) | `{ dictionary: Dictionary, items: BrowseItem[], center: number }` (`center` = seq jumped to) |
| GET | `/api/sutras` | `q` optional (number prefix like `1.1` or text); `all=1` for the whole list (q ignored) | `Sutra[]` (max 200 unless `all=1`) |
| GET | `/api/sutras/{id}` | – | `SutraDetail` |
| GET | `/api/dhatus` | `q` optional, `gana` optional | `Dhatu[]` (whole list, ≤ 2,259) |
| GET | `/api/dhatus/{id}` | – | `DhatuDetail` |
| GET | `/api/paradigms` | `q` (stem or root, any script) | `ParadigmSummary[]` (stem's declensions, curated `ashtadhyayi_shabda` first, then Heritage; for a root also its conjugation and all kṛdanta stems; max 300) |
| GET | `/api/paradigms/{id}` | – | `Paradigm` |

Search input may be Devanagari, IAST, Harvard-Kyoto, ITRANS, SLP1 or lipilekhika "Normal";
the server normalizes it. `mode=en` runs English full-text over Sanskrit→English lexicons and
English headwords (computer terms, Apte / Monier-Williams / Borooah English→Sanskrit).
In `en` mode English→Sanskrit works come first and an exact English headword ranks highest.

Spelling variants (`src/translit.rs`): works spell one word in several ways, so search, suggest,
browse, `/api/paradigms` and `/api/dhatus` look all of them up.
- Same word (`spellings`): final म् / ं (समम्, समं); anusvāra or the nasal of the class before a stop or
  nasal (संचार, सञ्चार; संन्यास, सन्न्यास); a consonant doubled after र् (धर्म, धर्म्म; अर्ध, अर्द्ध); visarga or a
  doubled sibilant (दुःसह, दुस्सह); छ / च्छ after a vowel (परिछेद, परिच्छेद). At most 64 per key; a long
  compound with more is tried in the styles of the works (all its nasals alike, …). They match as
  `exact`, after the spelling typed.
- Near spellings (`near_spellings`): त्त्व / त्व, त्त्र / त्र, ज्ज्व / ज्व (तत्त्व, तत्व); visarga dropped before
  sibilant + stop (दुःस्थ, दुस्थ); ःख / ष्ख, ःप / ष्प (दुःख, दुष्ख); ळ as ड or ल. They match as `fuzzy`, after
  the inflected forms.
- Typing: `ṁ`, `m̐`, ँ and ꣳ are anusvāra (in an upadeśa like एधँ, ँ is also read as the mark it is);
  a nasal typed for another class is put right (`shankara`, `panca`, `samhita`) and an initial `sam` before
  y r l v also read as सं (`samyoga`). The keys so found are in `slp1`; the spelling variants are not.

Inflected forms: every one-word Sanskrit search looks the word up in the inflection tables (`forms`)
and in vidyut's kosha (`vidyut_forms`) in parallel; the stems and roots of both (for a prefixed root
also the root joined to its upasargas) are searched as `match: 'form'` hits. The kosha also reads a
word whose end was changed by sandhi (रामो → रामः), and for plain ASCII without an analysis as typed it
tries the spellings it can stand for (`adraksham` → अद्राक्षम्: vowel length, retroflexes, ṣ, ṛ, nasals).

## Words by akṣara (`/api/words/find`)

Common words that show a varṇa, akṣara or syllable, for those who learn the script (Akshara). Public.
Code: `src/routes/words.rs`; the MCP tool `find_words_by_akshara` is the same search.

| Query | Default | |
|---|---|---|
| `q` | required | The target in Devanagari (अ, का, ङ, क्ष, कॢ) or SLP1 (ASCII is always read as SLP1: `Na` = ङ). Max 30 characters, else 400. |
| `mode` | `prefer_prefix` | `prefer_prefix`: words that start with the target; if there are fewer than min(`limit`, 8), words that have it elsewhere follow. For targets that start with ङ ञ ण ळ, and halanta ones (क्), anywhere at once, as hardly any word starts with them. `prefix`: only at the start. `contains`: anywhere. |
| `allow_conjunct` | `true` for ङ ञ ण ळ and halanta targets, else `false` | `false`: the exact sounds, so क (`ka`) finds कमल but not काक, किरण or क्रम. `true`: without the inherent अ, so ङ finds गङ्गा. |
| `exclude_jnya` | `true` for ञ, else `false` | Leave out words that have ञ only in ज्ञ, where it cannot be seen. |
| `dicts` | tier 1 | Comma-separated slugs to search instead; an unknown one is a 400. |
| `min_len`, `max_len` | 2, 14 | Length in SLP1 letters (clamped to 1–30, 2–40). |
| `limit` | 25 | 1–60. |
| `with_nominative` | `true` | Fill `nominatives`. |

```ts
interface FindWordsResponse {
  query: string;
  slp1: string;                   // the target
  effective_mode: string;         // 'prefix' | 'contains' | 'prefix+contains'
  tier_used: string;              // 'tier1' | 'tier1+tier2' | 'custom' (`dicts` given)
  total_candidates: number;       // matching headword keys (spelling variants counted apart)
  words: WordCandidate[];         // best first
}

interface WordCandidate {
  stem: string;                   // Devanagari, class nasals: अङ्क, not अंक (अंक only for the target अं)
  slp1: string;
  nominatives: NominativeForm[];  // empty for indeclinables, roots and words of unknown gender
  match_position: string;         // 'prefix' | 'contains'
  score: number;
  commonness: number;             // corpus frequency (vidyut-cheda), log scale, 0 – about 0.8
  dict_count: number;
  in_ashtadhyayi_shabda: boolean; // has a curated declension
  dicts: string[];
  glosses: WordGloss[];           // at most 4, one per dictionary: { dict, headword, gloss } (~220 characters)
}

interface NominativeForm {
  form: string;                   // Devanagari, in the spelling that shows the target
  linga: string | null;           // 'pum' | 'stri' | 'napumsaka'; null: not known, or the same in all
  vacana: string;                 // 'eka'; 'dvi' | 'bahu' only for a word without a singular (पञ्चन् → पञ्च)
  source: string;                 // 'ashtadhyayi_shabda' | 'apte' | 'vidyut'
}
```

- Tier 1: `mw`, `apte`, `macdonell`, `shabda-sagara`, `indowordnet`, `amarakosha`. With fewer than 5
  candidates there, tier 2 is searched too: `vacaspatyam`, `kalpadruma`, `apte-hi`, `bhsd`, `rv-padasvara`.
- Spellings of a word are merged (`canon_key`), and a class nasal is also looked for as anusvāra (ङ finds
  what works list as संकल्प, shown as सङ्कल्प).
- Score: number of dictionaries, +1 each for Macdonell, WordNet and Amarakośa, +3 with a curated
  declension, +3 × `commonness`, a little for 3–9 letters, +4 for words that start with the target in
  `prefix+contains`; −5 for verbal roots (कॢप्).
- Nominatives come from the curated declension, else Apte's headword (अङ्कः, कमलम्), else vidyut declines
  the stem in the genders the articles give.

## MCP server (`/api/mcp`)

The dictionaries and grammar for AI clients elsewhere (`src/mcp/mod.rs`, SDK: `rmcp`). Read-only, and no
paid model calls or web search. Not in the OpenAPI document.

- Transport: stateless Streamable HTTP. Each JSON-RPC message is a `POST` that is answered with one JSON
  body: no session (`Mcp-Session-Id`), no event stream (`GET` and `DELETE` → 405). Clients send
  `Accept: application/json, text/event-stream`.
- Auth: an API key of tsc-users with the permission `{ "dict": ["mcp"] }`, as `Authorization: Bearer <key>`
  or `X-API-Key: <key>`. The session cookie does not count.
- Tools: `find_words_by_akshara` (above), `list_dictionaries`, and the agent's `search_dictionaries`,
  `get_entry`, `suggest_headwords`, `browse_dictionary`, `find_paradigms`, `get_paradigm`, `search_dhatus`,
  `get_dhatu`, `search_sutras`, `get_sutra` and `vidyut_{decline,conjugate,krdantas,derivation,analyze,sandhi,meter}`
  (shapes: `docs/agent.md` § Tools). A result is one text block with JSON; what goes wrong in a tool is a
  result with `isError`. `search_dictionaries` without `dicts` searches all works.

```json
{ "mcpServers": { "sans-dict": {
  "type": "http", "url": "https://<host>/api/mcp",
  "headers": { "Authorization": "Bearer <key>" }
} } }
```

### API keys

`src/auth.rs` § API keys: the server asks `POST ${VITE_BETTER_AUTH_URL}/api/api-key/verify` with the header
`X-Internal-Secret` (`INTERNAL_API_VERIFY_SECRET`, the same in both projects) and
`{ "key", "permissions" }`. A valid key is remembered for 60 s per instance (as a hash), so a revoked one
works at most that long; refusals are never remembered.

| Status | When |
|---|---|
| 401 | No key; or it is invalid, expired or disabled, or its user is banned |
| 403 | The key lacks the permission |
| 429 | Its rate limit is used up |
| 502 | tsc-users cannot be reached, or refuses our secret |
| 503 | `INTERNAL_API_VERIFY_SECRET` is not set here, or not in tsc-users |

To put other routes behind a key, one line on their router:
`.route_layer(from_fn_with_state(ApiKeyGate::new(&state, "dict", "search"), require_api_key))`.

## Vidyut (`/api/vidyut/*`)

Grammar tools on Ambuda's [vidyut](https://github.com/ambuda-org/vidyut) (core: `src/vidyut/`,
handlers: `src/routes/vidyut.rs`; data embedded from `src/vidyut/data/`). Pure computation, public,
except `/api/vidyut/ai/*` (model calls, signed-in users only; see below).
**Devanagari only** in and out (Latin letters → 400 "Please enter the text in Devanagari").
Generated types: `frontend/src/lib/api/generated/types.gen.ts` (`frontend/src/lib/vidyut/api.ts`).

```ts
type LakaraId = 'lat'|'lit'|'lut'|'lrt'|'lot'|'lan'|'vidhi_lin'|'ashir_lin'|'lun'|'lrn';
type PrayogaId = 'kartari'|'karmani'|'bhave';      type PadaId = 'parasmaipada'|'atmanepada';
type PurushaId = 'prathama'|'madhyama'|'uttama';   type VacanaId = 'eka'|'dvi'|'bahu';
type LingaId = 'pum'|'stri'|'napumsaka';
type VibhaktiId = 'prathama'|'dvitiya'|'trtiya'|'caturthi'|'panchami'|'sasthi'|'saptami'|'sambodhana';
type SanadiId = 'nic'|'san'|'yan'|'yan_luk';
type SamasaKind = 'tatpurusha'|'karmadharaya'|'dvigu'|'bahuvrihi'|'dvandva'|'samahara_dvandva'|'avyayibhava';

interface RootInfo { code: string;            // vidyut Dhātupāṭha code 'GG.NNNN'
  gana: number; number: number; aupadeshika: string; roots: string[]; artha: string; }
interface DhatuArgs { code: string; sanadi?: SanadiId[];   // in order: ['nic','san'] = desid. of caus.
  upasargas?: string[]; }                                   // Devanagari, outermost first; आ = आङ्
type StemArgs =
  | { kind: 'basic'; stem: string }
  | { kind: 'krdanta'; dhatu: DhatuArgs; krt: string;      // vidyut SLP1 label: 'kta', 'Satf~'
      lakara?: LakaraId | null; prayoga?: PrayogaId | null }   // śatṛ / śānac only
  | { kind: 'taddhitanta'; stem: string; taddhita: string } // 'aR', 'tva'
  | { kind: 'samasa'; padas: SamasaPada[]; samasa_type: SamasaKind };
interface SamasaPada { stem: string; vibhakti?: VibhaktiId; linga?: LingaId }  // first of avyayībhāva = indeclinable
type WordSpec =                                             // what /derive explains
  | { kind: 'tinanta'; dhatu: DhatuArgs; prayoga; lakara; purusha; vacana; pada?: PadaId | null }
  | { kind: 'subanta'; stem: StemArgs; linga; vibhakti; vacana }
  | { kind: 'stem'; stem: StemArgs }  | { kind: 'stryanta'; stem: StemArgs }
  | { kind: 'dhatu'; dhatu: DhatuArgs } | { kind: 'vakya'; words: string[] };

interface Conjugation { root: RootInfo; stems: string[]; prayoga: PrayogaId;
  tables: { pada: PadaId; lakaras: { lakara: LakaraId; forms: string[][][] }[] }[] } // [purusha][vacana][variants]
interface Declension { stems: string[]; linga: LingaId; forms: string[][][] }      // [vibhakti][vacana][variants]
interface KrtGroup { key: string; label: string; items: { krt: string; label: string;
  lakara: LakaraId | null; prayoga: PrayogaId | null; gloss: string | null; forms: string[];
  lingas: LingaId[]; avyaya: boolean }[] }
interface TaddhitaForm { taddhita: string; label: string; gloss: string | null; forms: string[]; linga: LingaId }
interface SamasaResult { stems: string[]; words: { linga: LingaId; forms: string[] }[] }
interface Derivation { text: string;
  steps: { rule: RuleRef; terms: { text: string; changed: boolean }[] }[];
  optional_rules: { rule: RuleRef; applied: boolean }[] }
interface RuleRef { source: 'ashtadhyayi'|'varttika'|'dhatupatha'|'unadipatha'|'linganushasana'|
  'phit'|'kashika'|'kaumudi'|'other'; code: string; text: string | null;
  sutra_id: string | null;   // this site's sūtra id ('1.1.001') for Aṣṭādhyāyī / vārttika / Kāśikā
  url: string | null }
interface Scansion { lines: { syllables: { text: string; guru: boolean }[]; pattern: string;   // 'GGLG…'
    ganas: string[]; matras: number }[];
  best: MeterMatch | null; others: MeterMatch[] }
interface MeterMatch { name: string; kind: 'vrtta'|'jati'|'anushtubh';
  fit: 'full'|'pada'|'prefix'; note: string | null }                     // note: 'na-vipulā', 'bha-…', 'ma-…', 'ra-vipulā'
interface Part { text: string;
  known: boolean;              // in the dictionaries or generated by the grammar (kosha)
  dictionary: boolean;         // headword / inflected form in the dictionaries
  analyses: PadaInfo[] }       // kosha analyses, likeliest first (max 6; cheda's choice first in its reading);
                               // without root nouns (च as चि + क्विप्) unless the word is nothing else
interface PadaInfo { kind: 'subanta'|'avyaya'|'tinanta';
  lemma: string;               // prātipadika (kṛdanta: its stem, उद्भवन) or dhātu (गम्, गम् + णिच्)
  dhatu: string | null; krt: string | null;                 // kṛdantas: उद् + भू, ल्युट्
  linga, vibhakti, vacana, purusha, lakara, prayoga: Id | null;
  key: string;                 // 'उद्भवन (उद् + भू + ल्युट्) napumsaka prathama eka': stable id, AiWord.analysis_key
  word: WordSpec | null }      // derivable word (/derive, generator links); null: plain avyaya
interface Reading { parts: Part[];
  label: string;               // 'तथा✓ + एव✓' (✓ = known)
  cheda: boolean;              // cheda's segmentation
  likelihood: number }         // share among the chunk's readings (they add up to 1); a rough ranking
type Effort = 'minimal'|'low'|'medium'|'high';               // how long the AI thinks
type AiModel = 'gpt-6.1-sol'|'gemini-helium'|'gemini-4-neon'; // which model reads (Cheda)
interface ChunkSplit { chunk: string;
  aksharas: { varnas: { text: string; at: number }[] }[];   // the chunk's sounds, for split-at
  readings: Reading[];        // the optimizer's best whole readings and cheda's (max 5), likeliest first
  splits: { left: string; right: string; left_known: boolean; right_known: boolean }[] } // two-word, max 120
interface AiPick { choice: string; index: number;            // the option's label and 0-based index
  reason: string }
interface MeterInfo { name: string; kind; padas: { pattern: string;      // '.' = either
  ganas: string[]; yati: number[] }[]; matras: number[]; syllables: number[] }
```

| Method | Path | Body / query | Response |
|---|---|---|---|
| GET | `/api/vidyut/dhatus` | `q` (root, meaning word or code `1.1`), `gana` | `RootInfo[]` (exact roots first, max 60) |
| GET | `/api/vidyut/dhatus/{code}` | – | `{ root: RootInfo, dhatu_id: number \| null }` (`dhatu_id`: same root on `/dhatu/{id}`) |
| GET | `/api/vidyut/dhatus/site/{id}` | – | `RootInfo` for the site's root `id` (404 for the 30 gaṇasūtras, which vidyut does not have) |
| POST | `/api/vidyut/tinanta` | `{ dhatu: DhatuArgs, prayoga }` | `Conjugation` (one table set per pada the root takes) |
| POST | `/api/vidyut/krdanta` | `{ dhatu: DhatuArgs }` | `KrtGroup[]` (participles, avyaya, gerundives, nouns, other) |
| POST | `/api/vidyut/subanta` | `{ stem: StemArgs, linga }` | `Declension` |
| POST | `/api/vidyut/stryanta` | `{ stem: StemArgs }` | `string[]` feminine stems (महत् → महती, गच्छत् → गच्छन्ती) |
| POST | `/api/vidyut/taddhita` | `{ stem: string }` | `TaddhitaForm[]` (glossed common suffixes first) |
| POST | `/api/vidyut/samasa` | `{ padas: SamasaPada[] (2–6), samasa_type }` | `SamasaResult` |
| POST | `/api/vidyut/derive` | `WordSpec` | `Derivation[]` (one per result) |
| POST | `/api/vidyut/chandas` | `{ text }` (≤ 2,000 chars; a line per pāda / half-verse, daṇḍas end lines) | `Scansion` |
| GET | `/api/vidyut/meters` | – | `MeterInfo[]` (anuṣṭubh, vṛttas by length with उपजातिः, jātis) |
| POST | `/api/vidyut/sandhi/join` | `{ words: string[] }` (2–12) | `string[]` joined phrase(s), spaced as printed (रामो गच्छति, तच्च) |
| POST | `/api/vidyut/sandhi/split` | `{ text }` | `ChunkSplit[]` (per space-separated chunk, max 24: a śloka; equivalent readings that differ only in a final sound are merged) |
| GET | `/api/vidyut/pada` | `w` (one word) | `{ word: Part; split: Reading \| null }` (all analyses; a split when the word is no single form) |
| POST | `/api/vidyut/sandhi/split-at` | `{ chunk, at }` (one chunk; `at` from `aksharas[].varnas[].at`) | `{ left: Part; right: Reading }[]` (junction at that sound; rest read by the optimizer; dictionary words first) |
| POST | `/api/vidyut/ai/meter` | `{ text }` | `AiPick \| null` (login) among `best` + `others`, each name once, max 12; `null` with < 2 |
| POST | `/api/vidyut/ai/join` | `{ words }` | `AiPick \| null` (login) among the variants of `/sandhi/join`; `null` with < 2 |
| GET | `/api/vidyut/sandhi/rules` | – | `{ first; second; result }[]` |

Split optimizer: every phonetic split (sandhi-rule reversals, plus plain cuts where the first part
ends as a word can) forms a lattice per chunk (≤ 48 SLP1 letters); all its parts are checked
against `entry_keys` / `paradigm_forms` in one query (nasals in either spelling) and against vidyut's kosha (every form the
grammar generates), and readings are ranked by cost (particle च न वा हि तु 0.8, known word 1–1.2, other
one-syllable word 2.2, unknown stretch 3, and 0.3 more for every letter past the eleventh: a name stays
whole, a long fusion like कृपयाविष्टमश्रुपूर्णाकुलेक्षणम् comes apart). Among readings that cost the same the
one with fewer, then with commoner words leads (कृपया + आविष्टम् before कृपय + अविष्टम्; frequencies from cheda's
model). A chunk's last word may take its
pre-sandhi final (रामो → रामः), and a chunk-final ं is normalized to pausal म् (वनं → वनम्) so the two
spellings stay one reading. cheda (vidyut's statistical segmenter) adds its own reading; its vote is
worth 1 in cost, and the AI always gets to see it, however unlikely it ranks.

Verbs with an upasarga the kosha has no entry for (अनुशोचन्ति, समुपैति) are read by taking one upasarga
off (`kosha::prefixed`); this feeds splits, `/pada` and dictionary search alike.

Analyses outside `/vidyut`: dictionary search runs the kosha in parallel with `paradigm_forms`
and returns both (`forms` + `vidyut_forms`) in one response; the search page unifies them in one
inflected-form card and calls `GET /api/vidyut/pada` only for sandhi splits when both lists are
empty. The Dhātu / Nāma tools suggest the root / stem of an inflected form typed in their field.

Kosha + cheda (`src/vidyut/kosha.rs`): the kosha built from our vidyut fork and cheda's model from
Ambuda's py-0.4.0 release, committed as zstd copies (`src/vidyut/data/{kosha,cheda}`, rebuilt by
`scripts/vidyut-data.sh`), embedded with `include_bytes!` and decompressed on the first request that
needs it, any Sanskrit search included (~0.35 s, ~250 MB RAM, once per process). Loading from bytes and a cheda scoring fix come from our vidyut fork
(github.com/shubhattin/vidyut).

AI picks (`src/ai/mod.rs`, `/api/vidyut/ai/{meter,join}`): `openai/gpt-6.1-sol` (override with
`VIDYUT_AI_MODEL`, which is also what a Cheda request that names no `model` gets) with `low` reasoning through Vercel AI Gateway's Chat Completions API
(`https://ai-gateway.vercel.sh/v1/chat/completions`; auth: `AI_GATEWAY_API_KEY`, else the request's
`x-vercel-oidc-token`, else `VERCEL_OIDC_TOKEN`), one call per request, the reply forced into a strict JSON schema. Reading whole
texts is described under Cheda below; the rules here hold for both.
- **Login**: any signed-in Better Auth user (`require_user` in `src/auth.rs`; no admin role
  needed). 401 signed out, 403 for a cross-site write, 502 when the auth server is unreachable.
- The server lists the candidates and checks the answer against them.
- **Cache**: answers are kept in Postgres (`ai_cache`, keyed by a SHA-256 of prompt version, kind,
  model, reasoning effort and input), so a question is paid for once; the same question at another
  effort is another question. The picks are always asked at `low`; Cheda's requests name the effort
  (default `low`). Bump `PROMPT_VERSION` (picks) or `VERSION` in `src/ai/reading.rs` when prompts change.
- **Usage** (`src/ai/usage.rs`): every call the gateway takes adds a row to `ai_usage`: who, what for
  (`kind`: `cheda`, `reword` (meanings in another language), `translate`, `outline`, `meter`, `join`),
  model, effort, number of passages, the gateway's `generation_id`, tokens (cached and reasoning ones
  apart) and `cost_usd` with its `cost_source`: `inline` (in the reply), else `generation` (the gateway's
  record of the call), else `estimate` (list prices, for the models of `src/agent/models.rs`).
  `completed` is false when the call failed under way or the reader left; its tokens are then mostly 0
  and its cost null, though the gateway may finish and charge it: its record is there a little later,
  under `generation_id`. The row is written before the stream's `done` (or the JSON reply); a failed
  write is only logged. Answers from the cache add none.
- **Limits**: uncached answers per user and hour, one per passage read or translated or per pick: 60
  (`VIDYUT_AI_HOURLY_LIMIT`, 0 = none), 1,500 for admins; counted per process. 429 beyond.
- 503 without the key, 502 when the model fails or answers with something unusable (inside a stream:
  an `error` event).

Notes: tables show one pause form where vidyut gives both (रामात् / रामाद्, 8.4.56); `/derive`
returns both. The site's Dhātupāṭha and vidyut's have the same codes (`dhatus.number` = `RootInfo.code`),
so all 2,229 roots match; the site's 30 gaṇasūtras are only on the site.

Typed stems (`{ kind: 'basic' }`) are declined by the structure they stand for, not their bare text:
भगवत् / धीमत् as matup, गच्छत् as śatṛ (found in the kosha), महत् / भवत् / धनुस् … as their uṇādi or
kṛt derivation, feminines in -ā / -ī as ṅī / āp stems (लता, नदी, but लक्ष्मीः). `stems` still gives the
stem as typed; `/derive` and `/stryanta` use the same structure.

## Cheda (reading a text)

`/vidyut/cheda` reads a text of any length. The page cuts it into **passages** (a verse up to ॥ or a blank
line, or a few sentences of prose; `frontend/src/lib/vidyut/passages.ts`) and asks about those. vidyut
does everything it can first; the AI only says which option is meant and what each word means there.

```ts
interface ChedaPassage { chunks: { chunk: string; readings: Reading[] }[];   // per written word
  meter: MeterMatch | null }                 // when whole pādas fit one (16+ syllables)
type GlossLang = 'en'|'hi'|'bn'|'mr'|'ta'|'te'|'kn'|'ml'|'gu'|'pa'|'or'|'as'|'ne';
interface AiWord { word: string;
  analysis_key: string | null;               // PadaInfo.key of the analysis that fits here
  gloss: string }                            // meaning here, in `lang`
interface AiChunk { chunk: string; words: AiWord[];  // the right reading's words: find it by them
  parts: Part[] | null }                     // the words with analyses, when no candidate has them all
interface AnvayaWord { text: string;
  at: [chunk, word] | null;                  // the word of the passage it is
  supplied: boolean }                        // understood, not in the text
interface AiPassage { chunks: (AiChunk | null)[]; anvaya: AnvayaWord[] }
type AiEvent =                               // server-sent events, `data: <json>`; `passage` = index in the request
  | { type: 'chunk'; passage: number; index: number; chunk: AiChunk }        // as soon as it is read
  | { type: 'passage'; passage: number; reading: AiPassage; whole: boolean } // read to its end (at once if cached);
                                             // not whole: words or the prose order did not come
  | { type: 'translation'; passage: number; text: string }
  | { type: 'outline'; passage: number; outline: AiOutline; done: boolean }  // as far as it is written
  | { type: 'error'; message: string }       // what came before stands
  | { type: 'done'; missing: number[] };     // passages without a whole answer
interface AiOutline {                        // खण्डान्वयः: from the main idea down
  lines: { depth: number;                    // 0: a main idea; deeper: explains the line above it
    words: { text: string;                   // compounds with hyphens (अव्याज-कृपाम्)
      at: [chunk, word][] }[] }[];           // its words in the passage; [] when understood
  misprints: { written: string; right: string }[] }
interface ChedaTextSummary { id: string; title: string; preview: string; words: number; lang: GlossLang;
  pinned: boolean; created_at: string; updated_at: string }
interface ChedaText extends ChedaTextSummary { text: string;
  choices: Record<string, string> }          // the reader's own: '<passage key>.<chunk>' → Reading.label,
                                             // '<passage key>.<chunk>.<word>' → PadaInfo.key
```

| Method | Path | Body | Response |
|---|---|---|---|
| POST | `/api/vidyut/cheda` | `{ passages: string[] }` (1–12, each ≤ 80 words, together ≤ 400) | `ChedaPassage[]` (public, no AI) |
| POST | `/api/vidyut/ai/cheda` | `{ passages, before?: string[], lang?, effort?: Effort, model?: AiModel, cached_only?, force? }` (1–12; 60 with `cached_only`) | `AiEvent` stream (login; `force`: admin) |
| POST | `/api/vidyut/ai/translate` | `{ passages, before?, lang?, effort?, model? }` (1–12) | `AiEvent` stream (login) |
| POST | `/api/vidyut/ai/outline` | `{ passages, lang?, effort?, model?, cached_only? }` (1–12; 60 with `cached_only`) | `AiEvent` stream (login) |
| GET / POST | `/api/vidyut/texts` | POST `{ text, lang? }` | `ChedaTextSummary[]` / `ChedaText` (admin) |
| GET / PATCH / DELETE | `/api/vidyut/texts/{id}` | PATCH any of `{ title, text, lang, pinned, choices }` | `ChedaText` / `{ deleted }` (admin) |

- **Splits** see the next written word: a final that sandhi dropped or changed comes back (समवेता युयुत्सवः
  → समवेताः, राम इच्छति → रामः).
- **The model's side** (`src/ai/reading.rs`): it gets the text, what stands `before`, and per chunk the likely
  readings (A, B, …) with numbered analyses, and answers in short lines, one per chunk
  (`#0.3 A | 0 from humility | 0 attains`), then the prose order. The server turns each line into a `chunk`
  event as it arrives. When nothing listed is right the model states the word with stem and
  tag; the server then finds or builds the analysis, so such a word declines and derives like any other.
- **Model** (`model`, for every signed-in reader; default `gpt-6.1-sol`, or `VIDYUT_AI_MODEL` when the
  request names none): `gpt-6.1-sol` → `openai/gpt-6.1-sol`, `gemini-helium` → `google/gemini-helium`,
  `gemini-4-neon` → `google/gemini-4-neon` (list prices per 1M tokens in / cached / out: $2 / $0.10 /
  $10, $1.50 / $0.075 / $7.50, $3 / $0.15 / $15). All three take the same request (`temperature: 0`,
  every effort, `minimal` included; measured on the gateway 2026-12-25). An outline is made by the model
  that read the passage. The page keeps the choice on the device with the language and effort.
- **Effort** (`effort`, default `low`, for every signed-in reader): how long the model thinks before it
  writes. Two verses of the Gītā, measured on Gemini Helium: `minimal` 8 s, `low` 8–9 s (the first words
  after about 7 s) for $0.008 a verse, `medium` 10 s, `high` 17 s for $0.014 a verse. Against the hourly
  rate limit, `minimal` and `low` count 1 per passage, `medium` 2, and `high` 3.
- **Cache** per passage, language, model and effort. In a new language the reading (of the same effort) stands
  and only the meanings are asked for. Texts sent along with a passage can steer what the model says of it, so answers to an admin
  serve everyone and answers to another reader only that reader (`ai::Shelf`).
- **Reading again** (`force: true`, admins only, else 403; 400 with `cached_only`): the passages are read
  afresh, in this language and effort, whatever the cache has, and each one that comes out whole takes
  the place of the cached reading for everyone and drops stale other-language copies at the same effort
  so switching languages rewords the fresh reading. Readings at other efforts stay as they are.
- **Translation** only when the reader asks (`/translate`).
- **खण्डान्वयः** (`/outline`, `src/ai/outline.rs`): the words of a passage laid out for explaining, the verb first
  and every word a step in under the one it explains, compounds hyphenated into their members; plus clear
  misprints of the text, as suggestions. Only when the reader asks: opening the tab sends `cached_only`, which
  never calls the model. It is made from the AI's reading of the passage (in `lang`, at the same `effort`), so
  passages not read yet come back in `missing`. The model gets those words numbered and answers with depths and numbers
  (`2 | 3 श्री-शारदाम्बा-अभिधया`); the server keeps only members that join into the word, uses each word once and
  drops an outline that leaves out more than a fifth of them. At `low` about $0.005 a verse. Cached per
  passage, its words, the model and the effort, whatever the language.
- The page reads the first 10 passages by itself, two streams of five side by side, and goes on when asked;
  readers who are not admins get those 10.
- **Reader colours & hover highlights** (`frontend/src/components/vidyut/kinds.ts`, `cheda/highlight.ts`,
  `lib/vidyut/reading.ts`): purely algorithmic in the browser from the chosen grammatical analyses:
  - **Underlines**: green (`तिङन्तम्`, verb), blue (`सुबन्तम्`, noun / adjective), orange (`अव्ययम्`,
    indeclinable), gray (unanalysed / unknown). A written chunk with sandhi gets one underline segment per
    split word, sized proportionally to its length. Faint underlines show vidyut's static best guess; bright
    underlines show chunks read by the AI (and pulse while streaming).
  - **Hover / focus glow** (within a passage, across the verse, `अन्वयः`, `पदच्छेदः`, `खण्डान्वयः` and
    `Table`): **blue** (`agrees`) lights up nouns/adjectives matching in gender, case and number; **green**
    (`verb`) lights up a finite verb agreeing in person and number with a pointed-at nominative (`अस्मद्` →
    uttama, `युष्मद्` → madhyama, others → prathama); **saffron** (`subject`) lights up a nominative
    subject matching a pointed-at finite verb.
- **Saved texts** (`cheda_texts`) belong to the admin who read them (`src/routes/cheda_texts.rs`). Saving
  the same text again returns the same row. Everyone else's open text stays in `localStorage`; it is never
  in the address (an old `?q=` link is taken in and cleared).
