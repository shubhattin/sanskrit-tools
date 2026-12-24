# Sources of truth

What the app takes from where, and how primary and secondary layers combine. File formats, entry counts and
quirks of each source: `docs/data.md`. Endpoints: `docs/api.md`.

| Area | Primary | Alongside it |
|---|---|---|
| Dictionaries and reference works | 42 works in `dict_data/v2/` | – |
| Sūtras, Dhātupāṭha | ashtadhyayi.com (`sutras`, `dhatus`) | vidyut, same numbers |
| Verbs: तिङन्तम्, कृदन्तम् | vidyut-prakriya | Heritage `heritage_conj`, `heritage_kridanta` |
| Nouns: सुबन्तम् | vidyut-prakriya | curated `ashtadhyayi_shabda`; Heritage `heritage_decl` |
| Form → stem / root | vidyut kosha **and** `paradigm_forms`, together | – |
| Meter, sandhi, segmentation | vidyut (`chandas`, `sandhi`, `cheda`) | Gemini 4 Helium, to choose between readings |

## Dictionaries and reference works
All 42 works are read from `dict_data/v2/`, pinned and sha256-verified (registry: `src/import/sources.rs`).

| Origin | Works | What it owns |
|---|---|---|
| Cologne `csl-orig` v02 | 14 | Monier-Williams, Apte, Macdonell, BHSD, Śabdasāgara, Vācaspatyam, Śabdakalpadruma, Abhidhānacintāmaṇi, Abhidhānaratnamālā, Kṛdantarūpamālā, Purāṇa Index; English→Sanskrit: Apte, Monier-Williams, Borooah |
| ashtadhyayi.com | 11 | sūtra meanings (with Vasu's), Kāśikā, Mahābhāṣya, Nyāsa, Laghukaumudī, Bālamanoramā, Tattvabodhinī, vārttikas, kāvya prayogas, Dhātupāṭha |
| indic-dict | 16 | Apte (Hindi), Śabdārthakaustubha (Kannada), Saṃskṛtam–Tamil, Nyāyakośa, Upasargārthacandrikā, Amarakośa, Ākhyātacandrikā, Vedic rituals, computer terms, three dhātuvṛttis, Gaṇapāṭha, Ṛgveda padapāṭha and accents, Bloomfield's concordance |
| IndoWordNet | 1 | Sanskrit · Hindi · English synsets |

ashtadhyayi.com also fills the `sutras` and `dhatus` tables that entries link to. Their numbers are vidyut's too
(`6.1.077`, `01.0001`), so a sūtra in a derivation and a root in a table lead to the same page.

## Verbs
- **Vidyut (`vidyut-prakriya`) is what the UI shows and generates from.** It covers all 2,229 roots of the
  Dhātupāṭha, any upasargas and sanādi chain, names the suffix of every kṛdanta, and gives the derivation sūtra by
  sūtra.
- **Heritage (`heritage_conj`, `heritage_kridanta`) stays in Postgres for reverse lookup and as a fallback**: 2,937
  conjugations and 80,866 declined participle stems. Search then still finds rare and Vedic verb forms and declined
  causative or future participles.

## Nouns
- **Vidyut is primary**: any stem, compound, kṛdanta or taddhitānta is declined on request, with its derivation.
- **ashtadhyayi.com (`ashtadhyayi_shabda`) is the curated reference**: 9,007 declensions with meanings (Sanskrit for
  all; Hindi, English for some), and where the editors give them, derivation (व्युत्पत्तिः), notes, SK / LSK numbers
  and the rules the word depends on. It is the one to check irregular words against (सुधी, दधि, पथिन्, द्वि, अस्मद्).
  Words with several declensions are told apart by meaning (अधरः “below” is a pronoun, अधरः “lip” is not). It is
  listed first in `/api/paradigms`.
- **Heritage (`heritage_decl`) is for breadth**: 292,167 tables of 230,179 stems, many of them compounds.

All stored tables have one format (`paradigms`, `paradigm_forms`; `ParadigmTable` in `docs/api.md`).

## Form analysis
Every Sanskrit search (`/api/search`) asks two layers side by side and joins the lemmas both find:
- the **vidyut kosha**, an FST of the forms the grammar generates, embedded in the binary (built from our fork);
- **`paradigm_forms`** in Postgres, 6.4 million forms of `ashtadhyayi_shabda`, `heritage_decl`, `heritage_kridanta`
  and `heritage_conj`.

Neither contains the other, so together they give the best recall. Where they differ, the UI shows both analyses
with their source. The Cheda page (`/vidyut/cheda`) and the agent read from the same two layers.

## Meter, sandhi and AI
- Vidyut finds the candidates: meters (`chandas`), joins and splits (`sandhi`), and a segmentation of its own (`cheda`).
- Gemini 4 Helium (`google/gemini-helium`) reads the text and chooses where the grammar leaves several answers; it also
  gives meanings, the prose order and, when asked, a translation, in English or twelve Indian languages. Stem, case
  and tense come from vidyut's analyses; the AI states them only for a word vidyut does not know (a long compound, a
  name), and tables and derivations are vidyut's even then. Its choices are checked against the candidates and kept
  in Postgres (`ai_cache`), so each passage is paid for once.
- The dictionary agent (`/agent`) runs on Gemini 4 Helium by default, with GPT-6 Luna and Claude Sonnet 5.5 as options.
  It answers from the sources above through the same handlers as the site (`docs/agent.md`).
