//! Registry of works + per-source parsers. Each parser returns records in book
//! order; the DB layer assigns `seq` by position.

use super::ashtadhyayi;
use super::markup::{self, AshtaOpts, escape, sanitize_html, xref};
use super::{cologne, indowordnet};
use crate::translit::{deva_key, has_devanagari, nfc};
use anyhow::{Context, Result};
use regex::Regex;
use serde_json::{Value, json};
use std::path::Path;
use std::sync::LazyLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyKind {
  Headword,
  Pratipadika,
  Variant,
  Syn,
}

impl KeyKind {
  pub fn as_str(self) -> &'static str {
    match self {
      KeyKind::Headword => "headword",
      KeyKind::Pratipadika => "pratipadika",
      KeyKind::Variant => "variant",
      KeyKind::Syn => "syn",
    }
  }
}

#[derive(Default, Debug)]
pub struct Rec {
  pub headword: String,
  pub senses: Vec<String>,
  pub data: Option<Value>,
  pub sutra_id: Option<String>,
  /// Set directly for the Dhātupāṭha itself (`dhatus.number`)
  pub dhatu_number: Option<String>,
  /// Try to link to a unique Dhātupāṭha root with this SLP1 key
  pub dhatu_root_key: Option<String>,
  pub gloss_en: Option<String>,
  /// Extra SLP1 keys (the headword key is added automatically if Devanagari)
  pub keys: Vec<(String, KeyKind)>,
  /// Skip automatic headword key (English headwords)
  pub no_headword_key: bool,
}

#[derive(Clone, Copy, Debug)]
pub enum Kind {
  Lexicon,
  Thesaurus,
  DhatuWork,
  SutraCommentary,
  Concordance,
}

impl Kind {
  pub fn as_str(self) -> &'static str {
    match self {
      Kind::Lexicon => "lexicon",
      Kind::Thesaurus => "thesaurus",
      Kind::DhatuWork => "dhatu_work",
      Kind::SutraCommentary => "sutra_commentary",
      Kind::Concordance => "concordance",
    }
  }
}

pub struct Source {
  pub slug: &'static str,
  pub name: &'static str,
  pub short_name: &'static str,
  pub kind: Kind,
  pub src_lang: &'static str,
  pub tgt_lang: &'static str,
  pub description: &'static str,
  pub attribution: &'static str,
  pub sort_order: i32,
  /// Files (relative to the data dir) whose bytes make up the source hash
  pub files: &'static [&'static str],
  pub parse: fn(&Path) -> Result<Vec<Rec>>,
}

const ASHTA: &str =
  "Text: ashtadhyayi.com (open data at github.com/ashtadhyayi-com/data), used with credit.";
const INDIC_DICT: &str = "Babylon edition by the indic-dict stardict-sanskrit project.";
const CDSL: &str = "Digitization: Cologne Digital Sanskrit Dictionaries (csl-orig, CC BY-SA).";

