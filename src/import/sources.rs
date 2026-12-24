//! Registry of works + per-source parsers. Each parser returns records in book
//! order; the DB layer assigns `seq` by position.

use super::ashtadhyayi;
use super::markup::{self, AshtaOpts, Opts, escape, text_to_html, xref};
use super::stardict;
use crate::translit::{deva_key, has_devanagari, iast_key, nfc};
use anyhow::{Context, Result};
use regex::Regex;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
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

const SC: &str = "StarDict edition by the sanskrit-coders stardict-sanskrit project, distributed by Arsha Drishti.";
const ASHTA: &str =
  "Text: ashtadhyayi.com (open data at github.com/ashtadhyayi-com/data), used with credit.";
const INDIC_DICT: &str = "Babylon edition by the indic-dict stardict-sanskrit project.";
const CDSL: &str = "Digitization: Cologne Digital Sanskrit Dictionaries (CC BY-SA). StarDict edition by the sanskrit-coders stardict-sanskrit project.";

pub fn all() -> Vec<Source> {
  vec![
    Source {
      slug: "mw",
      name: "Monier-Williams Sanskrit-English Dictionary",
      short_name: "MW",
      kind: Kind::Lexicon,
      src_lang: "sa",
      tgt_lang: "en",
      description: "Sir Monier Monier-Williams, A Sanskrit-English Dictionary (1899). One entry per headword; senses in book order.",
      attribution: CDSL,
      sort_order: 10,
      files: &["MW/mw-sa/mw-sa.tsv"],
      parse: |d| {
        lexicon_tsv(
          d,
          "MW/mw-sa/mw-sa.tsv",
          Opts {
            mw_as: true,
            ..Default::default()
          },
          true,
        )
      },
    },
    Source {
      slug: "apte",
      name: "Apte Practical Sanskrit-English Dictionary",
      short_name: "Apte",
      kind: Kind::Lexicon,
      src_lang: "sa",
      tgt_lang: "en",
      description: "V. S. Apte, The Practical Sanskrit-English Dictionary (1890). Nominal headwords are often given declined (ज्ञानम्); stem forms are indexed too.",
      attribution: CDSL,
      sort_order: 20,
      files: &[
        "Apte/apte-sa/apte-sa.tsv",
        "Apte/apte-prAtipadikam-sa/apte-prAtipadikam-sa.tsv",
      ],
      parse: parse_apte,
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
      files: &["indic-dict/apte-hi.babylon"],
      parse: |d| lexicon_babylon(d, "indic-dict/apte-hi.babylon", apte_hi_senses),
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
      files: &["indic-dict/shabdArtha_kaustubha.babylon"],
      parse: |d| {
        lexicon_babylon(
          d,
          "indic-dict/shabdArtha_kaustubha.babylon",
          kaustubha_senses,
        )
      },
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
      files: &["Other/shabda-sAgara/shabda-sAgara.tsv"],
      parse: |d| {
        lexicon_tsv(
          d,
          "Other/shabda-sAgara/shabda-sAgara.tsv",
          Opts {
            cologne: true,
            ..Default::default()
          },
          true,
        )
      },
    },
    Source {
      slug: "bhsd",
      name: "Buddhist Hybrid Sanskrit Dictionary (Edgerton)",
      short_name: "BHSD",
      kind: Kind::Lexicon,
      src_lang: "sa",
      tgt_lang: "en",
      description: "Franklin Edgerton, Buddhist Hybrid Sanskrit Grammar and Dictionary, Vol. II (1953). Headwords in IAST.",
      attribution: "Cologne 2013 edition (CC BY-NC-SA 3.0); TEI and StarDict by Simon Wiles.",
      sort_order: 40,
      files: &[
        "Other/stardict-bhsd/bhsd.idx",
        "Other/stardict-bhsd/bhsd.dict.dz",
      ],
      parse: parse_bhsd,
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
      files: &["Sanskrit-Sanskrit/vAchAspatyam-sa/vachaspatyam-sa.tsv"],
      parse: |d| {
        lexicon_tsv(
          d,
          "Sanskrit-Sanskrit/vAchAspatyam-sa/vachaspatyam-sa.tsv",
          Opts {
            cologne: true,
            ..Default::default()
          },
          false,
        )
      },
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
      files: &["Sanskrit-Sanskrit/kalpadruma-sa/kalpadruma-sa.tsv"],
      parse: |d| {
        lexicon_tsv(
          d,
          "Sanskrit-Sanskrit/kalpadruma-sa/kalpadruma-sa.tsv",
          Opts {
            cologne: true,
            ..Default::default()
          },
          false,
        )
      },
    },
    Source {
      slug: "amarakosha",
      name: "Amarakośa (ontology)",
      short_name: "अमरकोशः",
      kind: Kind::Thesaurus,
      src_lang: "sa",
      tgt_lang: "sa",
      description: "Amarakośa with synonym sets, verse references and semantic relations.",
      attribution: "Data from Smt. Amba Kulkarni / University of Hyderabad (SCL); StarDict by sanskrit-coders.",
      sort_order: 70,
      files: &["Sanskrit-Sanskrit/amara-onto/amara-onto.tsv"],
      parse: parse_amara,
    },
    Source {
      slug: "akhyatachandrika",
      name: "Ākhyātacandrikā",
      short_name: "आख्यातचन्द्रिका",
      kind: Kind::Thesaurus,
      src_lang: "sa",
      tgt_lang: "sa",
      description: "Synonymous verbs grouped by meaning, with chapter references.",
      attribution: SC,
      sort_order: 75,
      files: &["Sanskrit-Sanskrit/AkhyAtachandrikA/AkhyAtachandrikA_dict.tsv"],
      parse: parse_akhyata,
    },
    Source {
      slug: "ranade-vedic-rituals",
      name: "Vedic Ritual Terms (Rānaḍe, Sanskrit-Hindi)",
      short_name: "रानडे",
      kind: Kind::Lexicon,
      src_lang: "sa",
      tgt_lang: "hi",
      description: "Glossary of Śrauta / Vedic ritual terminology with Hindi explanations and references.",
      attribution: SC,
      sort_order: 80,
      files: &["rAnADe-vedic-rituals__2024-01-01_14-24-34Z__0MB.tar/rAnADe-vedic-rituals.idx"],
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
      attribution: SC,
      sort_order: 90,
      files: &["Other/computer-shrIkAnta/computer-shrIkAnta.tsv"],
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
      files: &["cologne/ae.txt"],
      parse: |d| cologne_en(d, "cologne/ae.txt"),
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
      files: &["cologne/mwe.txt"],
      parse: |d| cologne_en(d, "cologne/mwe.txt"),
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
      files: &["cologne/bor.txt"],
      parse: |d| cologne_en(d, "cologne/bor.txt"),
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
      attribution: SC,
      sort_order: 110,
      files: &["Sanskrit-Sanskrit/mAdhavIya-dhAtu-vRtti/mAdhavIya-dhAtu-vRtti.tsv"],
      parse: |d| {
        dhatu_work_tsv(
          d,
          "Sanskrit-Sanskrit/mAdhavIya-dhAtu-vRtti/mAdhavIya-dhAtu-vRtti.tsv",
        )
      },
    },
    Source {
      slug: "kshiratarangini",
      name: "Kṣīrataraṅgiṇī",
      short_name: "क्षीरतरङ्गिणी",
      kind: Kind::DhatuWork,
      src_lang: "sa",
      tgt_lang: "sa",
      description: "Kṣīrasvāmin's commentary on the Dhātupāṭha.",
      attribution: SC,
      sort_order: 120,
      files: &["Other/kShIratarangiNI/kShIratarangiNI.tsv"],
      parse: |d| dhatu_work_tsv(d, "Other/kShIratarangiNI/kShIratarangiNI.tsv"),
    },
    Source {
      slug: "dhatupradipa",
      name: "Dhātupradīpaḥ",
      short_name: "धातुप्रदीपः",
      kind: Kind::DhatuWork,
      src_lang: "sa",
      tgt_lang: "sa",
      description: "Maitreya-rakṣita's Dhātupradīpa.",
      attribution: SC,
      sort_order: 130,
      files: &["Grammar/dhAtupradIpa/dhAtupradIpa.tsv"],
      parse: |d| dhatu_work_tsv(d, "Grammar/dhAtupradIpa/dhAtupradIpa.tsv"),
    },
    Source {
      slug: "krdanta-rupa-mala",
      name: "Kṛdantarūpamālā",
      short_name: "कृदन्तरूपमाला",
      kind: Kind::DhatuWork,
      src_lang: "sa",
      tgt_lang: "sa",
      description: "S. Ramasubba Sastri, Kṛdantarūpamālā: kṛt derivatives of each root.",
      attribution: "Cologne (Jim Funderburk) digitization; StarDict by sanskrit-coders.",
      sort_order: 140,
      files: &["Other/kRdanta-rUpa-mAlA/kRdanta-rUpa-mAlA.tsv"],
      parse: |d| dhatu_work_tsv(d, "Other/kRdanta-rUpa-mAlA/kRdanta-rUpa-mAlA.tsv"),
    },
    Source {
      slug: "ganapatha",
      name: "Gaṇapāṭhaḥ",
      short_name: "गणपाठः",
      kind: Kind::Thesaurus,
      src_lang: "sa",
      tgt_lang: "sa",
      description: "Pāṇinian gaṇas: each word-list with its governing sūtra. Searching a member word shows the gaṇas it belongs to.",
      attribution: SC,
      sort_order: 190,
      files: &["Panini/gaNapAThaH/mUlam/gaNapATha.csv", ashtadhyayi::SUTRAS],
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
        "ashtadhyayi/sutraani/sutrartha_english.txt",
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
      files: &["ashtadhyayi/sutraani/vasu_english.txt", ashtadhyayi::SUTRAS],
      parse: |d| {
        ashtadhyayi::commentary(
          d,
          "ashtadhyayi/sutraani/vasu_english.txt",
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
        "ashtadhyayi/sutraani/sutra_prayogas.txt",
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
      files: &["ashtadhyayi/sutraani/kashika.txt", ashtadhyayi::SUTRAS],
      parse: |d| {
        ashtadhyayi::commentary(d, "ashtadhyayi/sutraani/kashika.txt", AshtaOpts::default())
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
      files: &["ashtadhyayi/sutraani/vartika.txt", ashtadhyayi::SUTRAS],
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
      files: &["ashtadhyayi/sutraani/bhashya.txt", ashtadhyayi::SUTRAS],
      parse: |d| {
        ashtadhyayi::commentary(
          d,
          "ashtadhyayi/sutraani/bhashya.txt",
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
      files: &["ashtadhyayi/sutraani/nyaas.txt", ashtadhyayi::SUTRAS],
      parse: |d| ashtadhyayi::commentary(d, "ashtadhyayi/sutraani/nyaas.txt", AshtaOpts::default()),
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
      files: &["ashtadhyayi/sutraani/laghukaumudi.txt", ashtadhyayi::SUTRAS],
      parse: |d| {
        ashtadhyayi::commentary(
          d,
          "ashtadhyayi/sutraani/laghukaumudi.txt",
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
      files: &["ashtadhyayi/sutraani/balamanorama.txt", ashtadhyayi::SUTRAS],
      parse: |d| {
        ashtadhyayi::commentary(
          d,
          "ashtadhyayi/sutraani/balamanorama.txt",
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
        "ashtadhyayi/sutraani/tattvabodhini.txt",
        ashtadhyayi::SUTRAS,
      ],
      parse: |d| {
        ashtadhyayi::commentary(
          d,
          "ashtadhyayi/sutraani/tattvabodhini.txt",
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
      attribution: "TITUS Ṛgveda text; StarDict by sanskrit-coders.",
      sort_order: 300,
      files: &["Other/rv-padapATha-dev/rv-padapATha-dev.tsv"],
      parse: parse_rv_padapatha,
    },
    Source {
      slug: "rv-padasvara",
      name: "Ṛgveda accented word index",
      short_name: "ऋक्पदस्वरः",
      kind: Kind::Concordance,
      src_lang: "sa",
      tgt_lang: "sa",
      description: "Accented Ṛgveda words with all their locations (maṇḍala sūkta_(global) ṛk pāda).",
      attribution: "TITUS Ṛgveda text; StarDict by sanskrit-coders.",
      sort_order: 310,
      files: &["Other/rv-padasvara-dev/rv-padasvara-dev.tsv"],
      parse: |d| {
        plain_tsv(
          d,
          "Other/rv-padasvara-dev/rv-padasvara-dev.tsv",
          Opts::default(),
        )
      },
    },
    Source {
      slug: "bloomfield",
      name: "Bloomfield's Vedic Concordance",
      short_name: "Bloomfield",
      kind: Kind::Concordance,
      src_lang: "sa",
      tgt_lang: "en",
      description: "Maurice Bloomfield, A Vedic Concordance (1906): every mantra pāda with its occurrences.",
      attribution: SC,
      sort_order: 320,
      files: &["Other/bloomfield-vedic-sa/bloomfield-vedic-sa.tsv"],
      parse: |d| {
        plain_tsv(
          d,
          "Other/bloomfield-vedic-sa/bloomfield-vedic-sa.tsv",
          Opts::default(),
        )
      },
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
      files: &["Other/purANa-index-dev/purANa-index-dev.tsv"],
      parse: parse_purana,
    },
  ]
}

// ---------------------------------------------------------------- helpers

pub fn read_tsv(dir: &Path, rel: &str) -> Result<Vec<(String, String)>> {
  let p: PathBuf = dir.join(rel);
  let text = std::fs::read_to_string(&p).with_context(|| format!("reading {p:?}"))?;
  Ok(
    text
      .split('\n')
      .filter(|l| !l.trim().is_empty())
      .filter_map(|l| {
        let (h, b) = l.split_once('\t')?;
        let h = h.trim_start_matches('\u{feff}').trim();
        if h.is_empty() {
          return None;
        }
        Some((crate::translit::nfc(h), crate::translit::nfc(b)))
      })
      .collect(),
  )
}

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

fn lexicon_tsv(dir: &Path, rel: &str, o: Opts, english: bool) -> Result<Vec<Rec>> {
  let rows = read_tsv(dir, rel)?;
  Ok(
    group(rows)
      .into_iter()
      .map(|(h, bodies)| {
        let senses: Vec<String> = bodies
          .iter()
          .map(|b| text_to_html(&strip_lead_headword(&markup::unescape_tsv(b)), o))
          .filter(|s| !s.is_empty())
          .collect();
        let gloss_en = english.then(|| markup::english_gloss(&senses));
        Rec {
          headword: h,
          senses,
          gloss_en,
          ..Default::default()
        }
      })
      .collect(),
  )
}

/// Śabdasāgara / Vācaspatyam bodies start with `hw¦` or `{@hw@}¦`; the
/// headword is shown separately, so drop that prefix.
fn strip_lead_headword(b: &str) -> String {
  let t = b.trim_start();
  if let Some((pre, rest)) = t.split_once('¦')
    && pre.chars().count() <= 60
    && !pre.contains('\n')
  {
    return rest.trim_start().to_string();
  }
  t.to_string()
}

fn plain_tsv(dir: &Path, rel: &str, o: Opts) -> Result<Vec<Rec>> {
  let rows = read_tsv(dir, rel)?;
  Ok(
    group(rows)
      .into_iter()
      .map(|(h, bodies)| Rec {
        headword: h,
        senses: bodies
          .iter()
          .map(|b| text_to_html(&markup::unescape_tsv(b), o))
          .collect(),
        ..Default::default()
      })
      .collect(),
  )
}

// ---------------------------------------------------------------- lexicons

fn parse_apte(dir: &Path) -> Result<Vec<Rec>> {
  let sa = read_tsv(dir, "Apte/apte-sa/apte-sa.tsv")?;
  let prati = read_tsv(dir, "Apte/apte-prAtipadikam-sa/apte-prAtipadikam-sa.tsv")?;
  // The prātipadika file is line-aligned with apte-sa: same body, prefixed by
  // the original headword; its key is the stem. Verify alignment per line.
  let aligned = sa.len() == prati.len();
  let mut rows: Vec<(String, (String, Option<String>))> = Vec::with_capacity(sa.len());
  for (i, (h, b)) in sa.into_iter().enumerate() {
    let stem = if aligned {
      let (ph, pb) = &prati[i];
      (pb.trim_end().ends_with(b.trim_end()) && ph != &h).then(|| ph.clone())
    } else {
      None
    };
    rows.push((h, (b, stem)));
  }
  Ok(
    group(rows)
      .into_iter()
      .map(|(h, items)| {
        let mut keys = Vec::new();
        for (_, stem) in &items {
          if let Some(s) = stem {
            keys.push((deva_key(s), KeyKind::Pratipadika));
          }
        }
        let senses: Vec<String> = items
          .iter()
          .map(|(b, _)| text_to_html(&markup::unescape_tsv(b), Opts::default()))
          .filter(|s| !s.is_empty())
          .collect();
        let gloss_en = Some(markup::english_gloss(&senses));
        Rec {
          headword: h,
          senses,
          gloss_en,
          keys,
          ..Default::default()
        }
      })
      .collect(),
  )
}

fn parse_bhsd(dir: &Path) -> Result<Vec<Rec>> {
  let sd = stardict::load(&dir.join("Other/stardict-bhsd/bhsd"))?;
  // Book order: BHSD payloads carry the Cologne record number `[N]`.
  static NUM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<small>\[(\d+)\]").unwrap());
  let mut rows: Vec<(u32, String, String)> = sd
    .entries
    .into_iter()
    .map(|(w, p)| {
      let n = NUM
        .captures(&p)
        .and_then(|c| c[1].parse().ok())
        .unwrap_or(u32::MAX);
      (n, crate::translit::nfc(&w), p)
    })
    .collect();
  rows.sort_by_key(|r| r.0);
  Ok(
    rows
      .into_iter()
      .map(|(_, w, p)| {
        let senses = vec![markup::sanitize_html(&p)];
        let gloss_en = Some(markup::english_gloss(&senses));
        let key = iast_key(&w);
        Rec {
          headword: w,
          senses,
          gloss_en,
          keys: vec![(key, KeyKind::Headword)],
          no_headword_key: true,
          ..Default::default()
        }
      })
      .collect(),
  )
}

fn parse_ranade(dir: &Path) -> Result<Vec<Rec>> {
  let sd = stardict::load(
    &dir.join("rAnADe-vedic-rituals__2024-01-01_14-24-34Z__0MB.tar/rAnADe-vedic-rituals"),
  )?;
  let rows: Vec<(String, String)> = sd
    .entries
    .into_iter()
    .map(|(w, p)| {
      let w = crate::translit::nfc(&w);
      // Payload repeats the headword before the first <br>.
      let body = match p.split_once("<br>") {
        Some((first, rest)) if first.trim() == w => rest.to_string(),
        _ => p,
      };
      let body = markup::sanitize_html(&body);
      static MD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\*\*(.+?)\*\*").unwrap());
      (w, MD.replace_all(&body, "<b>$1</b>").into_owned())
    })
    .collect();
  Ok(
    group(rows)
      .into_iter()
      .map(|(h, senses)| Rec {
        headword: h,
        senses,
        ..Default::default()
      })
      .collect(),
  )
}

fn parse_computer(dir: &Path) -> Result<Vec<Rec>> {
  let rows = read_tsv(dir, "Other/computer-shrIkAnta/computer-shrIkAnta.tsv")?;
  Ok(
    group(rows)
      .into_iter()
      .map(|(h, bodies)| {
        let senses: Vec<String> = bodies
          .iter()
          .map(|b| text_to_html(&markup::unescape_tsv(b), Opts::default()))
          .collect();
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
  let p = dir.join(rel);
  let text = std::fs::read_to_string(&p).with_context(|| format!("reading {p:?}"))?;
  Ok(babylon_recs(&text, senses))
}

fn babylon_recs(text: &str, senses: BabylonSenses) -> Vec<Rec> {
  let mut rows = Vec::new();
  for r in parse_babylon(text) {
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
          let html = markup::sanitize_html(format!("{shown} {text}").trim());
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

// ---------------------------------------------------------------- thesauri

fn links_list(list: &str, sep: char) -> String {
  list
    .split(sep)
    .map(str::trim)
    .filter(|s| !s.is_empty())
    .map(|w| {
      let label = w.replace('_', " ");
      xref(&label, &deva_key(&label))
    })
    .collect::<Vec<_>>()
    .join(", ")
}

fn parse_amara(dir: &Path) -> Result<Vec<Rec>> {
  let rows = read_tsv(dir, "Sanskrit-Sanskrit/amara-onto/amara-onto.tsv")?;
  static REF: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d+।\d+।\d+।\d+।\d+$").unwrap());
  Ok(
    group(rows)
      .into_iter()
      .map(|(h, bodies)| {
        let mut senses = Vec::new();
        let mut synsets = Vec::new();
        let mut refs = Vec::new();
        for b in bodies {
          let body = markup::unescape_tsv(&b);
          let mut parts = Vec::new();
          for line in body.split('\n').map(str::trim).filter(|l| !l.is_empty()) {
            if let Some(list) = line.strip_prefix("समानार्थक:") {
              synsets.push(
                list
                  .split(',')
                  .map(|s| s.trim().to_string())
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
              if label.chars().count() <= 24
                && !list.trim().is_empty()
                && list.contains(|c: char| has_devanagari(&c.to_string()))
              {
                parts.push(format!(
                  "<b>{}</b> {}",
                  escape(label),
                  links_list(list, ',')
                ));
              } else {
                parts.push(escape(line));
              }
            } else {
              parts.push(escape(line));
            }
          }
          senses.push(parts.join("<br>"));
        }
        let data = json!({ "synonyms": synsets, "refs": refs });
        Rec {
          headword: h,
          senses,
          data: Some(data),
          ..Default::default()
        }
      })
      .collect(),
  )
}

fn parse_akhyata(dir: &Path) -> Result<Vec<Rec>> {
  let rows = read_tsv(
    dir,
    "Sanskrit-Sanskrit/AkhyAtachandrikA/AkhyAtachandrikA_dict.tsv",
  )?;
  static RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?P<artha>.*?)\s+(?P<ref>\d+\.\d+\.\d+)\s+(?P<syn>.*)$").unwrap()
  });
  Ok(
    group(rows)
      .into_iter()
      .map(|(h, bodies)| {
        let senses = bodies
          .iter()
          .map(|b| match RE.captures(b.trim()) {
            Some(c) => format!(
              r#"<b>{}</b> <span class="ref">{}</span><br>{}"#,
              escape(&c["artha"]),
              escape(&c["ref"]),
              escape(c["syn"].trim())
            ),
            None => text_to_html(b, Opts::default()),
          })
          .collect();
        Rec {
          headword: h,
          senses,
          ..Default::default()
        }
      })
      .collect(),
  )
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

fn dhatu_work_tsv(dir: &Path, rel: &str) -> Result<Vec<Rec>> {
  let rows = read_tsv(dir, rel)?;
  Ok(
    group(rows)
      .into_iter()
      .map(|(h, bodies)| Rec {
        dhatu_root_key: Some(deva_key(&h)),
        senses: bodies
          .iter()
          .map(|b| {
            text_to_html(
              &markup::unescape_tsv(b),
              Opts {
                cologne: true,
                ..Default::default()
              },
            )
          })
          .collect(),
        headword: h,
        ..Default::default()
      })
      .collect(),
  )
}

// ---------------------------------------------------------------- concordances

fn parse_rv_padapatha(dir: &Path) -> Result<Vec<Rec>> {
  let rows = read_tsv(dir, "Other/rv-padapATha-dev/rv-padapATha-dev.tsv")?;
  static LOC: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(\d+)\s+(\d+)(?:_\((\d+)\))?\s+(\d+)\s+([a-z])$").unwrap());
  Ok(
    group(rows)
      .into_iter()
      .map(|(h, bodies)| {
        let mut locs = Vec::new();
        let senses = bodies
          .iter()
          .map(|b| {
            let body = markup::unescape_tsv(b);
            let mut lines = body.trim().splitn(2, '\n');
            let first = lines.next().unwrap_or("").trim();
            let rest = lines.next().unwrap_or("");
            match LOC.captures(first) {
              Some(c) => {
                locs.push(json!({ "mandala": c[1].parse::<u32>().ok(), "sukta": c[2].parse::<u32>().ok(), "rk": c[4].parse::<u32>().ok(), "pada": &c[5] }));
                format!(
                  r#"<span class="ref">ऋ॰ {}.{}.{}{}</span><br>{}"#,
                  &c[1], &c[2], &c[4], &c[5],
                  text_to_html(rest, Opts::default())
                )
              }
              None => text_to_html(&body, Opts::default()),
            }
          })
          .collect();
        Rec { headword: h, senses, data: Some(json!({ "locations": locs })), ..Default::default() }
      })
      .collect(),
  )
}

fn parse_purana(dir: &Path) -> Result<Vec<Rec>> {
  let rows = read_tsv(dir, "Other/purANa-index-dev/purANa-index-dev.tsv")?;
  Ok(
    group(rows)
      .into_iter()
      .map(|(h, bodies)| {
        let senses: Vec<String> = bodies
          .iter()
          .map(|b| {
            text_to_html(
              &markup::unescape_tsv(b),
              Opts {
                cologne: true,
                ..Default::default()
              },
            )
            .replace("&lt;F&gt;", r#"<small>"#)
            .replace("&lt;/F&gt;", "</small>")
          })
          .collect();
        let gloss_en = Some(markup::english_gloss(&senses));
        Rec {
          headword: h,
          senses,
          gloss_en,
          ..Default::default()
        }
      })
      .collect(),
  )
}

// ---------------------------------------------------------------- added works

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

/// `name`sūtra`१।१।२७`member। member। …`
fn parse_ganapatha(dir: &Path) -> Result<Vec<Rec>> {
  let sutras = ashtadhyayi::parse_sutras(dir)?;
  let p = dir.join("Panini/gaNapAThaH/mUlam/gaNapATha.csv");
  let text = std::fs::read_to_string(&p).with_context(|| format!("reading {p:?}"))?;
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

/// Cologne csl-orig English→Sanskrit file: `<L>…<k2>headword` … `<LEND>`.
fn cologne_en(dir: &Path, rel: &str) -> Result<Vec<Rec>> {
  let p = dir.join(rel);
  let text = std::fs::read_to_string(&p)
    .with_context(|| format!("reading {p:?} (run scripts/fetch-cologne.sh)"))?;
  static HEAD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^<L>[^<]*(?:<[a-z0-9]+>[^<]*)*?<k2>([^<\n]*)").unwrap());
  let mut out = Vec::new();
  let mut cur: Option<(String, Vec<&str>)> = None;
  for line in text.lines() {
    if line.starts_with("<L>") {
      let hw = HEAD
        .captures(line)
        .map(|c| c[1].trim().to_string())
        .unwrap_or_default();
      cur = Some((hw, Vec::new()));
    } else if line.starts_with("<LEND>") {
      if let Some((hw, body)) = cur.take() {
        let joined = body.join("\n").replace("-\n-", "").replace('\n', " ");
        let (html, en) = markup::cologne_to_html(&joined);
        if !hw.is_empty() && !html.is_empty() {
          out.push(Rec {
            gloss_en: Some(format!("{hw}\n{en}")),
            headword: hw,
            senses: vec![html],
            no_headword_key: true,
            ..Default::default()
          });
        }
      }
    } else if let Some((_, body)) = cur.as_mut() {
      body.push(line);
    }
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
    let recs = babylon_recs(text, apte_hi_senses);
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
    let recs = babylon_recs(text, kaustubha_senses);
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

  /// Checks against the real files; skipped where `dict_data/` is absent.
  #[test]
  fn indic_dict_files() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("dict_data");
    if !dir.join("indic-dict").exists() {
      return;
    }
    let all = all();
    let parse = |slug: &str| (all.iter().find(|s| s.slug == slug).unwrap().parse)(&dir).unwrap();
    for (slug, n) in [("apte-hi", 63808), ("shabdartha-kaustubha", 46938)] {
      let mut recs = parse(slug);
      recs.retain(|r| !r.senses.is_empty()); // as the importer does (गु is blank)
      assert_eq!(recs.len(), n, "{slug}");
      for r in &recs {
        assert!(!r.headword.is_empty() && has_devanagari(&r.headword));
        for s in &r.senses {
          assert!(!s.contains('\t') && !s.contains("&amp;lt;"), "{s}");
        }
      }
    }
  }
}
