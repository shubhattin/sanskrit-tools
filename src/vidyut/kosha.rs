//! vidyut's kosha (every form its grammar generates, with its analysis) and cheda (a statistical
//! segmenter over it).
//!
//! The kosha is built from our vidyut fork at the rev pinned in `Cargo.toml` (by
//! `scripts/vidyut-data.sh`); cheda's `model.msgpack` comes from Ambuda's py-0.4.0 release. Both
//! are embedded as zstd copies and decompressed on first use: a few hundred ms and ~250 MB of
//! memory, paid once per process by the first request that needs them (any Sanskrit search does).

use super::prakriya::{
  LakaraId, LingaId, PrayogaId, PurushaId, StemArgs, VacanaId, VibhaktiId, WordSpec, dhatu_args,
  dhatu_label, krdanta_stem, suffix_label,
};
use super::to_deva;
use crate::translit::{canon_key, deva_key, grammar_spellings};
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::sync::LazyLock;
use utoipa::ToSchema;
use vidyut_cheda::{Chedaka, Model, POSTag};
use vidyut_kosha::Kosha;
use vidyut_kosha::entries::{PadaEntry, PratipadikaEntry};
use vidyut_prakriya::args::{BaseKrt, Krdanta, Krt, Linga, Pratipadika};

const PADAS: &[u8] = include_bytes!("data/kosha/padas.fst.zst");
const REGISTRY: &[u8] = include_bytes!("data/kosha/registry.msgpack.zst");
const MODEL: &[u8] = include_bytes!("data/cheda/model.msgpack.zst");

fn unzstd(bytes: &[u8]) -> Vec<u8> {
  let mut out = Vec::new();
  ruzstd::decoding::StreamingDecoder::new(bytes)
    .expect("embedded zstd data has a valid header")
    .read_to_end(&mut out)
    .expect("embedded zstd data decodes");
  out
}

static CHEDAKA: LazyLock<Chedaka> = LazyLock::new(|| {
  // The three files decode in parallel; the FST is the big one.
  let (padas, registry, model) = std::thread::scope(|s| {
    let padas = s.spawn(|| unzstd(PADAS));
    let model = s.spawn(|| Model::from_bytes(&unzstd(MODEL)).expect("embedded cheda model loads"));
    let registry = unzstd(REGISTRY);
    (padas.join().unwrap(), registry, model.join().unwrap())
  });
  let kosha = Kosha::from_bytes(padas, &registry).expect("embedded kosha loads");
  Chedaka::from_parts(super::sandhi::cheda_splitter().clone(), kosha, model)
});

/// Loads the data now (blocking; call from `spawn_blocking` in async code).
pub fn load() {
  LazyLock::force(&CHEDAKA);
}

fn kosha() -> &'static Kosha {
  CHEDAKA.kosha()
}

#[derive(Serialize, Deserialize, ToSchema, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PadaKind {
  Subanta,
  Avyaya,
  Tinanta,
}

/// One grammatical reading of a word form.
#[derive(Serialize, Deserialize, ToSchema, Clone, Debug, PartialEq)]
pub struct PadaInfo {
  pub kind: PadaKind,
  /// Prātipadika (subanta, avyaya) or dhātu (tiṅanta), Devanagari.
  pub lemma: String,
  /// Kṛdanta stems: the root and kṛt pratyaya (उद्भू, ल्युट्).
  pub dhatu: Option<String>,
  pub krt: Option<String>,
  pub linga: Option<LingaId>,
  pub vibhakti: Option<VibhaktiId>,
  pub vacana: Option<VacanaId>,
  pub purusha: Option<PurushaId>,
  pub lakara: Option<LakaraId>,
  pub prayoga: Option<PrayogaId>,
  /// One-line summary (`उद्भवन (उद्भू + ल्युट्) napumsaka prathama eka`): a stable key for the
  /// analysis (what the AI reading picks by) and the agent's view of it.
  pub key: String,
  /// The word to derive (`/derive`) or open in the generators; none for plain indeclinables and
  /// roots outside the Dhātupāṭha.
  pub word: Option<WordSpec>,
  /// Grammatical but rarely meant (ranked last).
  #[serde(skip)]
  rare: bool,
}