pub fn all() -> Vec<Source> {
  vec![
    Source {
      slug: "mw",
      name: "Monier-Williams Sanskrit-English Dictionary",
      short_name: "MW",
      kind: Kind::Lexicon,
      src_lang: "sa",
      tgt_lang: "en",
      description: "Sir Monier Monier-Williams, A Sanskrit-English Dictionary (1899), with the Supplement. One entry per headword; senses in book order.",
      attribution: CDSL,
      sort_order: 10,
      files: &[cologne::MW.file],
      parse: |d| cologne::parse(d, &cologne::MW),
    },
    Source {
      slug: "apte",
      name: "Apte Practical Sanskrit-English Dictionary (1957)",
      short_name: "Apte",
      kind: Kind::Lexicon,
      src_lang: "sa",
      tgt_lang: "en",
      description: "V. S. Apte, The Practical Sanskrit-English Dictionary, revised and enlarged by P. K. Gode and C. G. Karve (1957–1959). Nominal headwords are often given declined (ज्ञानम्); stem forms are indexed too.",
      attribution: CDSL,
      sort_order: 20,
      files: &[cologne::APTE.file],
      parse: |d| cologne::parse(d, &cologne::APTE),
    },
    Source {
      slug: "apte-hi",
      name: "Apte Sanskrit-Hindi Dictionary",
      short_name: "आप्टे (हिन्दी)",
      kind: Kind::Lexicon,
      src_lang: "sa",
      tgt_lang: "hi",
      description: "V. S. Apte's Sanskrit dictionary in Hindi (Saṃskṛta-Hindī Kośa), with derivations. Nominal headwords are given declined; stem forms are indexed too.",
      attribution: INDIC_DICT,
      sort_order: 24,
      files: &["v2/indic-dict/apte-hi.babylon"],
      parse: |d| lexicon_babylon(d, "v2/indic-dict/apte-hi.babylon", apte_hi_senses),
    },
    Source {
      slug: "shabdartha-kaustubha",
      name: "Śabdārthakaustubha (Sanskrit-Kannada)",
      short_name: "कौस्तुभः",
      kind: Kind::Lexicon,
      src_lang: "sa",
      tgt_lang: "kn",
      description: "Chakravarti Srinivasa Gopalacharya, Śabdārthakaustubha: Sanskrit-Kannada dictionary with derivations, usage examples and citations.",
      attribution: INDIC_DICT,
      sort_order: 26,
      files: &["v2/indic-dict/shabdArtha_kaustubha.babylon"],
      parse: |d| {
        lexicon_babylon(
          d,
          "v2/indic-dict/shabdArtha_kaustubha.babylon",
          kaustubha_senses,
        )
      },
    },
    Source {
      slug: "samskritam-tamizham",
      name: "Saṃskṛta-Tamiḻ Dictionary (Visalakshi Ramani)",
      short_name: "தமிழ்",
      kind: Kind::Lexicon,
      src_lang: "sa",
      tgt_lang: "ta",
      description: "Visalakshi Ramani, Sanskrit-Tamil dictionary, with the Tamil transcription of each headword.",
      attribution: INDIC_DICT,
      sort_order: 27,
      files: &["v2/indic-dict/samskritam-tamizham_dictionary.babylon"],
      parse: parse_tamil,
    },
    Source {
      slug: "macdonell",
      name: "Macdonell Practical Sanskrit Dictionary",
      short_name: "Macdonell",
      kind: Kind::Lexicon,
      src_lang: "sa",
      tgt_lang: "en",
      description: "Arthur Anthony Macdonell, A Practical Sanskrit Dictionary (1929), with transliteration, accentuation and etymological analysis.",
      attribution: "Cologne Digital Sanskrit Dictionaries (csl-orig `md`).",
      sort_order: 28,
      files: &[cologne::MACDONELL.file],
      parse: |d| cologne::parse(d, &cologne::MACDONELL),
    },
    Source {
      slug: "shabda-sagara",
      name: "Shabda-Sagara Sanskrit-English Dictionary",
      short_name: "ŚS",
      kind: Kind::Lexicon,
      src_lang: "sa",
      tgt_lang: "en",
      description: "Wilson / Yates, Śabda-Sāgara (1900).",
      attribution: CDSL,
      sort_order: 30,
      files: &[cologne::SHABDA_SAGARA.file],
      parse: |d| cologne::parse(d, &cologne::SHABDA_SAGARA),
    },
    Source {
      slug: "bhsd",
      name: "Buddhist Hybrid Sanskrit Dictionary (Edgerton)",
      short_name: "BHSD",
      kind: Kind::Lexicon,
      src_lang: "sa",
      tgt_lang: "en",
      description: "Franklin Edgerton, Buddhist Hybrid Sanskrit Grammar and Dictionary, Vol. II (1953).",
      attribution: "Digitization: Cologne Digital Sanskrit Dictionaries (csl-orig, CC BY-NC-SA 3.0).",
      sort_order: 40,
      files: &[cologne::BHSD.file],
      parse: |d| cologne::parse(d, &cologne::BHSD),
    },
    Source {
      slug: "vacaspatyam",
      name: "Vācaspatyam",
      short_name: "वाचस्पत्यम्",
      kind: Kind::Lexicon,
      src_lang: "sa",
      tgt_lang: "sa",
      description: "Tārānātha Tarkavācaspati, Vācaspatyam — Sanskrit-Sanskrit encyclopaedic dictionary.",
      attribution: CDSL,
      sort_order: 50,
      files: &[cologne::VACASPATYAM.file],
      parse: |d| cologne::parse(d, &cologne::VACASPATYAM),
    },
    Source {
      slug: "kalpadruma",
      name: "Śabdakalpadruma",
      short_name: "कल्पद्रुमः",
      kind: Kind::Lexicon,
      src_lang: "sa",
      tgt_lang: "sa",
      description: "Rādhākāntadeva, Śabdakalpadruma — Sanskrit-Sanskrit encyclopaedic dictionary.",
      attribution: CDSL,
      sort_order: 60,
      files: &[cologne::KALPADRUMA.file],
      parse: |d| cologne::parse(d, &cologne::KALPADRUMA),
    },
    Source {
      slug: "nyayakosha",
      name: "Nyāyakośaḥ (Jhalkīkar)",
      short_name: "न्यायकोशः",
      kind: Kind::Lexicon,
      src_lang: "sa",
      tgt_lang: "sa",
      description: "Bhīmācārya Jhalkīkar, Nyāyakośa: dictionary of the technical terms of Nyāya and the other darśanas.",
      attribution: INDIC_DICT,
      sort_order: 64,
      files: &["v2/indic-dict/jhaLkI-bhIma-nyAya-koshaH.babylon"],
      parse: parse_nyayakosha,
    },
    Source {
      slug: "upasargarthachandrika",
      name: "Upasargārthacandrikā",
      short_name: "उपसर्गचन्द्रिका",
      kind: Kind::Lexicon,
      src_lang: "sa",
      tgt_lang: "sa",
      description: "Cārudeva Śāstrī, Upasargārthacandrikā: roots with each upasarga, their meanings shown by quotations from the literature.",
      attribution: INDIC_DICT,
      sort_order: 66,
      files: &["v2/indic-dict/upasargArthachandrikA.babylon"],
      parse: |d| lexicon_babylon(d, "v2/indic-dict/upasargArthachandrikA.babylon", article),
    },
    Source {
      slug: "amarakosha",
      name: "Amarakośa (ontology)",
      short_name: "अमरकोशः",
      kind: Kind::Thesaurus,
      src_lang: "sa",
      tgt_lang: "sa",
      description: "Amarakośa with synonym sets, verse references and semantic relations.",
      attribution: "Data from Smt. Amba Kulkarni / University of Hyderabad (SCL); Babylon edition by the indic-dict stardict-sanskrit project.",
      sort_order: 70,
      files: &["v2/indic-dict/amara-onto.babylon"],
      parse: parse_amara,
    },
    Source {
      slug: "abhidhanachintamani",
      name: "Abhidhānacintāmaṇi (Hemacandra)",
      short_name: "अभिधानचिन्तामणिः",
      kind: Kind::Thesaurus,
      src_lang: "sa",
      tgt_lang: "sa",
      description: "Hemacandra, Abhidhānacintāmaṇi: one entry per synonym set, with genders and the verse that lists it.",
      attribution: "Cologne Digital Sanskrit Dictionaries (csl-orig `abch`; GPL v3).",
      sort_order: 72,
      files: &["v2/cologne/abch.txt"],
      parse: cologne::parse_abhidhanachintamani,
    },
    Source {
      slug: "abhidhanaratnamala",
      name: "Abhidhānaratnamālā (Halāyudha)",
      short_name: "अभिधानरत्नमाला",
      kind: Kind::Thesaurus,
      src_lang: "sa",
      tgt_lang: "sa",
      description: "Halāyudha, Abhidhānaratnamālā: every word with the verse that teaches it and the words listed beside it.",
      attribution: "Cologne Digital Sanskrit Dictionaries (csl-orig `armh`).",
      sort_order: 74,
      files: &["v2/cologne/armh.txt"],
      parse: cologne::parse_abhidhanaratnamala,
    },
    Source {
      slug: "akhyatachandrika",
      name: "Ākhyātacandrikā",
      short_name: "आख्यातचन्द्रिका",
      kind: Kind::Thesaurus,
      src_lang: "sa",
      tgt_lang: "sa",
      description: "Synonymous verbs grouped by meaning, with chapter references.",
      attribution: INDIC_DICT,
      sort_order: 75,
      files: &["v2/indic-dict/AkhyAtachandrikA.babylon"],
      parse: parse_akhyata,
    },
    Source {
      slug: "indowordnet",
      name: "IndoWordNet (Sanskrit–Hindi–English)",
      short_name: "WordNet",
      kind: Kind::Thesaurus,
      src_lang: "sa",
      tgt_lang: "en",
      description: "Sanskrit synonym sets linked to Hindi and to the English WordNet, with definitions and examples in the three languages.",
      attribution: "IndoWordNet (CFILT, IIT Bombay), linked to the Princeton WordNet.",
      sort_order: 78,
      files: &[indowordnet::FILE],
      parse: indowordnet::parse,
    },
    Source {
      slug: "ranade-vedic-rituals",
      name: "Vedic Ritual Terms (Rānaḍe, Sanskrit-Hindi)",
      short_name: "रानडे",
      kind: Kind::Lexicon,
      src_lang: "sa",
      tgt_lang: "hi",
      description: "Glossary of Śrauta / Vedic ritual terminology with Hindi explanations and references.",
      attribution: INDIC_DICT,
      sort_order: 80,
      files: &["v2/indic-dict/rAnADe-vedic-rituals.babylon"],
      parse: parse_ranade,
    },
    Source {
      slug: "computer-shrikanta",
      name: "English-Sanskrit Computer Terms (Śrīkānta)",
      short_name: "Computer",
      kind: Kind::Lexicon,
      src_lang: "en",
      tgt_lang: "sa",
      description: "Āṅglasaṃskṛta-saṅgaṇaka-śabdakośa: English computing terms with Sanskrit equivalents. Search in English mode.",
      attribution: INDIC_DICT,
      sort_order: 90,
      files: &["v2/indic-dict/computer-shrIkAnta.babylon"],
      parse: parse_computer,
    },
    Source {
      slug: "apte-en",
      name: "Apte Student's English-Sanskrit Dictionary",
      short_name: "Apte E-S",
      kind: Kind::Lexicon,
      src_lang: "en",
      tgt_lang: "sa",
      description: "V. S. Apte, The Student's English-Sanskrit Dictionary (1884). Search in English mode.",
      attribution: "Cologne Digital Sanskrit Dictionaries (csl-orig `ae`).",
      sort_order: 91,
      files: &["v2/cologne/ae.txt"],
      parse: |d| cologne::parse_english(d, "v2/cologne/ae.txt"),
    },
    Source {
      slug: "mw-en",
      name: "Monier-Williams English-Sanskrit Dictionary",
      short_name: "MW E-S",
      kind: Kind::Lexicon,
      src_lang: "en",
      tgt_lang: "sa",
      description: "Monier Williams, A Dictionary, English and Sanskrit (1851). Search in English mode.",
      attribution: "Cologne Digital Sanskrit Dictionaries (csl-orig `mwe`).",
      sort_order: 92,
      files: &["v2/cologne/mwe.txt"],
      parse: |d| cologne::parse_english(d, "v2/cologne/mwe.txt"),
    },
    Source {
      slug: "borooah-en",
      name: "Borooah English-Sanskrit Dictionary",
      short_name: "Borooah",
      kind: Kind::Lexicon,
      src_lang: "en",
      tgt_lang: "sa",
      description: "Anundoram Borooah, A Practical English-Sanskrit Dictionary (1877). Search in English mode.",
      attribution: "Cologne Digital Sanskrit Dictionaries (csl-orig `bor`).",
      sort_order: 93,
      files: &["v2/cologne/bor.txt"],
      parse: |d| cologne::parse_english(d, "v2/cologne/bor.txt"),
    },
    Source {
      slug: "dhatupatha",
      name: "Pāṇinīya Dhātupāṭha",
      short_name: "धातुपाठः",
      kind: Kind::DhatuWork,
      src_lang: "sa",
      tgt_lang: "sa",
      description: "Roots with gaṇa, it-status, pada, transitivity, Sanskrit, English and Hindi meanings, meanings with upasargas and Dhātupāṭha number.",
      attribution: ASHTA,
      sort_order: 100,
      files: &[ashtadhyayi::DHATUS],
      parse: ashtadhyayi::parse_dhatupatha_entries,
    },
    Source {
      slug: "madhaviya-dhatuvrtti",
      name: "Mādhavīyā Dhātuvṛttiḥ",
      short_name: "माधवीया",
      kind: Kind::DhatuWork,
      src_lang: "sa",
      tgt_lang: "sa",
      description: "Sāyaṇa-Mādhava's commentary on the Dhātupāṭha.",
      attribution: INDIC_DICT,
      sort_order: 110,
      files: &["v2/indic-dict/mAdhavIya-dhAtu-vRtti.babylon"],
      parse: |d| dhatu_work(d, "v2/indic-dict/mAdhavIya-dhAtu-vRtti.babylon"),
    },
    Source {
      slug: "kshiratarangini",
      name: "Kṣīrataraṅgiṇī",
      short_name: "क्षीरतरङ्गिणी",
      kind: Kind::DhatuWork,
      src_lang: "sa",
      tgt_lang: "sa",
      description: "Kṣīrasvāmin's commentary on the Dhātupāṭha.",
      attribution: INDIC_DICT,
      sort_order: 120,
      files: &["v2/indic-dict/kShIratarangiNI.babylon"],
      parse: |d| dhatu_work(d, "v2/indic-dict/kShIratarangiNI.babylon"),
    },
    Source {
      slug: "dhatupradipa",
      name: "Dhātupradīpaḥ",
      short_name: "धातुप्रदीपः",
      kind: Kind::DhatuWork,
      src_lang: "sa",
      tgt_lang: "sa",
      description: "Maitreya-rakṣita's Dhātupradīpa.",
      attribution: INDIC_DICT,
      sort_order: 130,
      files: &["v2/indic-dict/dhAtupradIpa.babylon"],
      parse: |d| dhatu_work(d, "v2/indic-dict/dhAtupradIpa.babylon"),
    },
    Source {
      slug: "krdanta-rupa-mala",
      name: "Kṛdantarūpamālā",
      short_name: "कृदन्तरूपमाला",
      kind: Kind::DhatuWork,
      src_lang: "sa",
      tgt_lang: "sa",
      description: "S. Ramasubba Sastri, Kṛdantarūpamālā: kṛt derivatives of each root.",
      attribution: CDSL,
      sort_order: 140,
      files: &[cologne::KRDANTA.file],
      parse: |d| cologne::parse(d, &cologne::KRDANTA),
    },
    Source {
      slug: "ganapatha",
      name: "Gaṇapāṭhaḥ",
      short_name: "गणपाठः",
      kind: Kind::Thesaurus,
      src_lang: "sa",
      tgt_lang: "sa",
      description: "Pāṇinian gaṇas: each word-list with its governing sūtra. Searching a member word shows the gaṇas it belongs to.",
      attribution: INDIC_DICT,
      sort_order: 190,
      files: &[GANAPATHA, ashtadhyayi::SUTRAS],
      parse: parse_ganapatha,
    },
    Source {
      slug: "sutrartha-en",
      name: "Aṣṭādhyāyī Sūtrārtha (English & Breakdown)",
      short_name: "Meaning",
      kind: Kind::SutraCommentary,
      src_lang: "sa",
      tgt_lang: "en",
      description: "Every sūtra completed and taken apart: word division with cases, words carried over (anuvṛtti), governing adhikāras, sūtra type and Kaumudī numbers; many with an English explanation.",
      attribution: ASHTA,
      sort_order: 192,
      files: &[
        "v2/ashtadhyayi/sutraani/sutrartha_english.txt",
        ashtadhyayi::SUTRAS,
      ],
      parse: ashtadhyayi::parse_sutrartha,
    },
    Source {
      slug: "vasu-en",
      name: "Aṣṭādhyāyī of Pāṇini (S. C. Vasu)",
      short_name: "Vasu",
      kind: Kind::SutraCommentary,
      src_lang: "sa",
      tgt_lang: "en",
      description: "Śrīśa Chandra Vasu, The Aṣṭādhyāyī of Pāṇini (1891–1898): English translation and explanation of every sūtra, largely after the Kāśikā.",
      attribution: ASHTA,
      sort_order: 195,
      files: &[
        "v2/ashtadhyayi/sutraani/vasu_english.txt",
        ashtadhyayi::SUTRAS,
      ],
      parse: |d| {
        ashtadhyayi::commentary(
          d,
          "v2/ashtadhyayi/sutraani/vasu_english.txt",
          AshtaOpts {
            english: true,
            ..Default::default()
          },
        )
      },
    },
    Source {
      slug: "sutra-prayogas",
      name: "Kāvya Prayogas (Literary Examples)",
      short_name: "प्रयोगाः",
      kind: Kind::SutraCommentary,
      src_lang: "sa",
      tgt_lang: "sa",
      description: "Classical kāvya usages illustrating each sūtra, with citations and commentary notes.",
      attribution: ASHTA,
      sort_order: 198,
      files: &[
        "v2/ashtadhyayi/sutraani/sutra_prayogas.txt",
        ashtadhyayi::SUTRAS,
      ],
      parse: ashtadhyayi::parse_prayogas,
    },
    Source {
      slug: "kashika",
      name: "Kāśikāvṛttiḥ",
      short_name: "काशिका",
      kind: Kind::SutraCommentary,
      src_lang: "sa",
      tgt_lang: "sa",
      description: "Vāmana & Jayāditya's Kāśikā on the Aṣṭādhyāyī.",
      attribution: ASHTA,
      sort_order: 200,
      files: &["v2/ashtadhyayi/sutraani/kashika.txt", ashtadhyayi::SUTRAS],
      parse: |d| {
        ashtadhyayi::commentary(
          d,
          "v2/ashtadhyayi/sutraani/kashika.txt",
          AshtaOpts::default(),
        )
      },
    },
    Source {
      slug: "varttika",
      name: "Kātyāyana Vārttikapāṭha",
      short_name: "वार्त्तिकम्",
      kind: Kind::SutraCommentary,
      src_lang: "sa",
      tgt_lang: "sa",
      description: "Kātyāyana's vārttikas supplementing Pāṇini's sūtras.",
      attribution: ASHTA,
      sort_order: 202,
      files: &["v2/ashtadhyayi/sutraani/vartika.txt", ashtadhyayi::SUTRAS],
      parse: ashtadhyayi::parse_vartikas,
    },
    Source {
      slug: "mahabhashya",
      name: "Mahābhāṣyam (Patañjali)",
      short_name: "महाभाष्यम्",
      kind: Kind::SutraCommentary,
      src_lang: "sa",
      tgt_lang: "sa",
      description: "Patañjali's Mahābhāṣya with Kātyāyana's vārttikas, by sūtra.",
      attribution: ASHTA,
      sort_order: 205,
      files: &["v2/ashtadhyayi/sutraani/bhashya.txt", ashtadhyayi::SUTRAS],
      parse: |d| {
        ashtadhyayi::commentary(
          d,
          "v2/ashtadhyayi/sutraani/bhashya.txt",
          AshtaOpts {
            section_labels: true,
            ..Default::default()
          },
        )
      },
    },
    Source {
      slug: "nyasa",
      name: "Nyāsaḥ (Kāśikāvivaraṇapañjikā)",
      short_name: "न्यासः",
      kind: Kind::SutraCommentary,
      src_lang: "sa",
      tgt_lang: "sa",
      description: "Jinendrabuddhi's Nyāsa on the Kāśikā.",
      attribution: ASHTA,
      sort_order: 210,
      files: &["v2/ashtadhyayi/sutraani/nyaas.txt", ashtadhyayi::SUTRAS],
      parse: |d| {
        ashtadhyayi::commentary(d, "v2/ashtadhyayi/sutraani/nyaas.txt", AshtaOpts::default())
      },
    },
    Source {
      slug: "laghu-kaumudi",
      name: "Laghusiddhāntakaumudī",
      short_name: "लघुकौमुदी",
      kind: Kind::SutraCommentary,
      src_lang: "sa",
      tgt_lang: "sa",
      description: "Varadarāja's Laghusiddhāntakaumudī.",
      attribution: ASHTA,
      sort_order: 220,
      files: &[
        "v2/ashtadhyayi/sutraani/laghukaumudi.txt",
        ashtadhyayi::SUTRAS,
      ],
      parse: |d| {
        ashtadhyayi::commentary(
          d,
          "v2/ashtadhyayi/sutraani/laghukaumudi.txt",
          AshtaOpts::default(),
        )
      },
    },
    Source {
      slug: "balamanorama",
      name: "Bālamanoramā",
      short_name: "बालमनोरमा",
      kind: Kind::SutraCommentary,
      src_lang: "sa",
      tgt_lang: "sa",
      description: "Vāsudeva Dīkṣita's Bālamanoramā on the Siddhāntakaumudī.",
      attribution: ASHTA,
      sort_order: 230,
      files: &[
        "v2/ashtadhyayi/sutraani/balamanorama.txt",
        ashtadhyayi::SUTRAS,
      ],
      parse: |d| {
        ashtadhyayi::commentary(
          d,
          "v2/ashtadhyayi/sutraani/balamanorama.txt",
          AshtaOpts {
            accent_quotes: true,
            ..Default::default()
          },
        )
      },
    },
    Source {
      slug: "tattvabodhini",
      name: "Tattvabodhinī",
      short_name: "तत्त्वबोधिनी",
      kind: Kind::SutraCommentary,
      src_lang: "sa",
      tgt_lang: "sa",
      description: "Jñānendra Sarasvatī's Tattvabodhinī on the Siddhāntakaumudī.",
      attribution: ASHTA,
      sort_order: 240,
      files: &[
        "v2/ashtadhyayi/sutraani/tattvabodhini.txt",
        ashtadhyayi::SUTRAS,
      ],
      parse: |d| {
        ashtadhyayi::commentary(
          d,
          "v2/ashtadhyayi/sutraani/tattvabodhini.txt",
          AshtaOpts {
            accent_quotes: true,
            ..Default::default()
          },
        )
      },
    },
    Source {
      slug: "rv-padapatha",
      name: "Ṛgveda Saṃhitā & Padapāṭha (by pāda)",
      short_name: "ऋग्वेदः",
      kind: Kind::Concordance,
      src_lang: "sa",
      tgt_lang: "sa",
      description: "Every Ṛgveda pāda with location, accented saṃhitā text and padapāṭha.",
      attribution: "TITUS Ṛgveda text; Babylon edition by the indic-dict stardict-sanskrit project.",
      sort_order: 300,
      files: &["v2/indic-dict/rv-padapATha-dev.babylon"],
      parse: parse_rv_padapatha,
    },
    Source {
      slug: "rv-padasvara",
      name: "Ṛgveda accented word index",
      short_name: "ऋक्पदस्वरः",
      kind: Kind::Concordance,
      src_lang: "sa",
      tgt_lang: "sa",
      description: "Accented Ṛgveda words with their locations, glosses (Raṅganātha, Sāyaṇa, Wilson, Jamison–Brereton) and accent derivations.",
      attribution: "TITUS Ṛgveda text; Babylon edition by the indic-dict stardict-sanskrit project.",
      sort_order: 310,
      files: &["v2/indic-dict/rv-padasvara-dev.babylon"],
      parse: |d| lexicon_babylon(d, "v2/indic-dict/rv-padasvara-dev.babylon", article),
    },
    Source {
      slug: "bloomfield",
      name: "Bloomfield's Vedic Concordance",
      short_name: "Bloomfield",
      kind: Kind::Concordance,
      src_lang: "sa",
      tgt_lang: "en",
      description: "Maurice Bloomfield, A Vedic Concordance (1906): every mantra pāda with its occurrences.",
      attribution: INDIC_DICT,
      sort_order: 320,
      files: &["v2/indic-dict/bloomfield-vedic-sa.babylon"],
      parse: parse_bloomfield,
    },
    Source {
      slug: "purana-index",
      name: "Purāṇa Index",
      short_name: "पुराणानुक्रमणी",
      kind: Kind::Concordance,
      src_lang: "sa",
      tgt_lang: "en",
      description: "V. R. Ramachandra Dikshitar, The Purāṇa Index: proper names with Purāṇa references.",
      attribution: CDSL,
      sort_order: 330,
      files: &[cologne::PURANA_INDEX.file],
      parse: |d| cologne::parse(d, &cologne::PURANA_INDEX),
    },
  ]
}

