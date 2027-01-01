//! Sanskrit names of the grammatical categories.

use sans_dict::vidyut::kosha::{PadaInfo, PadaKind};
use sans_dict::vidyut::prakriya::*;

pub fn lakara(l: LakaraId) -> &'static str {
  match l {
    LakaraId::Lat => "लट्",
    LakaraId::Lit => "लिट्",
    LakaraId::Lut => "लुट्",
    LakaraId::Lrt => "लृट्",
    LakaraId::Lot => "लोट्",
    LakaraId::Lan => "लङ्",
    LakaraId::VidhiLin => "विधिलिङ्",
    LakaraId::AshirLin => "आशीर्लिङ्",
    LakaraId::Lun => "लुङ्",
    LakaraId::Lrn => "लृङ्",
  }
}
/// What the lakāra is used for, in English.
pub fn lakara_hint(l: LakaraId) -> &'static str {
  match l {
    LakaraId::Lat => "present",
    LakaraId::Lit => "perfect",
    LakaraId::Lut => "periphrastic future",
    LakaraId::Lrt => "simple future",
    LakaraId::Lot => "imperative",
    LakaraId::Lan => "imperfect",
    LakaraId::VidhiLin => "optative",
    LakaraId::AshirLin => "benedictive",
    LakaraId::Lun => "aorist",
    LakaraId::Lrn => "conditional",
  }
}
pub fn prayoga(p: PrayogaId) -> &'static str {
  match p {
    PrayogaId::Kartari => "कर्तरि",
    PrayogaId::Karmani => "कर्मणि",
    PrayogaId::Bhave => "भावे",
  }
}
pub fn pada(p: PadaId) -> &'static str {
  match p {
    PadaId::Parasmaipada => "परस्मैपदम्",
    PadaId::Atmanepada => "आत्मनेपदम्",
  }
}
pub fn purusha(p: PurushaId) -> &'static str {
  match p {
    PurushaId::Prathama => "प्रथमः",
    PurushaId::Madhyama => "मध्यमः",
    PurushaId::Uttama => "उत्तमः",
  }
}
pub fn vacana(v: VacanaId) -> &'static str {
  match v {
    VacanaId::Eka => "एकवचनम्",
    VacanaId::Dvi => "द्विवचनम्",
    VacanaId::Bahu => "बहुवचनम्",
  }
}
pub fn linga(l: LingaId) -> &'static str {
  match l {
    LingaId::Pum => "पुंलिङ्गम्",
    LingaId::Stri => "स्त्रीलिङ्गम्",
    LingaId::Napumsaka => "नपुंसकलिङ्गम्",
  }
}
pub fn vibhakti(v: VibhaktiId) -> &'static str {
  match v {
    VibhaktiId::Prathama => "प्रथमा",
    VibhaktiId::Dvitiya => "द्वितीया",
    VibhaktiId::Trtiya => "तृतीया",
    VibhaktiId::Caturthi => "चतुर्थी",
    VibhaktiId::Panchami => "पञ्चमी",
    VibhaktiId::Sasthi => "षष्ठी",
    VibhaktiId::Saptami => "सप्तमी",
    VibhaktiId::Sambodhana => "सम्बोधनम्",
  }
}
pub fn sanadi(s: SanadiId) -> &'static str {
  match s {
    SanadiId::Nic => "णिच्",
    SanadiId::San => "सन्",
    SanadiId::Yan => "यङ्",
    SanadiId::YanLuk => "यङ्लुक्",
  }
}
pub fn gana(g: i64) -> &'static str {
  match g {
    1 => "भ्वादिः",
    2 => "अदादिः",
    3 => "जुहोत्यादिः",
    4 => "दिवादिः",
    5 => "स्वादिः",
    6 => "तुदादिः",
    7 => "रुधादिः",
    8 => "तनादिः",
    9 => "क्र्यादिः",
    10 => "चुरादिः",
    _ => "",
  }
}
/// A Dhātupāṭha root's voice (`P` | `A` | `U`).
pub fn root_pada(p: &str) -> &'static str {
  match p {
    "P" => "परस्मैपदी",
    "A" => "आत्मनेपदी",
    "U" => "उभयपदी",
    _ => "",
  }
}
pub fn source(s: &str) -> &'static str {
  match s {
    "ashtadhyayi_shabda" => "ashtadhyayi.com",
    "heritage_decl" => "Heritage · declension",
    "heritage_kridanta" => "Heritage · kṛdanta",
    "heritage_conj" => "Heritage · conjugation",
    _ => "",
  }
}