/// The features of an analysis apart from its stem, as a text reader names them (`m2pl`, `lan 2sg`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PadaTag {
  Avyaya,
  Subanta(LingaId, VibhaktiId, VacanaId),
  Tinanta(LakaraId, PurushaId, VacanaId, PrayogaId),
}

impl PadaInfo {
  /// An analysis stated by its stem and features, for a word the kosha does not list with them (a
  /// compound, a name). A noun declines and derives like any typed stem.
  pub fn stated(lemma: &str, tag: PadaTag) -> Self {
    let mut out = match tag {
      PadaTag::Avyaya => PadaInfo::new(PadaKind::Avyaya, lemma.to_string()),
      PadaTag::Subanta(linga, vibhakti, vacana) => PadaInfo {
        linga: Some(linga),
        vibhakti: Some(vibhakti),
        vacana: Some(vacana),
        word: Some(WordSpec::Subanta {
          stem: StemArgs::Basic {
            stem: lemma.to_string(),
          },
          linga,
          vibhakti,
          vacana,
        }),
        ..PadaInfo::new(PadaKind::Subanta, lemma.to_string())
      },
      PadaTag::Tinanta(lakara, purusha, vacana, prayoga) => PadaInfo {
        lakara: Some(lakara),
        purusha: Some(purusha),
        vacana: Some(vacana),
        prayoga: Some(prayoga),
        ..PadaInfo::new(PadaKind::Tinanta, lemma.to_string())
      },
    };
    out.key = out.summary();
    out
  }

  /// This analysis' features; none when the kosha leaves one open.
  pub fn tag(&self) -> Option<PadaTag> {
    Some(match self.kind {
      PadaKind::Avyaya => PadaTag::Avyaya,
      PadaKind::Subanta => PadaTag::Subanta(self.linga?, self.vibhakti?, self.vacana?),
      PadaKind::Tinanta => {
        PadaTag::Tinanta(self.lakara?, self.purusha?, self.vacana?, self.prayoga?)
      }
    })
  }

  fn new(kind: PadaKind, lemma: String) -> Self {
    PadaInfo {
      kind,
      lemma,
      key: String::new(),
      word: None,
      rare: false,
      dhatu: None,
      krt: None,
      linga: None,
      vibhakti: None,
      vacana: None,
      purusha: None,
      lakara: None,
      prayoga: None,
    }
  }

  fn summary(&self) -> String {
    fn name<T: Serialize>(v: &Option<T>) -> Option<String> {
      serde_json::to_value(v.as_ref()?)
        .ok()?
        .as_str()
        .map(str::to_string)
    }
    let mut out = self.lemma.clone();
    if let (Some(d), Some(k)) = (&self.dhatu, &self.krt) {
      out += &format!(" ({d} + {k})");
    }
    let tags: Vec<String> = match self.kind {
      PadaKind::Avyaya => vec!["avyaya".into()],
      PadaKind::Tinanta => [
        name(&self.lakara),
        name(&self.purusha),
        name(&self.vacana),
        name(&self.prayoga),
      ]
      .into_iter()
      .flatten()
      .collect(),
      PadaKind::Subanta => [name(&self.linga), name(&self.vibhakti), name(&self.vacana)]
        .into_iter()
        .flatten()
        .collect(),
    };
    format!("{out} {}", tags.join(" "))
  }

  /// The same analysis, of a stem that may be spelled differently (कर्तृ, कर्त्तृ).
  fn same_reading(&self, other: &PadaInfo) -> bool {
    fn tags(i: &PadaInfo) -> Option<&str> {
      i.key.strip_prefix(i.lemma.as_str())
    }
    let stem = |i: &PadaInfo| canon_key(&deva_key(&i.lemma));
    self.key == other.key || (tags(self) == tags(other) && stem(self) == stem(other))
  }