// ---------------------------------------------------------------- helpers

/// Contiguous runs of the same headword → one record each.
fn group<T>(rows: Vec<(String, T)>) -> Vec<(String, Vec<T>)> {
  let mut out: Vec<(String, Vec<T>)> = Vec::new();
  for (h, b) in rows {
    match out.last_mut() {
      Some((lh, v)) if *lh == h => v.push(b),
      _ => out.push((h, vec![b])),
    }
  }
  out
}

// ---------------------------------------------------------------- Babylon

/// One record of a Babylon file.
#[derive(Debug, PartialEq)]
struct Babylon {
  /// `|`-separated headwords of the first line; the first is displayed.
  headwords: Vec<String>,
  /// HTML payload (remaining lines).
  body: String,
}

/// Babylon text: a `#key=value` header, then records separated by blank lines.
fn parse_babylon(text: &str) -> Vec<Babylon> {
  let mut out = Vec::new();
  let mut lines = text
    .trim_start_matches('\u{feff}')
    .lines()
    .map(str::trim_end)
    .skip_while(|l| l.is_empty() || l.starts_with('#'))
    .peekable();
  while lines.peek().is_some() {
    let rec: Vec<&str> = lines.by_ref().take_while(|l| !l.is_empty()).collect();
    let Some((first, body)) = rec.split_first() else {
      continue;
    };
    out.push(Babylon {
      headwords: first.split('|').map(|h| nfc(h.trim())).collect(),
      body: nfc(&body.join("\n")),
    });
  }
  out
}

