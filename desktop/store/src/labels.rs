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
    LakaraId::VidhiLin => "potential",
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