  /// Vocative singular: also how a bare stem (a compound's first member) reads.
  pub fn is_bare_stem(&self) -> bool {
    self.vibhakti == Some(VibhaktiId::Sambodhana) && self.vacana == Some(VacanaId::Eka)
  }
}

fn info(e: &PadaEntry) -> PadaInfo {
  let mut out = match e {
    PadaEntry::Tinanta(t) => PadaInfo {
      purusha: PurushaId::of(t.purusha()),
      vacana: VacanaId::of(t.vacana()),
      lakara: LakaraId::of(t.lakara()),
      prayoga: PrayogaId::of(t.prayoga()),
      ..PadaInfo::new(
        PadaKind::Tinanta,
        dhatu_label(t.dhatu()).unwrap_or_else(|| to_deva(t.dhatu_text())),
      )
    },
    PadaEntry::Subanta(s) => {
      let p = s.pratipadika_entry();
      let mut out = match p {
        PratipadikaEntry::Basic(b) => {
          PadaInfo::new(PadaKind::Subanta, to_deva(b.pratipadika().text()))
        }
        PratipadikaEntry::Krdanta(k) => {
          let stem = krdanta_stem(&Krdanta::from(k)).unwrap_or_else(|| k.dhatu_text().to_string());
          PadaInfo {
            dhatu: Some(dhatu_label(k.dhatu()).unwrap_or_else(|| to_deva(k.dhatu_text()))),
            krt: Some(suffix_label(k.krt().as_str())),
            ..PadaInfo::new(PadaKind::Subanta, to_deva(&stem))
          }
        }
      };
      if let PratipadikaEntry::Krdanta(k) = p {
        out.rare = !s.is_avyaya() && !usual_linga(k.krt(), s.linga());
      }
      if s.is_avyaya() {
        out.kind = PadaKind::Avyaya;
      } else {
        out.linga = LingaId::of(s.linga());
        out.vibhakti = VibhaktiId::of(s.vibhakti());
        out.vacana = VacanaId::of(s.vacana());
      }
      out
    }
  };
  out.key = out.summary();
  out.word = word_spec(e);
  out
}

fn stem_args(p: &PratipadikaEntry) -> Option<StemArgs> {
  match p {
    PratipadikaEntry::Basic(b) => Some(StemArgs::Basic {
      stem: to_deva(b.pratipadika().text()),
    }),
    PratipadikaEntry::Krdanta(k) => match k.krt() {
      Krt::Base(krt) => Some(StemArgs::Krdanta {
        dhatu: dhatu_args(k.dhatu())?,
        krt: krt.as_str().to_string(),
        lakara: k.lakara().and_then(LakaraId::of),
        prayoga: k.prayoga().and_then(PrayogaId::of),
      }),
      Krt::Unadi(_) => None,
    },
  }
}

/// The analysis as a derivable word.
fn word_spec(e: &PadaEntry) -> Option<WordSpec> {
  match e {
    PadaEntry::Tinanta(t) => Some(WordSpec::Tinanta {
      dhatu: dhatu_args(t.dhatu())?,
      prayoga: PrayogaId::of(t.prayoga())?,
      lakara: LakaraId::of(t.lakara())?,
      purusha: PurushaId::of(t.purusha())?,
      vacana: VacanaId::of(t.vacana())?,
      pada: None,
    }),
    // Kṛdanta indeclinables (गत्वा, गन्तुम्) derive as stems; plain ones (च, तथा) have nothing to
    // derive.
    PadaEntry::Subanta(s) if s.is_avyaya() => match s.pratipadika_entry() {
      p @ PratipadikaEntry::Krdanta(_) => Some(WordSpec::Stem {
        stem: stem_args(p)?,
      }),
      PratipadikaEntry::Basic(_) => None,
    },
    PadaEntry::Subanta(s) => Some(WordSpec::Subanta {
      stem: stem_args(s.pratipadika_entry())?,
      linga: LingaId::of(s.linga())?,
      vibhakti: VibhaktiId::of(s.vibhakti())?,
      vacana: VacanaId::of(s.vacana())?,
    }),
  }
}