pub fn prayoga_hint(p: PrayogaId) -> &'static str {
  match p {
    PrayogaId::Kartari => "active",
    PrayogaId::Karmani => "passive",
    PrayogaId::Bhave => "impersonal",
  }
}
pub fn sanadi_hint(s: SanadiId) -> &'static str {
  match s {
    SanadiId::Nic => "causative",
    SanadiId::San => "desiderative",
    SanadiId::Yan | SanadiId::YanLuk => "intensive",
  }
}
pub fn samasa(k: SamasaKind) -> (&'static str, &'static str) {
  match k {
    SamasaKind::Tatpurusha => ("तत्पुरुषः", "determinative"),
    SamasaKind::Karmadharaya => ("कर्मधारयः", "descriptive"),
    SamasaKind::Dvigu => ("द्विगुः", "numeral"),
    SamasaKind::Bahuvrihi => ("बहुव्रीहिः", "possessive"),
    SamasaKind::Dvandva => ("द्वन्द्वः", "copulative"),
    SamasaKind::SamaharaDvandva => ("समाहारद्वन्द्वः", "collective"),
    SamasaKind::Avyayibhava => ("अव्ययीभावः", "adverbial"),
  }
}
pub fn purusha_full(p: PurushaId) -> &'static str {
  match p {
    PurushaId::Prathama => "प्रथमपुरुषः",
    PurushaId::Madhyama => "मध्यमपुरुषः",
    PurushaId::Uttama => "उत्तमपुरुषः",
  }
}
pub fn linga_short(l: LingaId) -> &'static str {
  match l {
    LingaId::Pum => "पुं",
    LingaId::Stri => "स्त्री",
    LingaId::Napumsaka => "नपुं",
  }
}
fn vacana_short(v: VacanaId) -> &'static str {
  match v {
    VacanaId::Eka => "एक॰",
    VacanaId::Dvi => "द्वि॰",
    VacanaId::Bahu => "बहु॰",
  }
}
fn purusha_short(p: PurushaId) -> &'static str {
  match p {
    PurushaId::Prathama => "प्रथम॰",
    PurushaId::Madhyama => "मध्यम॰",
    PurushaId::Uttama => "उत्तम॰",
  }
}
/// १२ of 12
pub fn deva_num(n: impl std::fmt::Display) -> String {
  let digit = |c: char| match c.to_digit(10) {
    Some(d) => char::from_u32('०' as u32 + d).unwrap_or(c),
    None => c,
  };
  n.to_string().chars().map(digit).collect()
}

/// A form's grammar in brief, a term each: `नपुं प्रथमा एक॰`, `लट् प्रथम॰ एक॰`, `अव्ययम्`.
pub fn tags(i: &PadaInfo) -> Vec<&'static str> {
  let mut p = Vec::new();
  match i.kind {
    PadaKind::Avyaya => p.push("अव्ययम्"),
    PadaKind::Subanta => {
      p.extend(i.linga.map(linga_short));
      p.extend(i.vibhakti.map(vibhakti));
      p.extend(i.vacana.map(vacana_short));
    }
    PadaKind::Tinanta => {
      p.extend(i.lakara.map(lakara));
      p.extend(i.purusha.map(purusha_short));
      p.extend(i.vacana.map(vacana_short));
      p.extend(i.prayoga.filter(|x| *x != PrayogaId::Kartari).map(prayoga));
    }
  }
  p
}

/// One feature of a word for reading: the glossary's term, its everyday Sanskrit name, and what it
/// means (`padaFeatures` of the website).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Feature {
  pub term: &'static str,
  pub sa: &'static str,
  pub en: &'static str,
}