fn read_indic_dict(dir: &Path, rel: &str) -> Result<String> {
  let p = dir.join(rel);
  std::fs::read_to_string(&p)
    .with_context(|| format!("reading {p:?} (run scripts/fetch-indic-dict.sh)"))
}

fn read_babylon(dir: &Path, rel: &str) -> Result<Vec<Babylon>> {
  Ok(parse_babylon(&read_indic_dict(dir, rel)?))
}

/// Headwords as printed: CSV quotes, commas and the `*` of bound forms
/// (`*कृत्`) trimmed, `:` typed for visarga restored, `अगस्तिः,अगस्त्यः` split.
fn babylon_headwords(raw: &[String]) -> Vec<String> {
  static COLON: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"([\u{0900}-\u{097F}]):").unwrap());
  let mut out: Vec<String> = Vec::new();
  for h in raw.iter().flat_map(|h| h.split(',')) {
    let h = h.trim_matches(|c: char| c.is_whitespace() || "\"*.‘’\u{200c}\u{200d}".contains(c));
    let h = COLON.replace_all(h, "$1ः").into_owned();
    if has_devanagari(&h) && !out.contains(&h) {
      out.push(h);
    }
  }
  out
}

/// Sense formatter of a Babylon dictionary: turns the record's payload into
/// HTML senses. It may also remove aliases that are not headwords.
type BabylonSenses = fn(&mut Vec<String>, &str) -> Vec<(String, String)>;

/// Contiguous records of one headword → one entry. A sense is `(head, text)`;
/// the head (grammar, derivation) is printed only where it changes.
fn lexicon_babylon(dir: &Path, rel: &str, senses: BabylonSenses) -> Result<Vec<Rec>> {
  Ok(babylon_recs(read_babylon(dir, rel)?, senses))
}

fn babylon_recs(records: Vec<Babylon>, senses: BabylonSenses) -> Vec<Rec> {
  let mut rows = Vec::new();
  for r in records {
    let mut names = babylon_headwords(&r.headwords);
    if names.is_empty() {
      continue;
    }
    let items = senses(&mut names, &r.body);
    rows.push((names.remove(0), (names, items)));
  }
  group(rows)
    .into_iter()
    .map(|(headword, records)| {
      let mut keys = Vec::new();
      let mut out = Vec::new();
      let mut last_head = None;
      for (aliases, items) in records {
        keys.extend(aliases.iter().map(|a| (deva_key(a), KeyKind::Variant)));
        for (head, text) in items {
          let shown = match last_head.as_ref() == Some(&head) && !text.is_empty() {
            true => "",
            false => head.as_str(),
          };
          let html = sanitize_html(format!("{shown} {text}").trim());
          if !html.is_empty() {
            out.push(html);
          }
          last_head = Some(head);
        }
      }
      Rec {
        headword,
        senses: out,
        keys,
        ..Default::default()
      }
    })
    .collect()
}

/// CSV leftovers of a cell: outer quotes, doubled quotes, `-` for empty.
fn csv_cell(s: &str) -> String {
  static QUOTES: LazyLock<Regex> = LazyLock::new(|| Regex::new("\"{2,}").unwrap());
  static WS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").unwrap());
  let s = s.trim();
  let s = match s.strip_prefix('"').and_then(|t| t.strip_suffix('"')) {
    Some(inner) => inner,
    None => s,
  };
  let s = QUOTES.replace_all(s, "\"");
  let s = WS.replace_all(&s, " ");
  let s = s.trim().trim_end_matches(',').trim_end();
  // `-`, `"`, `१. २.  ३.`: nothing but list numbers and punctuation.
  if s.chars().any(|c| c.is_alphabetic()) {
    s.to_string()
  } else {
    String::new()
  }
}

/// Escaped Hindi text: `पुं*` → पुं॰, `<अंशयति>` (a cited form) → bold,
/// `*` before a word, `#` list separators and `@` citation marks dropped.
fn apte_hi_html(s: &str) -> String {
  static ABBR: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"([\u{0900}-\u{097F}])\s?\*+").unwrap());
  static FORM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"&lt;\s*(.*?)\s*&gt;").unwrap());
  static HASH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r",?\s*#+\s*").unwrap());
  let s = s.replace("@ ", "").replace(['@', '\\'], "");
  let s = HASH.replace_all(s.trim_matches('#').trim_start_matches('*'), ", ");
  let s = ABBR.replace_all(&s, "$1॰");
  FORM
    .replace_all(&escape(&s), "<b>$1</b>")
    .replace("&#39;", "'")
    .replace("&quot;", "\"")
}

/// Apte (Hindi): `headword<br>grammar⇥H1⇥parts of a compound⇥NP⇥derivation<br>meaning`.
/// The level (`H1`) and class (`NP`) codes are the digitization's own.
fn apte_hi_senses(_: &mut Vec<String>, body: &str) -> Vec<(String, String)> {
  // 61 records repeat themselves after a stray row id: `अंगुलिः|969⇥स्त्री*…`.
  static REPEAT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\|\d+\t[\s\S]*$").unwrap());
  let body = REPEAT.replace(body, "");
  let mut parts = body.split("<br>").skip(1); // the headword again
  let cells: Vec<String> = parts
    .next()
    .unwrap_or("")
    .split('\t')
    .map(csv_cell)
    .collect();
  let cell = |i: usize| cells.get(i).map(String::as_str).unwrap_or("");
  let last = csv_cell(&parts.collect::<Vec<_>>().join(" "));
  // A row one column short ends with its derivation, not a meaning.
  let (derivation, last) = match cells.len() {
    4 => (last.as_str(), ""),
    _ => (cell(4), last.as_str()),
  };
  let mut head = Vec::new();
  if !cell(0).is_empty() {
    head.push(format!("<i>{}</i>", apte_hi_html(cell(0))));
  }
  if !cell(2).is_empty() {
    head.push(format!("({})", apte_hi_html(cell(2))));
  }
  if !derivation.is_empty() {
    head.push(format!("[{}]", apte_hi_html(derivation)));
  }
  let meaning: Vec<String> = cells
    .iter()
    .skip(5)
    .map(String::as_str)
    .chain([last])
    .filter(|s| !s.is_empty())
    .map(apte_hi_html)
    .collect();
  vec![(head.join(" "), meaning.join(" "))]
}