/// Whether a kṛdanta usually takes this gender: action nouns in ल्युट् are neuter, in घञ् masculine,
/// in क्तिन् feminine (vidyut lists genders for a few suffixes only).
fn usual_linga(krt: Krt, linga: Linga) -> bool {
  let Krt::Base(b) = krt else { return true };
  let listed = b.lingas();
  if !listed.is_empty() {
    return listed.contains(&linga);
  }
  match b {
    BaseKrt::lyuw => linga == Linga::Napumsaka,
    BaseKrt::GaY => linga == Linga::Pum,
    _ => true,
  }
}

/// Unlikely readings: a neuter of a long-vowel stem (दत्ता → दत्त by 1.2.47: grammatical, but
/// almost always the short-stem word is meant) or a kvip noun from a root (राम् ← रम्).
fn unlikely(i: &PadaInfo) -> bool {
  let long_neuter = i.linga == Some(LingaId::Napumsaka)
    && i.krt.is_none()
    && ['ा', 'ी', 'ू'].iter().any(|c| i.lemma.ends_with(*c));
  i.rare || long_neuter || matches!(i.krt.as_deref(), Some("क्विप्" | "क्व्प्"))
}

/// SLP1 key as the kosha stores it: a final visarga is written `s` (or `r`), as before a pause
/// the tables use.
fn kosha_keys(slp1: &str) -> Vec<String> {
  match slp1.strip_suffix('H') {
    Some(stem) if !stem.is_empty() => {
      vec![format!("{stem}s"), format!("{stem}r"), slp1.to_string()]
    }
    _ => vec![slp1.to_string()],
  }
}

/// Whether the kosha has this form (SLP1 letters), in any spelling (समं, संचारः), or a verb form
/// that is this one without its upasarga (अनुशोचन्ति).
pub fn contains(slp1: &str) -> bool {
  let k = kosha();
  let has = |form: &str| kosha_keys(form).iter().any(|key| k.contains_key(key));
  has(slp1)
    || grammar_spellings(slp1).iter().any(|s| s != slp1 && has(s))
    || prefixed(slp1).next().is_some()
}

/// Log₁₀ probability of a word that cheda's model has not seen: a little under that of one it saw
/// once (-6.7).
const UNSEEN: f32 = -7.0;

/// How common a form's likeliest word is in the corpus of cheda's model, on a log scale: 0 when it
/// is not there (or the kosha has no such form); च, among the commonest, has 0.8.
pub fn commonness(slp1: &str) -> f32 {
  let model = CHEDAKA.model();
  let mut likeliest = UNSEEN;
  for key in grammar_spellings(slp1).iter().flat_map(|s| kosha_keys(s)) {
    for e in kosha().get_all(&key) {
      let pos = match &e {
        PadaEntry::Tinanta(_) => POSTag::Tinanta,
        PadaEntry::Subanta(s) if s.is_avyaya() => POSTag::Avyaya,
        PadaEntry::Subanta(_) => POSTag::Subanta,
      };
      let p = e.lemma().and_then(|l| model.lemma_log_probability(l, pos));
      likeliest = likeliest.max(p.unwrap_or(UNSEEN));
    }
  }
  1.0 - likeliest / UNSEEN
}

/// Upasargas (SLP1, as they end before a pause) and their names in a [`DhatuArgs`].
const UPASARGAS: &[(&str, &str)] = &[
  ("pra", "प्र"),
  ("parA", "परा"),
  ("apa", "अप"),
  ("sam", "सम्"),
  ("anu", "अनु"),
  ("ava", "अव"),
  ("nis", "निस्"),
  ("dus", "दुस्"),
  ("vi", "वि"),
  ("A", "आङ्"),
  ("ni", "नि"),
  ("aDi", "अधि"),
  ("api", "अपि"),
  ("ati", "अति"),
  ("su", "सु"),
  ("ut", "उद्"),
  ("aBi", "अभि"),
  ("prati", "प्रति"),
  ("pari", "परि"),
  ("upa", "उप"),
];