pub fn plain_features(i: &PadaInfo) -> Vec<Feature> {
  let f = |term, sa, en| Feature { term, sa, en };
  let number = |v: VacanaId| {
    f(
      vacana(v),
      vacana(v),
      match v {
        VacanaId::Eka => "one",
        VacanaId::Dvi => "two",
        VacanaId::Bahu => "many",
      },
    )
  };
  let mut out = Vec::new();
  match i.kind {
    PadaKind::Avyaya => out.push(f("अव्ययम्", "अव्ययम्", "never changes its form")),
    PadaKind::Tinanta => {
      out.extend(i.lakara.map(|l| {
        let (sa, en) = match l {
          LakaraId::Lat => ("वर्तमानकालः", "present"),
          LakaraId::Lit => ("परोक्षभूतकालः", "past, long ago (perfect)"),
          LakaraId::Lut => ("अनद्यतनभविष्यत्कालः", "future, not today"),
          LakaraId::Lrt => ("भविष्यत्कालः", "future"),
          LakaraId::Lot => ("आज्ञार्थः", "command, “let …”"),
          LakaraId::Lan => ("भूतकालः (अनद्यतनः)", "past, not today"),
          LakaraId::VidhiLin => ("विध्यर्थः", "“should, may, would”"),
          LakaraId::AshirLin => ("आशीर्वादः", "blessing, “may …”"),
          LakaraId::Lun => ("भूतकालः (सामान्यः)", "past (aorist)"),
          LakaraId::Lrn => ("सङ्केतार्थः", "“would have …, if”"),
        };
        f(lakara(l), sa, en)
      }));
      out.extend(i.purusha.map(|p| {
        use VacanaId::*;
        let who = match (p, i.vacana.unwrap_or(Eka)) {
          (PurushaId::Prathama, Eka) => "he, she, it",
          (PurushaId::Prathama, Dvi) => "they two",
          (PurushaId::Prathama, Bahu) => "they",
          (PurushaId::Madhyama, Eka) => "you",
          (PurushaId::Madhyama, Dvi) => "you two",
          (PurushaId::Madhyama, Bahu) => "you all",
          (PurushaId::Uttama, Eka) => "I",
          (PurushaId::Uttama, Dvi) => "we two",
          (PurushaId::Uttama, Bahu) => "we",
        };
        f(purusha_full(p), purusha_full(p), who)
      }));
      out.extend(i.vacana.map(number));
      match i.prayoga {
        Some(PrayogaId::Karmani) => out.push(f("कर्मणि", "कर्मणि प्रयोगः", "passive")),
        Some(PrayogaId::Bhave) => out.push(f("भावे", "भावे प्रयोगः", "impersonal")),
        _ => {}
      }
    }
    PadaKind::Subanta => {
      out.extend(i.vibhakti.map(|v| {
        let (sa, en) = match v {
          VibhaktiId::Prathama => ("प्रथमा विभक्तिः", "who / what (subject)"),
          VibhaktiId::Dvitiya => ("द्वितीया विभक्तिः", "whom / what (object), to"),
          VibhaktiId::Trtiya => ("तृतीया विभक्तिः", "by, with, through"),
          VibhaktiId::Caturthi => ("चतुर्थी विभक्तिः", "for, to"),
          VibhaktiId::Panchami => ("पञ्चमी विभक्तिः", "from, because of"),
          VibhaktiId::Sasthi => ("षष्ठी विभक्तिः", "of, ’s"),
          VibhaktiId::Saptami => ("सप्तमी विभक्तिः", "in, on, at, when"),
          VibhaktiId::Sambodhana => ("सम्बोधनम्", "calling: “O …!”"),
        };
        f(vibhakti(v), sa, en)
      }));
      out.extend(i.vacana.map(number));
      out.extend(i.linga.map(|l| {
        let en = match l {
          LingaId::Pum => "masculine",
          LingaId::Stri => "feminine",
          LingaId::Napumsaka => "neuter",
        };
        f(linga(l), linga(l), en)
      }));
    }
  }
  out
}

/// The features of a kosha analysis (`पुंलिङ्गम् · तृतीया · एकवचनम्`).
pub fn features(i: &PadaInfo) -> String {
  let mut p: Vec<&str> = Vec::new();
  match i.kind {
    PadaKind::Avyaya => p.push("अव्ययम्"),
    PadaKind::Subanta => {
      p.extend(i.linga.map(linga));
      p.extend(i.vibhakti.map(vibhakti));
      p.extend(i.vacana.map(vacana));
    }
    PadaKind::Tinanta => {
      p.extend(i.lakara.map(lakara));
      p.extend(i.prayoga.filter(|x| *x != PrayogaId::Kartari).map(prayoga));
      p.extend(i.purusha.map(purusha));
      p.extend(i.vacana.map(vacana));
    }
  }
  p.join(" · ")
}