/// Śabdārthakaustubha: senses separated by the repeated headword, each a list
/// of `<b>label - </b>value` lines. Records of roots open with
/// `अर्द - गतौ याचने च (भ्वा० प० से)`, kept as the entry's first line.
fn kaustubha_senses(names: &mut Vec<String>, body: &str) -> Vec<(String, String)> {
  static LINE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^<b>\s*(.*?)\s*-?\s*</b>\s*(.*)$").unwrap());
  let mut title = String::new();
  let mut out = Vec::new();
  let mut head = String::new();
  let mut text: Vec<String> = Vec::new();
  let mut flush = |head: &mut String, text: &mut Vec<String>| {
    if !head.is_empty() || !text.is_empty() {
      out.push((std::mem::take(head), std::mem::take(text).join("<br>")));
    }
  };
  for line in body.split("<br>").map(str::trim).filter(|l| !l.is_empty()) {
    match LINE.captures(line) {
      // The headword (or a slip of it) between senses.
      None => {
        flush(&mut head, &mut text);
        if title.is_empty() {
          title = line.to_string();
        }
      }
      Some(c) => {
        let value = escape(&c[2]).replace("&#39;", "'").replace("&quot;", "\"");
        match &c[1] {
          _ if value.is_empty() => {}
          "पदविभागः" => head = format!("<i>{value}</i>"),
          "कन्नडार्थः" => text.push(value),
          label => text.push(format!("<b>{label}</b> {value}")),
        }
      }
    }
  }
  flush(&mut head, &mut text);
  if !title.is_empty() && !names.iter().any(|n| *n == title) {
    // Words of a root's meaning (गतौ, याचने) were listed as aliases too.
    if let Some((_, artha)) = title.split_once(" - ") {
      let artha = artha.split('(').next().unwrap_or("").to_string();
      let first = names[0].clone();
      names.retain(|n| *n == first || !artha.split_whitespace().any(|w| w == n));
    }
    let title = format!("<b>{}</b>", escape(&title));
    match out.first_mut() {
      Some((_, t)) if t.is_empty() => *t = title,
      Some((_, t)) => *t = format!("{title}<br>{t}"),
      None => out.push((String::new(), title)),
    }
  }
  out
}

/// An article in HTML as it is: the headword repeated on the first line is
/// dropped (it is shown separately), `**bold**`, `[^१]` notes, `{a|b}` form
/// lists and table cells are made HTML.
fn article(names: &mut Vec<String>, body: &str) -> Vec<(String, String)> {
  static BOLD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\*\*(.+?)\*\*").unwrap());
  static NOTE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[\^([^\]]+)\]").unwrap());
  static FORMS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\{([^{}<>]*)\}").unwrap());
  static TAMIL_CLASS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"([\u{0B80}-\u{0BFF}])([234])").unwrap());
  let body = match body.split_once("<br>") {
    Some((first, rest)) if babylon_headwords(&[first.to_string()]).first() == names.first() => {
      rest.trim_start_matches("<br>")
    }
    _ => body,
  };
  let body = body.replace("</td>", " ").replace("</tr>", "<br>");
  let body = BOLD.replace_all(&body, "<b>$1</b>").replace("**", "");
  let body = NOTE.replace_all(&body, "<sup>$1</sup>");
  // Consonant classes of the Tamil transcription: `ச’ரத்3`.
  let body = TAMIL_CLASS.replace_all(&body, "$1<sup>$2</sup>");
  let body = FORMS.replace_all(&body, |c: &regex::Captures| {
    format!("<b>{}</b>", c[1].replace('|', " / "))
  });
  vec![(String::new(), body.into_owned())]
}

/// Eight headwords are followed by the page number of the print.
fn parse_ranade(dir: &Path) -> Result<Vec<Rec>> {
  let mut records = read_babylon(dir, "v2/indic-dict/rAnADe-vedic-rituals.babylon")?;
  for h in records.iter_mut().flat_map(|r| &mut r.headwords) {
    let end = h
      .trim_end_matches(|c: char| c.is_ascii_digit() || c == ' ')
      .len();
    h.truncate(end);
  }
  Ok(babylon_recs(records, article))
}

/// Three articles of the Nyāyakośa are run into the one before them, as
/// `<विसर्गः. text`: they get their own record.
fn parse_nyayakosha(dir: &Path) -> Result<Vec<Rec>> {
  let text = read_indic_dict(dir, "v2/indic-dict/jhaLkI-bhIma-nyAya-koshaH.babylon")?;
  Ok(nyaya_recs(&text))
}

fn nyaya_recs(text: &str) -> Vec<Rec> {
  static RUN_IN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\n<([^\s<>.]+)\. ").unwrap());
  // `निगद :`
  static VISARGA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m) :$").unwrap());
  let text = RUN_IN.replace_all(text, "\n\n$1\n");
  babylon_recs(parse_babylon(&VISARGA.replace_all(&text, "ः")), article)
}

/// The Tamil dictionary's Devanagari was converted from its Tamil
/// transcription: digits (consonant class) and entry numbers are left in it,
/// `औ` became `ॆळ`, and `ष` is split off (`मे षः`).
fn parse_tamil(dir: &Path) -> Result<Vec<Rec>> {
  let records = read_babylon(dir, "v2/indic-dict/samskritam-tamizham_dictionary.babylon")?;
  Ok(tamil_recs(records))
}

fn tamil_recs(mut records: Vec<Babylon>) -> Vec<Rec> {
  static NOISE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[0-9.!’;]+").unwrap());
  static SPLIT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"([\u{0900}-\u{097F}])\s+ष").unwrap());
  for r in &mut records {
    // Only the first name is Devanagari; the others are Tamil and Latin.
    r.headwords.truncate(1);
    if let Some(h) = r.headwords.first_mut() {
      let clean = NOISE.replace_all(h, "").replace("ॆळ", "ौ");
      *h = SPLIT.replace_all(&clean, "${1}ष").into_owned();
    }
  }
  babylon_recs(records, article)
}

fn parse_computer(dir: &Path) -> Result<Vec<Rec>> {
  let rows = read_babylon(dir, "v2/indic-dict/computer-shrIkAnta.babylon")?
    .into_iter()
    .filter_map(|r| Some((r.headwords.into_iter().next()?, r.body)))
    .collect();
  Ok(
    group(rows)
      .into_iter()
      .map(|(h, bodies)| {
        let senses: Vec<String> = bodies.iter().map(|b| sanitize_html(b)).collect();
        let gloss_en = Some(format!("{h}\n{}", markup::english_gloss(&senses)));
        Rec {
          headword: h,
          senses,
          gloss_en,
          no_headword_key: true,
          ..Default::default()
        }
      })
      .collect(),
  )
}

// ---------------------------------------------------------------- thesauri

fn links_list(list: &str, sep: char) -> String {
  list
    .split(sep)
    .map(str::trim)
    .filter(|s| !s.is_empty())
    .map(|w| xref(&w.replace('_', " "), ""))
    .collect::<Vec<_>>()
    .join(", ")
}

/// `headword gender। <br> meaning <br> समानार्थक:a,b <br> 1।1।6।1।1 <br> verse
/// <br> relation : c,d …`
fn parse_amara(dir: &Path) -> Result<Vec<Rec>> {
  let records = read_babylon(dir, "v2/indic-dict/amara-onto.babylon")?;
  Ok(amara_recs(records))
}