/// How an upasarga looks before a verb form.
struct Prefix {
  /// The letters it leaves at the start of the word (अन्व of अनु + अ).
  surface: String,
  upasarga: &'static str,
  /// The sound of the verb form that the sandhi swallowed (अ); empty when they simply touch.
  start: &'static str,
  /// The sounds the verb form can go on with when they simply touch.
  before: &'static str,
}

const VOWELS: &str = "aAiIuUfFxXeEoO";
const CONSONANTS: &str = "kKgGNcCjJYwWqQRtTdDnpPbBmyrlvSzsh";

static PREFIXES: LazyLock<Vec<Prefix>> = LazyLock::new(|| {
  let mut out: Vec<Prefix> = Vec::new();
  let mut touch = |surface: String, upasarga, before| {
    out.push(Prefix {
      surface,
      upasarga,
      start: "",
      before,
    })
  };
  for &(slp1, name) in UPASARGAS {
    let stem = &slp1[..slp1.len() - 1];
    match &slp1[slp1.len() - 1..] {
      // निस्, दुस्: the visarga rules inside a word (निर्गच्छति, निश्चिनोति, निष्कामति).
      "s" => {
        touch(format!("{stem}r"), name, "aAiIuUfFeEoOgGjJdDbBnmyvlh");
        touch(format!("{stem}S"), name, "cCS");
        touch(format!("{stem}z"), name, "kKpP");
        touch(format!("{stem}s"), name, "tTs");
        touch(format!("{stem}H"), name, "kKpPSzs");
      }
      "m" => touch(slp1.to_string(), name, VOWELS),
      "t" => touch(slp1.to_string(), name, "kKtTpPs"),
      _ => touch(slp1.to_string(), name, CONSONANTS),
    }
  }
  for &(slp1, upasarga) in UPASARGAS {
    for &(first, second, result) in super::sandhi::rule_table() {
      if first.len() == 1 && first != "s" && slp1.ends_with(first) {
        out.push(Prefix {
          surface: format!("{}{}", &slp1[..slp1.len() - 1], result.replace(' ', "")),
          upasarga,
          start: second,
          before: "",
        });
      }
    }
  }
  out
});

/// The verb forms a word is with an upasarga taken off, for the many pairs of upasarga and root the
/// kosha has no entry for: (upasarga, entry). At most one upasarga: the kosha knows the usual pairs,
/// so सम् + उपैति is found through उप + इ.
fn prefixed(slp1: &str) -> impl Iterator<Item = (&'static str, PadaEntry<'static>)> {
  let k = kosha();
  PREFIXES
    .iter()
    .filter_map(move |p| {
      let rest = slp1.strip_prefix(p.surface.as_str())?;
      let fits = !p.start.is_empty() || rest.chars().next().is_some_and(|c| p.before.contains(c));
      (fits && p.start.len() + rest.len() >= 4).then(|| (p.upasarga, format!("{}{rest}", p.start)))
    })
    .flat_map(move |(upasarga, form)| {
      kosha_keys(&form)
        .iter()
        .flat_map(|key| k.get_all(key))
        .filter(|e| matches!(e, PadaEntry::Tinanta(_)))
        .map(move |e| (upasarga, e))
        .collect::<Vec<_>>()
    })
}

/// A verb form's analysis with one more upasarga in front (शुच् → अनु + शुच्).
fn with_upasarga(mut i: PadaInfo, upasarga: &str) -> PadaInfo {
  i.lemma = format!("{upasarga} + {}", i.lemma);
  if let Some(WordSpec::Tinanta { dhatu, .. }) = &mut i.word {
    dhatu.upasargas.insert(0, upasarga.to_string());
  }
  i.key = i.summary();
  i
}

