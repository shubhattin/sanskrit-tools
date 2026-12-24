# Source data (`dict_data/`)

Which source the app uses for what: `docs/sources.md`.

Everything the importer reads for dictionaries is in `dict_data/v2/`, downloaded by pinned,
sha256-verified scripts (all three run at the start of `scripts/seed.sh`):

| directory | files | script | origin |
|---|---|---|---|
| `v2/cologne/` | 14 `.txt` | `scripts/fetch-cologne.sh` | Cologne Digital Sanskrit Dictionaries, `sanskrit-lexicon/csl-orig` v02 |
| `v2/ashtadhyayi/` | 13 JSON (`.txt`) | `scripts/fetch-ashtadhyayi.sh` | `ashtadhyayi-com/data` |
| `v2/indic-dict/` | 15 `.babylon` + `gaNapATha.csv` | `scripts/fetch-indic-dict.sh` | `indic-dict/stardict-sanskrit{,-vyAkaraNa,-kAvya}` |
| `v2/iwn/` | `ehs.tsv` | staged and checksummed by `scripts/fetch-indic-dict.sh` | IndoWordNet; no pinned download: copied from `dict_data/iwn-en/` or restored from a backup |

`bun run data:backup` (`scripts/backup-data.sh`) archives the 44 non-Heritage files in `dict_data/v2/` to
`db/dict_data_v2.tar.gz` (reproducible archive; restore with `tar -xzf db/dict_data_v2.tar.gz -C dict_data`).
A full `scripts/seed.sh` from scratch also needs the Sanskrit Heritage inflection files in
`dict_data/Grammar/`, which are not in that archive.

The rest of `dict_data/` is the older Arsha Drishti bundle of StarDict dictionaries. Only its Sanskrit
Heritage inflection tables (`dict_data/Grammar/`) are read (`paradigms.rs`, through `stardict.rs`).

