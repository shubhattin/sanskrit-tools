# Source data (`dict_data/`)

Arsha Drishti bundle of StarDict dictionaries (made for GoldenDict / iOS "Dictionary Universal");
content mostly from the sanskrit-coders *stardict-sanskrit* project (Cologne CDSL, Sanskrit
Heritage, Simon Wiles' BHSD). Added to it: English→Sanskrit works from Cologne (`cologne/`), sūtras,
commentaries and the Dhātupāṭha from ashtadhyayi.com (`ashtadhyayi/`), and Hindi / Kannada
dictionaries from indic-dict (`indic-dict/`, copied in by hand).

## Format
- `.ifo` metadata (`sametypesequence` m = text, h = HTML); `.idx` headword → (offset, size), **sorted**;
  `.dict[.dz]` payloads (written in sorted order, so book order is lost); `.syn` alternate keys.
- `.tsv` (`headword<TAB>body`, literal `\n`) is the build source: **one line per sense**, book order;
  contiguous lines with the same headword form one entry. Preferred whenever present.
- Ignored: `_ IOS … zips` (same files + GoldenDict caches), `__MACOSX`, `Icon_`, `Grammar/{kashika,nyasa,
  tattvabodhini,balamanorama,laghu-kaumudi,dhatupatha}` (byte-identical to `Panini/`), `-bi` English
  reverse keys (noisy tokenization; replaced by Postgres FTS), HK/ITRANS variant files (we compute keys).
- `ashtadhyayi/*.txt` is JSON (pinned commit + sha256: `scripts/fetch-ashtadhyayi.sh`): `{"data": [...]}`
  tables, or `{"11001": "text"}` keyed by compact sūtra number. Inside, `##` separates records and `$`
  fields (`वृद्धिः$S$1$1$` = word, subanta/tiṅanta, case, number, elided case).
- `.babylon`: `#` header, records split by blank lines; first line `headword|alias|…`, then one line of HTML.

## Imported (slug → file)
| slug | source | notes |
|---|---|---|
| mw | MW/mw-sa/mw-sa.tsv | Cologne "AS" digit encoding converted to IAST |
| apte | Apte/apte-sa + apte-prAtipadikam-sa (line-aligned → stem keys) | |
| apte-hi | indic-dict/apte-hi.babylon | `POS⇥level⇥compound parts⇥class⇥derivation<br>meaning`; level/class codes dropped, contiguous records grouped, repeated grammar shown once |
| shabdartha-kaustubha | indic-dict/shabdArtha_kaustubha.babylon | senses split at the repeated headword; aliases that are only words of a root's meaning (गतौ) are not indexed |
| shabda-sagara | Other/shabda-sAgara | `hw¦` prefix stripped |
| bhsd | Other/stardict-bhsd (HTML, IAST headwords) | ordered by Cologne record number |
| vacaspatyam, kalpadruma | Sanskrit-Sanskrit/*-sa | Cologne `{@ @}`, `[Page…]` |
| amarakosha | amara-onto | synonym sets + relations as cross-links |
| akhyatachandrika, ranade-vedic-rituals, computer-shrikanta | | rAnADe is sa→hi; computer terms en→sa |
| dhatupatha (+ `dhatus` table) | ashtadhyayi/dhatu/data.txt | 2,259 rows = vidyut's codes (`01.0001`): 2,229 roots + 30 gaṇasūtras (no pada / it / meaning). English (`gloss_en`), Hindi, transitivity and upasarga meanings in `data` |
| madhaviya-dhatuvrtti, kshiratarangini, dhatupradipa, krdanta-rupa-mala | | linked to a dhātu only when the root is unambiguous |
| `sutras` | ashtadhyayi/sutraani/data.txt | 3,983 sūtras, ids 1:1 with vidyut's (`6.1.077`) |
| sutrartha-en | data.txt + sutrartha_english.txt | word division, anuvṛtti, adhikāras, type, SK / LSK numbers for every sūtra (structured in `data`); English meaning for 837 |
| vasu-en | vasu_english.txt | every sūtra; first line (the translation) in bold |
| sutra-prayogas | sutra_prayogas.txt | 1,710 sūtras with classical kāvya citations, linked example words and sanskritsahitya.org links (2 invalid sūtra ids in source skipped) |
| varttika | vartika.txt | 921 Kātyāyana vārttikas across 516 sūtras |
| kashika, mahabhashya, nyasa, laghu-kaumudi, balamanorama, tattvabodhini | kashika, bhashya, nyaas, laghukaumudi, balamanorama, tattvabodhini .txt | 3,983 / 1,702 / 3,432 / 1,254 / 2,914 / 2,477 sūtras. `<<sūtra>> [[7.2.1]]` citations → cross references; other markup in `markup::ashtadhyayi_to_html` |
| rv-padapatha, rv-padasvara, bloomfield, purana-index | concordances | |
| ganapatha | Panini/gaNapAThaH/mUlam/gaNapATha.csv | 241 gaṇas, linked to their sūtra by its quoted text, else its number (8 rows name none); members are search keys |
| apte-en, mw-en, borooah-en | dict_data/cologne/{ae,mwe,bor}.txt | English→Sanskrit (Cologne csl-orig, pinned commit + sha256: `scripts/fetch-cologne.sh`); SLP1 → Devanagari |
| `paradigms` + `paradigm_forms` | Heritage Declension A1–A5 (`heritage_decl`), B (`heritage_kridanta`, stem@root), Grammar (`heritage_conj`) | 375,970 tables, 6,222,354 form→table rows; noun/kṛdanta tables store only forms + one of 5 shared layouts |

## Not imported (duplicates of imported data)
- Heritage `san-eng` files (same tables as `san-san`, English labels), `vachaspatyam`/`kalpadruma` HK
  editions, `mw-itrans-rom`, `MW-bi`/`Apte-bi` (same text, ITRANS keys + noisy English reverse keys),
  `apte-prAtipadikam-sa` (used only for stem keys), `purANa-index` (non-Devanagari), `rv-padapATha-hk`
  (empty TSV; same as -dev), `kalpadruma-prathamA` (subset with prathamā headwords).
- `mw-heritage` (Heritage MW: same text as `mw`, some headwords missing) and JNU tiṅanta (forms covered by
  Heritage conjugation and vidyut): imported until importer version 9; the importer now deletes them.
- The bundle's Dhātupāṭha, Kāśikā, Nyāsa, Laghukaumudī, Bālamanoramā and Tattvabodhinī (older numbering,
  3,962 sūtras, many lost glyphs): replaced by ashtadhyayi.com. Its `shabda/data2.txt` is downloaded, not imported.
- `mUlam/` raw sources (balamanorama.txt, *-dump.txt, rv-base TITUS html/text).

## Known data caveats
- ॒…॑ are misused as quotes in Bālamanoramā / Tattvabodhinī → ‘…’; the opening one is usually missing in the
  source. In Kāśikā and Vasu they are real Vedic accents and stay.
- Some Bālamanoramā / Tattvabodhinī comments are filed under a neighbouring sūtra (e.g. पद्दन्नो… of 6.1.63
  under 6.1.61). They stay where the source has them; the sūtra they name is shown in bold on top.
- A handful of glyphs are still lost (U+FFFD or private-use characters, 25 places): shown as ◌, not guessed.
  `#` between a consonant and an independent vowel is repaired (मित#इ → मिति).
- Laghukaumudī's 8 prose passages between sūtras (keys `p1`…) are not imported: they have no sūtra.
- `apte-hi`: two records without content (भ्रश्, मुरल्) and two without a headword are dropped; some have a
  headword and grammar but no meaning.
- `dict_data/rAnADe…tar.gz` must be unpacked into a directory of the same name without `.gz`.

## Size (sans_dict, after `vacuum full`)
~1.84 GB: paradigm_forms 798 MB, entries 484 MB, paradigms 410 MB, entry_keys 138 MB.