/// The present participle (śatṛ) whose stem this is (SLP1, -at), as a prātipadika to decline:
/// गच्छत् → गम् + शतृ. Found by its genitive (गच्छतः); a plain root is preferred to a derived one.
pub(crate) fn satr_stem(slp1: &str) -> Option<Pratipadika> {
  if !slp1.ends_with("at") {
    return None;
  }
  kosha()
    .get_all(&format!("{slp1}as"))
    .iter()
    .filter_map(|e| match e {
      PadaEntry::Subanta(s) => match s.pratipadika_entry() {
        PratipadikaEntry::Krdanta(k) if k.krt() == Krt::Base(BaseKrt::Satf) => {
          Some(Krdanta::from(k))
        }
        _ => None,
      },
      _ => None,
    })
    .filter(|k| krdanta_stem(k).as_deref() == Some(slp1))
    .min_by_key(|k| (k.dhatu().sanadi().len(), k.dhatu().prefixes().len()))
    .map(Pratipadika::from)
}

/// Analyses worth a reader's time: without the root nouns (च as चि + क्विप्) that Pāṇini allows but
/// nobody means, unless the word is nothing else (विश्वजित्).
pub fn usual_analyses(slp1: &str) -> Vec<PadaInfo> {
  let mut out = analyses(slp1);
  // विच् makes a noun of any root, and with it a form of nearly any syllable (श्री from श्रा).
  out.retain(|i| i.krt.as_deref() != Some("विच्"));
  if out.iter().any(|i| !root_noun(i)) {
    out.retain(|i| !root_noun(i));
  }
  out
}

fn root_noun(i: &PadaInfo) -> bool {
  matches!(
    i.krt.as_deref(),
    Some(
      "क्विप्"
        | "क्व्प्"
        | "विच्"
        | "क्विन्"
        | "ण्वि"
        | "विट्"
        | "क्वनिप्"
        | "वनिप्"
        | "मनिन्"
    )
  )
}

const MAX_ANALYSES: usize = 6;

/// Analyses of a form (SLP1 letters), most useful first (vocatives last), without duplicates. In
/// all its spellings: plain stems are in the kosha only as सञ्चार, kṛdantas as संचार too.
pub fn analyses(slp1: &str) -> Vec<PadaInfo> {
  let k = kosha();
  let mut out: Vec<PadaInfo> = Vec::new();
  for key in grammar_spellings(slp1).iter().flat_map(|s| kosha_keys(s)) {
    for e in k.get_all(&key) {
      let i = info(&e);
      // Same reading from homonymous roots, or of a stem in two spellings: listed once.
      if !out.iter().any(|o| o.same_reading(&i)) {
        out.push(i);
      }
    }
  }
  if !out.iter().any(|i| i.kind == PadaKind::Tinanta) {
    for (upasarga, e) in prefixed(slp1) {
      let i = with_upasarga(info(&e), upasarga);
      if !out.iter().any(|o| o.same_reading(&i)) {
        out.push(i);
      }
    }
  }
  // Plain stems before kṛdantas (rāmaḥ: rāma, not ram + kvip), unlikely ones and vocatives last. An
  // indeclinable is that before it is a form of a rare noun (अपि, हि, तथा), but one in -m is often
  // the noun (सुखम्).
  let particle = !slp1.ends_with(['m', 'M']) && out.iter().any(|i| i.kind == PadaKind::Avyaya);
  out.sort_by_key(|i| {
    (
      i.vibhakti == Some(VibhaktiId::Sambodhana),
      unlikely(i),
      i.krt.is_some(),
      particle && i.kind == PadaKind::Subanta,
    )
  });
  out.truncate(MAX_ANALYSES);
  out
}

/// Most spellings [`spellings`] tries for one word; a word with more is not guessed.
const MAX_SPELLINGS: usize = 4096;