fn amara_recs(records: Vec<Babylon>) -> Vec<Rec> {
  static REF: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d+।\d+।\d+।\d+।\d+$").unwrap());
  let rows = records
    .into_iter()
    .filter_map(|r| Some((r.headwords.first()?.replace('_', " "), r.body)))
    .collect();
  group(rows)
    .into_iter()
    .map(|(h, bodies)| {
      let mut senses = Vec::new();
      let mut synsets = Vec::new();
      let mut refs = Vec::new();
      for body in bodies {
        let mut parts = Vec::new();
        for line in body.split("<br>").map(str::trim).filter(|l| !l.is_empty()) {
          if let Some(list) = line.strip_prefix("समानार्थक:") {
            synsets.push(
              list
                .split(',')
                .map(|s| s.trim().replace('_', " "))
                .collect::<Vec<_>>(),
            );
            parts.push(format!("<b>समानार्थकाः</b> {}", links_list(list, ',')));
          } else if REF.is_match(line) {
            refs.push(line.to_string());
            parts.push(format!(r#"<span class="ref">{}</span>"#, escape(line)));
          } else if let Some((label, list)) =
            line.split_once(" : ").or_else(|| line.split_once(": "))
          {
            let label = label.trim();
            if label.chars().count() <= 24 && !list.trim().is_empty() && has_devanagari(list) {
              parts.push(format!(
                "<b>{}</b> {}",
                escape(label),
                links_list(list, ',')
              ));
            } else {
              parts.push(escape(line));
            }
          } else {
            parts.push(escape(&line.replace('_', " ")));
          }
        }
        senses.push(parts.join("<br>"));
      }
      Rec {
        headword: h,
        senses,
        data: Some(json!({ "synonyms": synsets, "refs": refs })),
        ..Default::default()
      }
    })
    .collect()
}

/// `meaning|verb|verb` / `meaning<br>1.1.1<br>verb verb`: one entry per
/// meaning, found by each of its verbs. `[a]` are notes of the digitization,
/// `(छ)` marks Vedic verbs.
fn parse_akhyata(dir: &Path) -> Result<Vec<Rec>> {
  Ok(akhyata_recs(read_babylon(
    dir,
    "v2/indic-dict/AkhyAtachandrikA.babylon",
  )?))
}

fn akhyata_recs(records: Vec<Babylon>) -> Vec<Rec> {
  static NOTE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s*\[[^\]]*\]").unwrap());
  static MARK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s*\([^)]*\)?").unwrap());
  // Gati/cvi/locative preverbs that the source splits off from करोति/कुरुते.
  const PREVERBS: &[&str] = &[
    "अधः",
    "तिरः",
    "उररी",
    "ऊरी",
    "ऊररी",
    "अङ्गी",
    "मनसि",
    "उरसि",
    "चित्ते",
  ];
  records
    .into_iter()
    .filter_map(|r| {
      let names: Vec<String> = r
        .headwords
        .iter()
        .map(|h| NOTE.replace_all(h, "").trim().to_string())
        .filter(|h| has_devanagari(h))
        .collect();
      let (artha, raw_verbs) = names.split_first()?;
      let mut verbs: Vec<String> = Vec::with_capacity(raw_verbs.len());
      let mut it = raw_verbs.iter().peekable();
      while let Some(v) = it.next() {
        if PREVERBS.contains(&v.as_str())
          && let Some(next) = it.next()
        {
          verbs.push(format!("{v} {next}"));
        } else {
          verbs.push(v.clone());
        }
      }
      let num = r.body.split("<br>").nth(1).unwrap_or("");
      let num = NOTE.replace_all(num, "").trim().to_string();
      let bare = |v: &str| MARK.replace_all(v, "").trim().to_string();
      let mut title = format!("<b>{}</b>", escape(artha));
      if !num.is_empty() {
        title.push_str(&format!(r#" <span class="ref">{}</span>"#, escape(&num)));
      }
      let list = verbs
        .iter()
        .map(|v| markup::link(v, &bare(v)))
        .collect::<Vec<_>>()
        .join(", ");
      Some(Rec {
        headword: artha.clone(),
        senses: vec![format!("{title}<br>{list}")],
        data: Some(json!({
          "ref": num,
          "synonyms": [verbs.iter().map(|v| bare(v)).collect::<Vec<_>>()],
        })),
        keys: verbs
          .iter()
          .map(|v| (deva_key(&bare(v)), KeyKind::Syn))
          .collect(),
        ..Default::default()
      })
    })
    .collect()
}

// ---------------------------------------------------------------- dhātu works

fn deva_digits(s: &str) -> String {
  s.chars()
    .map(|c| match c {
      '०'..='९' => char::from_digit(c as u32 - '०' as u32, 10).unwrap(),
      c => c,
    })
    .collect()
}

/// Commentaries on the Dhātupāṭha, headed by the root as they cite it.
fn dhatu_work(dir: &Path, rel: &str) -> Result<Vec<Rec>> {
  let rows = read_babylon(dir, rel)?
    .into_iter()
    .filter_map(|r| Some((r.headwords.into_iter().next()?, r.body)))
    .collect();
  Ok(
    group(rows)
      .into_iter()
      .map(|(h, bodies)| Rec {
        dhatu_root_key: Some(deva_key(&h)),
        senses: bodies.iter().map(|b| sanitize_html(b)).collect(),
        headword: h,
        ..Default::default()
      })
      .collect(),
  )
}

// ---------------------------------------------------------------- concordances

/// `1 1 1 a<br>saṃhitā<br>padapāṭha`, headed by the unaccented pāda.
fn parse_rv_padapatha(dir: &Path) -> Result<Vec<Rec>> {
  let records = read_babylon(dir, "v2/indic-dict/rv-padapATha-dev.babylon")?;
  Ok(padapatha_recs(records))
}

fn padapatha_recs(records: Vec<Babylon>) -> Vec<Rec> {
  static LOC: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(\d+)\s+(\d+)(?:_\((\d+)\))?\s+(\d+)\s+([a-z])$").unwrap());
  let rows = records
    .into_iter()
    .filter_map(|r| Some((r.headwords.into_iter().next()?, r.body)))
    .collect();
  group(rows)
    .into_iter()
    .map(|(h, bodies)| {
      let mut locs = Vec::new();
      let senses = bodies
        .iter()
        .map(|body| {
          let (first, rest) = body.split_once("<br>").unwrap_or((body.as_str(), ""));
          match LOC.captures(first.trim()) {
            Some(c) => {
              locs.push(json!({
                "mandala": c[1].parse::<u32>().ok(),
                "sukta": c[2].parse::<u32>().ok(),
                "rk": c[4].parse::<u32>().ok(),
                "pada": &c[5],
              }));
              format!(
                r#"<span class="ref">ऋ॰ {}.{}.{}{}</span><br>{}"#,
                &c[1],
                &c[2],
                &c[4],
                &c[5],
                sanitize_html(rest)
              )
            }
            None => sanitize_html(body),
          }
        })
        .collect();
      Rec {
        headword: h,
        senses,
        data: Some(json!({ "locations": locs })),
        ..Default::default()
      }
    })
    .collect()
}

/// A transliteration pass over the references turned `c` into `ch` and `Ś`
/// into `;S` (`AV;S.11.6.2ch` = AVŚ.11.6.2c).
fn parse_bloomfield(dir: &Path) -> Result<Vec<Rec>> {
  static PADA_C: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(\d)ch\b").unwrap());
  let rows = read_babylon(dir, "v2/indic-dict/bloomfield-vedic-sa.babylon")?
    .into_iter()
    .filter_map(|r| Some((r.headwords.into_iter().next()?, r.body)))
    .collect();
  Ok(
    group(rows)
      .into_iter()
      .map(|(h, bodies)| Rec {
        headword: h,
        senses: bodies
          .iter()
          .map(|b| {
            let b = b.replace(";S", "Ś").replace(" etch.", " etc.");
            sanitize_html(&PADA_C.replace_all(&b, "${1}c"))
          })
          .collect(),
        ..Default::default()
      })
      .collect(),
  )
}

// ---------------------------------------------------------------- gaṇapāṭha

/// Sūtra of a gaṇa: the one whose text it quotes when that is unambiguous (two
/// rows have a wrong or missing number), else the printed number.
fn gana_sutra(sutras: &[(String, String)], text: &str, num: &str) -> Option<String> {
  let key = deva_key(text);
  let mut quoted = sutras
    .iter()
    .filter(|(_, t)| !key.is_empty() && deva_key(t) == key);
  if let (Some((id, _)), None) = (quoted.next(), quoted.next()) {
    return Some(id.clone());
  }
  let id = markup::sutra_id(num)?;
  sutras.iter().any(|(k, _)| *k == id).then_some(id)
}

const GANAPATHA: &str = "v2/indic-dict/gaNapATha.csv";

/// `name`sūtra`१।१।२७`member। member। …`
fn parse_ganapatha(dir: &Path) -> Result<Vec<Rec>> {
  let sutras = ashtadhyayi::parse_sutras(dir)?;
  let text = read_indic_dict(dir, GANAPATHA)?;
  let mut out = Vec::new();
  for line in text.lines().filter(|l| !l.trim().is_empty()) {
    let f: Vec<&str> = line.split('`').map(str::trim).collect();
    if f.len() < 4 {
      continue;
    }
    let name = crate::translit::nfc(f[0]);
    let num = deva_digits(f[2]).replace('।', ".");
    let sutra_id = gana_sutra(&sutras, f[1], &num);
    let members: Vec<String> = f[3]
      .split('।')
      .map(|m| crate::translit::nfc(m.trim()))
      .filter(|m| !m.is_empty() && *m != name)
      .collect();
    let links = members
      .iter()
      .map(|m| xref(m, ""))
      .collect::<Vec<_>>()
      .join(" · ");
    let keys = members
      .iter()
      .map(|m| (deva_key(m), KeyKind::Variant))
      .filter(|(k, _)| !k.is_empty())
      .collect();
    out.push(Rec {
      headword: name,
      senses: vec![
        format!(
          r#"<b>{}</b> <span class="ref">{}</span>"#,
          escape(f[1]),
          escape(f[2])
        ),
        links,
      ],
      sutra_id,
      data: Some(json!({ "members": members.len() })),
      keys,
      ..Default::default()
    });
  }
  Ok(out)
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn babylon_records() {
    let text = "\n#stripmethod=keep\n#bookname=x\n\nअः|अ\nअः<br>a\n\n\nअंश\nअंश<br>b\nc\n";
    let recs = parse_babylon(text);
    assert_eq!(recs.len(), 2);
    assert_eq!(recs[0].headwords, ["अः", "अ"]);
    assert_eq!(recs[1].body, "अंश<br>b\nc");
  }

  #[test]
  fn babylon_headword_cleanup() {
    let f = |h: &[&str]| babylon_headwords(&h.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    assert_eq!(f(&["\"अगस्तिः,अगस्त्यः\""]), ["अगस्तिः", "अगस्त्यः"]);
    assert_eq!(f(&["अपस्मृति:"]), ["अपस्मृतिः"]);
    assert_eq!(f(&["*कृत्", "*कृत्"]), ["कृत्"]);
    assert!(f(&["\""]).is_empty());
  }

  #[test]
  fn apte_hindi() {
    let text = "अंशः|अंश\nअंशः<br>पुं*\tH1\t-\tNP\tअंश्+अच्<br>\"हिस्सा, भाग\"\n\n\
      अंशः|अंश\nअंशः<br>पुं*\tH1\t-\tNP\tअंश्+अच्<br>कंधा\n\n\
      अंश्\nअंश्<br>\"चुरा* उभ* <अंशयति>\"\tH2\tवि-अंश्\tD\t-<br>\"\"\"बांटना\"\"\"";
    let recs = babylon_recs(parse_babylon(text), apte_hi_senses);
    assert_eq!(recs.len(), 2);
    assert_eq!(recs[0].headword, "अंशः");
    assert_eq!(recs[0].senses, ["<i>पुं॰</i> [अंश्+अच्] हिस्सा, भाग", "कंधा"]);
    assert!(recs[0].keys.contains(&("aMSa".into(), KeyKind::Variant)));
    assert_eq!(
      recs[1].senses,
      ["<i>चुरा॰ उभ॰ <b>अंशयति</b></i> (वि-अंश्) \"बांटना\""]
    );
    // Self-repeating and short rows.
    let f = |b: &str| apte_hi_senses(&mut vec![], b).remove(0);
    assert_eq!(
      f("अ<br>पुं*\tH1\t-\tNP\t-<br>अंगुलिः|969\tपुं*\tH1\t-\tNP\t-<br>अंगुलि"),
      ("<i>पुं॰</i>".into(), "अंगुलिः".into())
    );
    assert_eq!(
      f("अ<br>पुं*\tH1\t-\tNP<br>\"पुर् + कुषन्\"").0,
      "<i>पुं॰</i> [पुर् + कुषन्]"
    );
  }

  #[test]
  fn kaustubha() {
    let text = "अर्द|गतौ|याचने|अर्दति\nअर्द - गतौ याचने च (भ्वा० प०) अर्दति ।<br><br>\
      <b>पदविभागः - </b>धातुः<br><b>कन्नडार्थः - </b>ನಡೆ<br><br>\
      अर्द - गतौ याचने च (भ्वा० प०) अर्दति ।<br><br><b>पदविभागः - </b>धातुः<br>\
      <b>कन्नडार्थः - </b>ಬೇಡು<br><b>विस्तारः - </b>\"क\"< ख<br><br>\n\n\
      अंश\nअंश<br><br><b>पदविभागः - </b>पुल्लिङ्गः<br><b>कन्नडार्थः - </b>ಪಾಲು<br><br>";
    let recs = babylon_recs(parse_babylon(text), kaustubha_senses);
    assert_eq!(recs[0].headword, "अर्द");
    assert_eq!(recs[0].keys, [("ardati".into(), KeyKind::Variant)]);
    assert_eq!(
      recs[0].senses,
      [
        "<i>धातुः</i> <b>अर्द - गतौ याचने च (भ्वा० प०) अर्दति ।</b><br>ನಡೆ",
        "ಬೇಡು<br><b>विस्तारः</b> \"क\"&lt; ख"
      ]
    );
    assert_eq!(recs[1].senses, ["<i>पुल्लिङ्गः</i> ಪಾಲು"]);
  }

  fn babylon(text: &str) -> Vec<Babylon> {
    parse_babylon(text)
  }

  #[test]
  fn articles() {
    let r = babylon_recs(
      babylon(
        "अंहस्पतिः|अंहस्पति\nअंहस्पतिः<br><br>क्षयमासः[^१] ।<br><br>[^१] **व्या**\n\n\
         अज्|प्राज्\n- {अज्|प्राज्}<br>- अज् (अज गतौ)।<br>- 'रथात्' <b>इति</b>",
      ),
      article,
    );
    assert_eq!(r[0].headword, "अंहस्पतिः");
    assert_eq!(r[0].keys, [("aMhaspati".into(), KeyKind::Variant)]);
    assert_eq!(
      r[0].senses,
      ["क्षयमासः<sup>१</sup> ।<br><br><sup>१</sup> <b>व्या</b>"]
    );
    assert_eq!(r[1].keys, [("prAj".into(), KeyKind::Variant)]);
    assert_eq!(
      r[1].senses,
      ["- <b>अज् / प्राज्</b><br>- अज् (अज गतौ)।<br>- 'रथात्' <b>इति</b>"]
    );
  }

  #[test]
  fn nyayakosha_run_in_articles() {
    let r = nyaya_recs(
      "विसंवादः|विसंवाद\nविसंवादः<br><br>विरुद्धवादः ।\n<विसर्गः. १ त्यागः ।\n\nनिगद :\nनिगद :<br>पाठः",
    );
    let names: Vec<_> = r.iter().map(|r| r.headword.as_str()).collect();
    assert_eq!(names, ["विसंवादः", "विसर्गः", "निगदः"]);
    assert_eq!(r[1].senses, ["१ त्यागः ।"]);
    assert_eq!(r[2].keys, []);
  }

  #[test]
  fn tamil() {
    let r = tamil_recs(babylon(
      "शरणम्|சரணம்|sharaNam\n<b>ச’ரணம்</b> : புகலிடம்.\n\n1691. मे षः|மே ஷ:|mE ShaH\n<b>மேஷ:</b> : ஆடு.\n\n\
       चॆळ’रिः|செளரி:|cheLa’riH\n<b>சௌரி: த4</b> : x",
    ));
    assert_eq!(r[0].headword, "शरणम्");
    assert!(r[0].keys.is_empty());
    assert_eq!(r[0].senses, ["<b>ச’ரணம்</b> : புகலிடம்."]);
    assert_eq!(r[1].headword, "मेषः");
    assert_eq!(r[2].headword, "चौरिः");
    assert_eq!(r[2].senses, ["<b>சௌரி: த<sup>4</sup></b> : x"]);
  }

  #[test]
  fn thesauri() {
    let r = amara_recs(babylon(
      "स्वर्ग\nस्वर्ग पुं। <br><br> समानार्थक:स्वर्ग,सुर_लोक <br><br> 1।1।6।1।2 <br><br> अवयव : देवसभा",
    ));
    assert_eq!(
      r[0].senses,
      [
        r#"स्वर्ग पुं।<br><b>समानार्थकाः</b> <a data-q="स्वर्ग">स्वर्ग</a>, <a data-q="सुर लोक">सुर लोक</a><br><span class="ref">1।1।6।1।2</span><br><b>अवयव</b> <a data-q="देवसभा">देवसभा</a>"#
      ]
    );
    assert_eq!(r[0].data.as_ref().unwrap()["refs"][0], "1।1।6।1।2");
    let r = akhyata_recs(babylon(
      "प्राणवृत्तिषु[a]|प्राणिति|तौति(छ)\nप्राणवृत्तिषु[a]<br>1.1.5क<br>प्राणिति तौति(छ)\n\n\
       अनादरे|अधः|करोति|तिरः|कुरुते[ab]\nअनादरे<br>1.2.3<br>अधः करोति तिरः कुरुते",
    ));
    assert_eq!(r[0].headword, "प्राणवृत्तिषु");
    assert_eq!(
      r[0].keys,
      [
        ("prARiti".into(), KeyKind::Syn),
        ("tOti".into(), KeyKind::Syn)
      ]
    );
    assert_eq!(
      r[0].senses,
      [
        r#"<b>प्राणवृत्तिषु</b> <span class="ref">1.1.5क</span><br><a data-q="प्राणिति">प्राणिति</a>, <a data-q="तौति">तौति(छ)</a>"#
      ]
    );
    assert_eq!(
      r[1].keys,
      [
        ("aDaHkaroti".into(), KeyKind::Syn),
        ("tiraHkurute".into(), KeyKind::Syn)
      ]
    );
    assert_eq!(
      r[1].senses,
      [
        r#"<b>अनादरे</b> <span class="ref">1.2.3</span><br><a data-q="अधः करोति">अधः करोति</a>, <a data-q="तिरः कुरुते">तिरः कुरुते</a>"#
      ]
    );
    let t = tamil_recs(babylon("1551. परिचारक;|பரிசாளன்\nx"));
    assert_eq!(t[0].headword, "परिचारक");
  }

  #[test]
  fn padapatha() {
    let r = padapatha_recs(babylon("अग्निमीळे\n1 1 1 a<br>अ॒ग्निमी॑ळे<br>अ॒ग्निम् ई॒ळे"));
    assert_eq!(
      r[0].senses,
      [r#"<span class="ref">ऋ॰ 1.1.1a</span><br>अ॒ग्निमी॑ळे<br>अ॒ग्निम् ई॒ळे"#]
    );
    assert_eq!(r[0].data.as_ref().unwrap()["locations"][0]["sukta"], 1);
  }

  /// The HTML contract of `docs/api.md`: known tags only, well-formed, no
  /// source markup left.
  fn check_html(src: &Source, html: &str) {
    let slug = src.slug;
    static TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<[^>]*>").unwrap());
    static ALLOWED: LazyLock<Regex> = LazyLock::new(|| {
      Regex::new(
        r#"^<(?:br|/?(?:b|i|small|sup|sub)|/span|/a|span class="(?:page|ref|sa)"|span class="lost" title="[^"]*"|a data-q="[^"]+"(?: rel="[^"]*")?|a href="https?://[^"]+"(?: [a-z]+="[^"]*")*)>$"#,
      )
      .unwrap()
    });
    static LEFT: LazyLock<Regex> = LazyLock::new(|| {
      Regex::new(
        r"[<>¦🞄∙€━▪ⒶⒷⒸⒹⒺⓃ〔〕\u{FFFD}]|[{][#@%{]|[#@%}][}]|\[Page|Lbody|&lt;/?[A-Za-z]+ ?/?&gt;",
      )
      .unwrap()
    });
    let mut open: Vec<&str> = Vec::new();
    for t in TAG.find_iter(html).map(|m| m.as_str()) {
      assert!(ALLOWED.is_match(t), "{slug}: {t} in {html}");
      let name = t.trim_matches(['<', '>', '/']);
      let name = name.split(' ').next().unwrap();
      if t.starts_with("</") {
        assert_eq!(open.pop(), Some(name), "{slug}: {html}");
      } else if name != "br" {
        open.push(name);
      }
    }
    assert!(open.is_empty(), "{slug}: unclosed {open:?} in {html}");
    let text = TAG.replace_all(html, " ");
    assert!(!text.contains(['<', '>', '\u{FFFD}']), "{slug}: {text}");
    // Stray braces and quoted HTML tags are text in the other sources.
    let cologne = src.files[0].starts_with("v2/cologne/");
    assert!(
      !cologne || LEFT.find(&text).is_none(),
      "{slug}: {:?} left in {text}",
      LEFT.find(&text)
    );
    // Bare SLP1 bodies must come out entirely in Devanagari.
    if matches!(slug, "vacaspatyam" | "kalpadruma") {
      let text = text.replace("&quot;", "").replace("[p.", "");
      let latin = text.split_once("saṃntuH").is_none()
        && text.split_whitespace().any(|w| {
          // Page references: `0035-b]`
          !w.starts_with(|c: char| c.is_ascii_digit())
            && w.contains(|c: char| c.is_ascii_alphabetic())
        });
      assert!(!latin, "{slug}: {text}");
    }
  }

  /// Every work against the real files (skipped where they are absent): entry
  /// counts, headwords, keys and the HTML of every sense. `cargo test --lib
  /// v2_files -- --nocapture` prints the counts.
  #[test]
  fn v2_files() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("dict_data");
    if !dir.join("v2/cologne").exists() {
      return;
    }
    // What `load_ctx` builds: roots by lookup key.
    let mut roots: std::collections::HashMap<String, Vec<usize>> = Default::default();
    for (i, d) in ashtadhyayi::parse_dhatus(&dir).unwrap().iter().enumerate() {
      for k in crate::translit::root_variants(&d.root_slp1, &deva_key(&d.upadesha)) {
        let v = roots.entry(k).or_default();
        if !v.contains(&i) {
          v.push(i);
        }
      }
    }
    let check = |src: &Source| -> (usize, usize) {
      let mut recs = (src.parse)(&dir).unwrap();
      recs.retain(|r| !r.senses.is_empty()); // as the importer does
      let mut linked = 0;
      for r in &recs {
        let slug = src.slug;
        assert!(!r.headword.trim().is_empty(), "{slug}: {:?}", r.senses);
        if src.src_lang == "sa" {
          assert!(
            has_devanagari(&r.headword) || slug == "ganapatha",
            "{slug}: {}",
            r.headword
          );
        }
        for (k, _) in &r.keys {
          assert!(
            k.chars().all(|c| c.is_ascii_alphabetic()),
            "{slug}: key {k:?} of {}",
            r.headword
          );
        }
        // Works without English in part of the entries.
        let partly = matches!(slug, "bloomfield" | "sutrartha-en");
        if (src.tgt_lang == "en" || src.src_lang == "en") && !partly {
          assert!(r.gloss_en.is_some(), "{slug}: {}", r.headword);
        }
        for s in &r.senses {
          assert!(!s.trim().is_empty(), "{slug}: {}", r.headword);
          check_html(src, s);
        }
        linked += r
          .dhatu_root_key
          .as_ref()
          .and_then(|k| roots.get(k))
          .is_some_and(|v| v.len() == 1) as usize;
      }
      (recs.len(), linked)
    };
    let all = all();
    assert_eq!(all.len(), COUNTS.len());
    let results: Vec<_> = std::thread::scope(|s| {
      let jobs: Vec<_> = all.iter().map(|src| s.spawn(|| check(src))).collect();
      jobs.into_iter().map(|j| j.join()).collect()
    });
    let mut wrong = Vec::new();
    for (src, r) in all.iter().zip(results) {
      let (n, linked) = r.unwrap_or_else(|_| panic!("{}", src.slug));
      println!(
        "{:<24} {n:>7} entries {linked:>5} linked to dhātus",
        src.slug
      );
      let expected = COUNTS.iter().find(|c| c.0 == src.slug).map(|c| (c.1, c.2));
      if expected != Some((n, linked)) {
        wrong.push((src.slug, n, linked));
      }
    }
    assert!(wrong.is_empty(), "counts changed: {wrong:?}");
  }

  /// slug, entries, entries linked to a Dhātupāṭha root by name
  const COUNTS: [(&str, usize, usize); 42] = [
    ("mw", 202928, 0),
    ("apte", 90176, 0),
    ("apte-hi", 63808, 0),
    ("shabdartha-kaustubha", 46938, 0),
    ("samskritam-tamizham", 4056, 0),
    ("macdonell", 20117, 0),
    ("shabda-sagara", 46830, 0),
    ("bhsd", 17780, 0),
    ("vacaspatyam", 48931, 0),
    ("kalpadruma", 40886, 0),
    ("nyayakosha", 2060, 0),
    ("upasargarthachandrika", 4301, 0),
    ("amarakosha", 10701, 0),
    ("abhidhanachintamani", 4619, 0),
    ("abhidhanaratnamala", 7904, 0),
    ("akhyatachandrika", 409, 0),
    ("indowordnet", 18567, 0),
    ("ranade-vedic-rituals", 7368, 0),
    ("computer-shrikanta", 1498, 0),
    ("apte-en", 11359, 0),
    ("mw-en", 32378, 0),
    ("borooah-en", 24609, 0),
    ("dhatupatha", 2259, 0),
    ("madhaviya-dhatuvrtti", 1434, 807),
    ("kshiratarangini", 1454, 818),
    ("dhatupradipa", 1491, 846),
    ("krdanta-rupa-mala", 1703, 1217),
    ("ganapatha", 241, 0),
    ("sutrartha-en", 3983, 0),
    ("vasu-en", 3983, 0),
    ("sutra-prayogas", 1710, 0),
    ("kashika", 3983, 0),
    ("varttika", 516, 0),
    ("mahabhashya", 1702, 0),
    ("nyasa", 3432, 0),
    ("laghu-kaumudi", 1254, 0),
    ("balamanorama", 2914, 0),
    ("tattvabodhini", 2477, 0),
    ("rv-padapatha", 39831, 0),
    ("rv-padasvara", 29683, 0),
    ("bloomfield", 88835, 0),
    ("purana-index", 11884, 0),
  ];
}