## Formats
- **Cologne v02** (`cologne.rs`): records `<L>num<pc>page<k1>key<k2>headword[<h>hom][<e>level]` / body / `<LEND>`;
  everything outside them (licence headers with contributors' addresses, `[Page…]`, `<H>` letter headings) is
  ignored. Common markup: `{#SLP1#}` or `<s>SLP1</s>`, `{@bold@}`, `{%italic%}`, `¦` after the printed headword,
  `[Page0035-b+ 30]`, corrections `{{old->new||date|by|url|note}}` (the new text is kept), alternate headwords
  `{{Lbody=N}}` (the body of record N). `k1` is SLP1 in every Sanskrit work, BHSD included.
- **ashtadhyayi.com** (`ashtadhyayi.rs`): JSON `{"data": [...]}` tables, or `{"11001": "text"}` keyed by compact
  sūtra number. Inside, `##` separates records and `$` fields (`वृद्धिः$S$1$1$` = word, subanta/tiṅanta, case,
  number, elided case). `shabda/data2.txt`: `forms` holds 24 cells joined by `;` (प्रथमा … सप्तमी, सम्बोधनम् last;
  एक-, द्वि-, बहुवचनम् in each), alternatives within a cell joined by `-` (`रामाद्-रामात्`), an empty cell where the word
  has no such form.
- **Babylon** (`sources.rs`): `#` header, records split by blank lines; first line `headword|alias|…`, then one line
  of HTML. Contiguous records of one headword form one entry; aliases are search keys.
- **IndoWordNet** (`indowordnet.rs`): 11 tab-separated columns with CSV quoting; the Sanskrit columns carry a second
  pair of quotes inside.
- **StarDict** (Heritage only): `.ifo` metadata; `.idx` headword → (offset, size); `.dict[.dz]` payloads; `.syn`.

HTML is written by us from escaped text (Cologne, thesauri) or sanitized (Babylon); the tags are those of
`docs/api.md`. `cargo test --lib v2_files -- --nocapture` parses every work and checks entry counts, dhātu links,
tag set and nesting, and that no source markup is left.

## Imported (42 works)
| slug | source (`dict_data/v2/`) | entries | notes |
|---|---|---|---|
| mw | cologne/mw.txt | 202,928 | 1899 edition with the Supplement (`<info n="sup"/>`, interfiled); one sense per record. The printed headword opens the first sense: homonym number, compound division, accents (udātta ᳓, svarita ॑) |
| apte | cologne/ap.txt | 90,176 | revised edition of 1957 (Gode & Karve), compounds as entries of their own. Headwords declined as printed (ज्ञानम्) + stem key (ज्ञान) |
| apte-hi | indic-dict/apte-hi.babylon | 63,808 | `POS⇥level⇥compound parts⇥class⇥derivation<br>meaning`; level/class codes dropped, repeated grammar shown once |
| shabdartha-kaustubha | indic-dict/shabdArtha_kaustubha.babylon | 46,938 | sa→kn; senses split at the repeated headword; aliases that are only words of a root's meaning (गतौ) are not indexed |
| samskritam-tamizham | indic-dict/samskritam-tamizham_dictionary.babylon | 4,056 | sa→ta; Tamil and Latin aliases are not indexed |
| macdonell | cologne/md.txt | 20,117 | 1929; body in accented IAST |
| shabda-sagara | cologne/shs.txt | 46,830 | meanings and etymology (`E.`) on lines of their own |
| bhsd | cologne/bhs.txt | 17,780 | headwords in Devanagari (from `k1`), Edgerton's IAST spelling first in the text; bold words with an article are links |
| vacaspatyam | cologne/vcp.txt | 48,931 | body is bare SLP1; `pu0` → पु॰ |
| kalpadruma | cologne/skd.txt | 40,886 | body is bare SLP1; nominative headwords + stem key, from the final given in brackets (`अंशभाक्, [ज्]` → अंशभाज्) |
| nyayakosha | indic-dict/jhaLkI-bhIma-nyAya-koshaH.babylon | 2,060 | Jhalkīkar; OCR text |
| upasargarthachandrika | indic-dict/upasargArthachandrikA.babylon | 4,301 | headed by the bare root, once per upasarga; the prefixed root (प्राज्) is a key |
| amarakosha | indic-dict/amara-onto.babylon | 10,701 | synonym sets + relations as cross-links |
| abhidhanachintamani | cologne/abch.txt | 4,619 | one entry per synonym set (`<eid>`), headed by its first word, the others as keys; with the verse passage of the record (1,965 records) |
| abhidhanaratnamala | cologne/armh.txt | 7,904 | one entry per word with its verse; words listed in the same lines are linked (not always synonyms) |
| akhyatachandrika | indic-dict/AkhyAtachandrikA.babylon | 409 | one entry per meaning, its verbs as keys (the older TSV repeated the entry for every verb) |
| indowordnet | iwn/ehs.tsv | 18,567 | sa–hi–en synsets; `gloss_en` = English words — definition |
| ranade-vedic-rituals | indic-dict/rAnADe-vedic-rituals.babylon | 7,368 | sa→hi |
| computer-shrikanta | indic-dict/computer-shrIkAnta.babylon | 1,498 | en→sa |
| apte-en, mw-en, borooah-en | cologne/{ae,mwe,bor}.txt | 11,359 / 32,378 / 24,609 | en→sa; one entry per record, found through `gloss_en` |
| dhatupatha (+ `dhatus` table) | ashtadhyayi/dhatu/data.txt | 2,259 | vidyut's codes (`01.0001`): 2,229 roots + 30 gaṇasūtras (no pada / it / meaning). English (`gloss_en`), Hindi, transitivity and upasarga meanings in `data` |
| madhaviya-dhatuvrtti | indic-dict/mAdhavIya-dhAtu-vRtti.babylon | 1,434 | 807 linked to a dhātu (only when the root is unambiguous) |
| kshiratarangini | indic-dict/kShIratarangiNI.babylon | 1,454 | 818 linked |
| dhatupradipa | indic-dict/dhAtupradIpa.babylon | 1,491 | 846 linked |
| krdanta-rupa-mala | cologne/krm.txt | 1,703 | 1,217 linked; a line per affix, footnotes at the end |
| ganapatha | indic-dict/gaNapATha.csv | 241 | linked to their sūtra by its quoted text, else its number (8 rows name none); members are search keys |
| `sutras` table | ashtadhyayi/sutraani/data.txt | 3,983 | ids 1:1 with vidyut's (`6.1.077`) |
| sutrartha-en | data.txt + sutrartha_english.txt | 3,983 | word division, anuvṛtti, adhikāras, type, SK / LSK numbers for every sūtra (structured in `data`); English meaning for 837 |
| vasu-en | vasu_english.txt | 3,983 | first line (the translation) in bold |
| sutra-prayogas | sutra_prayogas.txt | 1,710 | classical kāvya citations, linked example words and sanskritsahitya.org links (2 invalid sūtra ids in source skipped) |
| varttika | vartika.txt | 516 | 921 Kātyāyana vārttikas |
| kashika, mahabhashya, nyasa, laghu-kaumudi, balamanorama, tattvabodhini | kashika, bhashya, nyaas, laghukaumudi, balamanorama, tattvabodhini .txt | 3,983 / 1,702 / 3,432 / 1,254 / 2,914 / 2,477 | `<<sūtra>> [[7.2.1]]` citations → cross references; other markup in `markup::ashtadhyayi_to_html` |
| rv-padapatha | indic-dict/rv-padapATha-dev.babylon | 39,831 | every pāda with location (`data.locations`), accented saṃhitā and padapāṭha |
| rv-padasvara | indic-dict/rv-padasvara-dev.babylon | 29,683 | accented words with locations, glosses (Raṅganātha, Sāyaṇa, Wilson, Jamison–Brereton) and derivation of the accent |
| bloomfield | indic-dict/bloomfield-vedic-sa.babylon | 88,835 | |
| purana-index | cologne/pui.txt | 11,884 | IAST text, numbered homonyms as senses, footnotes in small type |

## Imported inflection tables (`paradigms` + `paradigm_forms`)
| source | files | tables | form→table rows |
|---|---|---|---|
| `ashtadhyayi_shabda` | `v2/ashtadhyayi/shabda/data2.txt` | 9,007 (8,287 stems) | 146,301 |
| `heritage_decl` | Heritage Declension A1–A5 | 292,167 (230,179 stems) | 4,535,685 |
| `heritage_kridanta` | Heritage Declension B, `stem@root` | 80,866 | 1,223,667 |
| `heritage_conj` | Heritage Grammar | 2,937 | 463,002 |
| total | | 384,977 | 6,368,655 |

Noun and kṛdanta tables store only their forms + one of 9 shared layouts (5 Heritage, 4 `ashtadhyayi_shabda`).
In `ashtadhyayi_shabda` the row order is that of the source, सम्बोधनम् last; Heritage has it second.

`ashtadhyayi_shabda` (`ashtadhyayi::parse_shabdas`):
- Imported together with the `dhatupatha` work, whose source hash covers its file too: skipped when unchanged, rebuilt with
  `--force` or a new `IMPORTER_VERSION`. The Heritage tables are rebuilt only when empty or with `--refs` / `--forms`.
- Genders: 4,791 पुमान्, 2,108 स्त्रीः, 2,106 नपुंसकम् (named as in Heritage) and 2 त्रिषु (अस्मद्, युष्मद्).
- 42 stem + gender pairs have two or three tables (सर्वनाम or not, नदी or not, …). Only their `label` has
  the meaning too: `पुमान् · अधस्तात्`, `पुमान् · अधरोष्ठमात्रम्`.
- Meanings, derivation, notes, SK / LSK numbers and the rules a word depends on go in the table's `note`, stored as a JSON line
  after the cells in `paradigms.forms` (`paradigms::split_layout`). Every word has a Sanskrit meaning; 342 have Hindi, 430
  English, 161 a derivation, 150 notes.
- Vocatives are stored without their हे. The `_` of अतिथीनां_सपर्या is a space.
- Eleven brackets are missing in the notes and 17 citations give a wrong sūtra number (नेयङुवङ्स्थानावस्त्री as 1.3.4): repaired, the number
  from the quoted text. References to other declensions by the site's own numbers (`<{SH4.1}>`) are dropped.

## Not imported
- Of the old bundle: everything but Heritage. Its MW, Apte (1890), Vācaspatyam, Kalpadruma, Śabdasāgara, BHSD,
  Purāṇa Index etc. are older conversions of the files above; its Dhātupāṭha and sūtra commentaries (older numbering,
  many lost glyphs) were replaced by ashtadhyayi.com. Heritage `san-eng` (same tables as `san-san`), `mw-heritage` and
  JNU tiṅanta are duplicates; works imported by earlier versions are deleted by the importer.

## Cologne: quirks handled in `cologne.rs`
- Layout marks differ per work: `∙²1` / `∙³({%a%})` numbered senses, `.━` before `Comp.`, `€10` verb classes and `▪` in
  Apte; `🞄` line ends in Macdonell; `〔…〕` around references in BHSD; `Ⓐ`–`Ⓝ` in Apte E-S; `<HI>`, `<C1>`… table
  cells, `<pic …>` (shown as चित्रम्) in Vācaspatyam and Kalpadruma.
- Bodies of `vcp`, `skd` and `armh` are bare SLP1; `krm` and `abch` wrap it in `<s>`; `ap`, `md`, `shs`, `bor`, `mwe`
  use `{#…#}`. In SLP1 text `0` after a letter is the abbreviation sign (`BvA0`), otherwise a digit.
- Words hyphenated at line ends are rejoined, also across a page break (the page reference then follows the word).
  Real hyphens at a line end are lost, except before a capital.
- `{{Lbody=N}}`: 4,352 in `mw`, 9,626 in `ap`, 1,765 in `vcp`, 335 in `skd`, 13 in `shs`. In `ap` three point to
  themselves (the record before is meant) and five are mistyped (`{{Lbody-6110.002}}`, `{{Lbody=11789.003}`,
  `{{27329.096}}`).
- MW: `<chg><old>…<new>…` keep the new text; `<ab n="house">h˚</ab>` is written out; `<srs/>` and `˚` inside a word
  only mark sandhi and abbreviation in print.
- Cross references (`See x`, `cf. x`, `= x`, `√ x`, `x q.v.`, Apte's `Comp.` lists) become links only when the word is a
  headword of the same work.
- Apte: stems are derived from the nominative (-ः, -म्); adverbs in -म् get one only when printed as derived from it.
- Variant readings in the headword (`kuve(be)ra`, `tAtaka, tAtuka`) are search keys in `ap`, `shs`, `bhs`.
- `abch`: a passage may list many sets (the 24 Jinas), so entries of one record share their verses.

## Other known data caveats
- ॒…॑ are misused as quotes in Bālamanoramā / Tattvabodhinī → ‘…’; the opening one is usually missing in the
  source. In Kāśikā and Vasu they are real Vedic accents and stay.
- Some Bālamanoramā / Tattvabodhinī comments are filed under a neighbouring sūtra (e.g. पद्दन्नो… of 6.1.63
  under 6.1.61). They stay where the source has them; the sūtra they name is shown in bold on top.
- ashtadhyayi.com: a handful of glyphs are lost (U+FFFD or private-use characters, 25 places): shown as ◌, not guessed.
  `#` between a consonant and an independent vowel is repaired (मित#इ → मिति).
- Laghukaumudī's 8 prose passages between sūtras (keys `p1`…) are not imported: they have no sūtra.
- `apte-hi`: two records without content (भ्रश्, मुरल्) and two without a headword are dropped; some have a
  headword and grammar but no meaning.
- `samskritam-tamizham`: the Devanagari was generated from the Tamil transcription. Class digits (पल2्गु), entry
  numbers, `ॆळ` for औ and a space before ष are cleaned; other misspellings (चन्त्र for चन्द्र) stay.
- `nyayakosha`: uncorrected OCR. Three articles run into the previous one (`<विसर्गः. …`) are split off.
- `ranade-vedic-rituals`: some headwords are guide words of the print (अंशुग्रह अंश्वदाभ्याहरण); page numbers after eight
  headwords are removed.
- `bloomfield`: a transliteration pass damaged the references; `;S` → Ś and pāda `ch` → c are undone, words inside
  notes (`uSho vAjena`) are not.
- `akhyatachandrika`: note letters (`[a]`) are dropped, `(छ)` (Vedic) is shown but not part of the key.
- `indowordnet`: 72 rows without a Sanskrit word are skipped. For 6,098 of the 18,639 rows the English synset is a wider term
  (`Hypernymy`), marked "(broader term)". Quotes around examples are irregular and rewritten.

## Size
Senses of all works: ~400 MB of HTML before Postgres compression. Heritage inflection tables: paradigm_forms 798 MB,
paradigms 410 MB (after `vacuum full`); `ashtadhyayi_shabda` adds about 2% to the forms.