/// The kosha's forms that a word typed without diacritics can stand for (`adrakSam` →
/// `adrAkzam`), fewest changes first: a short vowel may be long, a dental retroflex, ś ṣ, `ri` ṛ;
/// a nasal takes the class of the stop after it.
pub fn spellings(slp1: &str) -> Vec<String> {
  let cs: Vec<char> = slp1.chars().collect();
  let mut words: Vec<(u32, String)> = vec![(0, String::new())];
  let mut i = 0;
  while i < cs.len() {
    let next = cs.get(i + 1);
    let mut used = 1;
    let options: &[&str] = match cs[i] {
      'a' => &["a", "A"],
      'i' => &["i", "I"],
      'u' => &["u", "U"],
      'S' => &["S", "z"],
      't' => &["t", "w"],
      'T' => &["T", "W"],
      'd' => &["d", "q"],
      'D' => &["D", "Q"],
      'r' if next == Some(&'i') => {
        used = 2;
        &["ri", "rI", "f"]
      }
      'n' => match next {
        Some('k' | 'K' | 'g' | 'G') => &["N"],
        Some('c' | 'C' | 'j' | 'J') => &["Y"],
        Some('w' | 'W' | 'q' | 'Q') => &["R"],
        None => &["n"],
        _ => &["n", "R"],
      },
      _ => &[],
    };
    if words.len() * options.len() > MAX_SPELLINGS {
      return vec![];
    }
    if options.is_empty() {
      words.iter_mut().for_each(|(_, w)| w.push(cs[i]));
    } else {
      words = words
        .iter()
        .flat_map(|(n, w)| {
          options
            .iter()
            .enumerate()
            .map(move |(k, o)| (n + u32::from(k > 0), format!("{w}{o}")))
        })
        .collect();
    }
    i += used;
  }
  words.retain(|(_, w)| contains(w));
  words.sort_by_key(|(n, _)| *n);
  words.into_iter().map(|(_, w)| w).collect()
}

/// A word of cheda's segmentation (SLP1) and the analysis it chose.
pub struct ChedaWord {
  pub text: String,
  pub pada: Option<PadaInfo>,
}

/// cheda's best segmentation of one chunk (SLP1, no spaces). `None` when it fails.
pub fn segment(chunk: &str) -> Option<Vec<ChedaWord>> {
  let tokens = CHEDAKA.run(chunk).ok()?;
  if tokens.is_empty() {
    return None;
  }
  Some(
    tokens
      .iter()
      .map(|t| ChedaWord {
        text: t.text().to_string(),
        pada: t.data().as_ref().map(info),
      })
      .collect(),
  )
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn forms_in_any_spelling() {
    let keys = |w: &str| -> Vec<String> { analyses(w).into_iter().map(|a| a.key).collect() };
    for (forms, lemma) in [
      (&["samam", "samaM"][..], "सम"),
      // The plain stem is in the kosha only as saYcAra.
      (&["saYcAraH", "saMcAraH"], "संचार"),
      (
        &["sambanDam", "saMbanDaM", "saMbaMDam", "sambanDaM"],
        "सम्बन्ध",
      ),
      (&["aNkuraH", "aMkuraH"], "अङ्कुर"),
      (&["sannyAsaH", "saMnyAsaH"], "संन्यास"),
      (&["DarmaH", "DarmmaH"], "धर्म"),
      (&["UrDvam", "UrdDvaM"], "ऊर्ध्व"),
      (&["duHsahaH", "dussahaH"], "दुःसह"),
      (&["paricCedaH", "pariCedaH"], "परिच्छेद"),
    ] {
      let first = keys(forms[0]);
      assert!(!first.is_empty(), "{forms:?}");
      for w in forms {
        assert!(contains(w), "{w}");
        let a = analyses(w);
        assert!(
          a.iter().any(|a| a.lemma == lemma && a.krt.is_none()),
          "{w}: {a:?}"
        );
        assert_eq!(
          keys(w).iter().collect::<std::collections::HashSet<_>>(),
          first.iter().collect(),
          "{w}"
        );
      }
    }
    // An indeclinable first, but सुखम् is more often the noun.
    for w in ["api", "hi", "eva", "taTA"] {
      assert_eq!(analyses(w)[0].kind, PadaKind::Avyaya, "{w}");
    }
    assert_eq!(analyses("suKam")[0].kind, PadaKind::Subanta);
    // A stem listed in two spellings is one reading, as typed.
    let kartr = analyses("kartf");
    assert_eq!(kartr[0].lemma, "कर्तृ");
    assert!(!kartr.iter().any(|a| a.lemma == "कर्त्तृ"), "{kartr:?}");
    // Other words stay other words.
    for bogus in ["samyogaH", "saMaM", "M", "darSSanam"] {
      assert!(!contains(bogus) && analyses(bogus).is_empty(), "{bogus}");
    }
  }

  #[test]
  fn spelling_guesses() {
    for (typed, form) in [
      ("adrakSam", "adrAkzam"),
      ("eDancakre", "eDAYcakre"),
      ("daDiByam", "daDiByAm"),
      ("kriSnasya", "kfzRasya"),
      ("tizTanti", "tizWanti"),
      ("gacCati", "gacCati"),
    ] {
      let got = spellings(typed);
      assert!(got.iter().any(|w| w == form), "{typed}: {got:?}");
    }
    // Fewest changes first.
    assert_eq!(spellings("gacCati")[0], "gacCati");
    // Too ambiguous to guess: bounded.
    let t = std::time::Instant::now();
    assert!(spellings(&"ta".repeat(100)).is_empty());
    let long = spellings("yuDiSTirasyati");
    eprintln!("{long:?} in {:?}", t.elapsed());
  }

  #[test]
  fn kosha_and_cheda() {
    let t = std::time::Instant::now();
    load();
    eprintln!("kosha + cheda loaded in {:?}", t.elapsed());
    for w in [
      "rAmaH",
      "rAmas",
      "gacCati",
      "udBavanam",
      "tTA",
      "taTA",
      "datta",
    ] {
      eprintln!("{w}: contains={} {:#?}", contains(w), analyses(w));
    }
    assert!(contains("gacCati"));
    let causative = analyses("gamayizyati");
    // गमयिष्यति: गम् + णिच्, or इ + णिच् (2.4.46 इणो गमिरबोधने).
    assert!(
      causative.iter().any(|a| a.lemma == "गम् + णिच्"),
      "{causative:?}"
    );
    assert!(contains("udBavanam"));
    let a = analyses("udBavanam");
    assert!(
      a.iter()
        .any(|p| p.lemma == "उद्भवन" && p.krt.as_deref() == Some("ल्युट्")),
      "{a:?}"
    );
    let words: Vec<String> = segment("dattodBavanam")
      .unwrap()
      .into_iter()
      .map(|w| w.text)
      .collect();
    eprintln!("dattodBavanam: {words:?}");
    let datta = analyses("datta");
    // दत्त: "give!" (dā, loṭ 2pl) or the stem (vocative / compound member); not neuter दत्ता first.
    assert_ne!(datta[0].lemma, "दत्ता", "{datta:?}");
    assert!(
      datta.iter().any(|a| a.krt.as_deref() == Some("क्त")),
      "{datta:?}"
    );
    let gacchati = analyses("gacCati");
    assert!(
      gacchati.iter().any(
        |a| matches!(&a.word, Some(WordSpec::Tinanta { dhatu, .. }) if dhatu.code == "01.1137")
      ),
      "{gacchati:?}"
    );
    assert_eq!(words.last().map(String::as_str), Some("udBavanam"));
    let tathaiva = segment("taTEva").unwrap();
    assert!(
      tathaiva
        .iter()
        .all(|w| w.pada.as_ref().is_some_and(|p| p.kind == PadaKind::Avyaya))
    );
    // Causative futures present in the kosha stay whole in cheda, while O + V (वागर्थाविव)
    // still splits.
    for whole in ["gamayizyati", "darSayizyati", "BAvayizyati", "kArayizyati"] {
      let seg: Vec<String> = segment(whole)
        .unwrap()
        .into_iter()
        .map(|w| w.text)
        .collect();
      assert_eq!(seg, vec![whole], "cheda split causative {whole}");
    }
    let vag: Vec<String> = segment("vAgarTAviva")
      .unwrap()
      .into_iter()
      .map(|w| w.text)
      .collect();
    assert_eq!(vag, vec!["vAk", "arTO", "iva"]);
  }
}
