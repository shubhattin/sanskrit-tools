//! Meter identification (vidyut-chandas): syllable scansion, the best-matching meter, every
//! compatible vṛtta, and the meter catalogue.
//!
//! vidyut's catalogue (`data/chandas/meters.tsv`, from the Vṛttaratnākara) has the vṛttas and
//! seven jātis, but not anuṣṭubh. Since most verses are ślokas, anuṣṭubh is checked here.

use super::{Result, err, to_deva, to_slp1};
use serde::Serialize;
use std::sync::LazyLock;
use utoipa::ToSchema;
use vidyut_chandas::{Akshara, Chandas, MatchType, VrttaWeight, Weight};

static CHANDAS: LazyLock<Chandas> = LazyLock::new(|| {
  Chandas::from_text(include_str!("data/chandas/meters.tsv")).expect("embedded meters.tsv parses")
});

const ANUSHTUBH: &str = "अनुष्टुप्";
/// vidyut's name for a free mix of two similar vṛttas (इन्द्रवज्रा / उपेन्द्रवज्रा). It finds the mix
/// itself, so its vṛtta list does not have it.
const UPAJATI_SLP1: &str = "upajAti";
const UPAJATI: &str = "उपजातिः";

#[derive(Serialize, ToSchema, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MeterKind {
  /// Fixed syllable pattern.
  Vrtta,
  /// Counted by mātrās.
  Jati,
  /// The śloka: eight syllables a pāda, weights fixed only at the 5th–7th.
  Anushtubh,
}

#[derive(Serialize, ToSchema, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Fit {
  /// The whole text fits the meter.
  Full,
  /// Whole pādas fit.
  Pada,
  /// The text fits the start of the meter.
  Prefix,
}

#[derive(Serialize, ToSchema)]
pub struct MeterMatch {
  pub name: String,
  pub kind: MeterKind,
  pub fit: Fit,
  /// For a śloka whose odd pāda leaves the common (pathyā) pattern: which vipulā it is
  /// (`na-vipulā`, `bha-vipulā`, `ma-vipulā`, `ra-vipulā`; several joined with `, `).
  pub note: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct Syllable {
  pub text: String,
  /// Guru (heavy, 2 mātrās); otherwise laghu.
  pub guru: bool,
}

#[derive(Serialize, ToSchema)]
pub struct ScannedLine {
  pub syllables: Vec<Syllable>,
  /// `L` / `G` per syllable.
  pub pattern: String,
  /// The pattern in gaṇas (य म त र ज भ न स, then ल / ग for the rest).
  pub ganas: Vec<String>,
  pub matras: i32,
}

#[derive(Serialize, ToSchema)]
pub struct Scansion {
  pub lines: Vec<ScannedLine>,
  pub best: Option<MeterMatch>,
  /// Other vṛttas the text is compatible with.
  pub others: Vec<MeterMatch>,
}

/// Verse text → SLP1 lines. Daṇḍas end lines; verse numbers and blank lines are dropped.
fn lines(text: &str) -> Result<Vec<String>> {
  let text: String = text
    .chars()
    .map(|c| match c {
      '।' | '॥' | '|' => '\n',
      '०'..='९' | '0'..='9' => ' ',
      c => c,
    })
    .collect();
  let mut out = Vec::new();
  for l in text.lines() {
    let s = to_slp1(l)?;
    if s.chars().any(|c| c.is_ascii_alphabetic()) {
      out.push(s);
    }
  }
  if out.is_empty() {
    return err("Enter a verse");
  }
  Ok(out)
}

fn weight_char(w: Weight) -> char {
  match w {
    Weight::G => 'G',
    Weight::L => 'L',
  }
}

/// `GGLGLLLGLLGLGG` → `त भ ज ज ग ग`.
pub fn ganas(pattern: &str) -> Vec<String> {
  let chars: Vec<char> = pattern.chars().collect();
  let mut out = Vec::new();
  let mut chunks = chars.chunks_exact(3);
  for c in chunks.by_ref() {
    let s: String = c.iter().collect();
    out.push(
      match s.as_str() {
        "LGG" => "य",
        "GGG" => "म",
        "GGL" => "त",
        "GLG" => "र",
        "LGL" => "ज",
        "GLL" => "भ",
        "LLL" => "न",
        "LLG" => "स",
        _ => "?",
      }
      .to_string(),
    );
  }
  for c in chunks.remainder() {
    out.push(if *c == 'G' { "ग" } else { "ल" }.to_string());
  }
  out
}

fn scanned(row: &[Akshara]) -> ScannedLine {
  let pattern: String = row.iter().map(|a| weight_char(a.weight())).collect();
  ScannedLine {
    syllables: row
      .iter()
      .map(|a| Syllable {
        text: to_deva(a.text()),
        guru: a.weight() == Weight::G,
      })
      .collect(),
    ganas: ganas(&pattern),
    matras: row.iter().map(|a| a.num_matras()).sum(),
    pattern,
  }
}

fn fit(m: MatchType) -> Option<Fit> {
  match m {
    MatchType::Full => Some(Fit::Full),
    MatchType::Pada => Some(Fit::Pada),
    MatchType::Prefix => Some(Fit::Prefix),
    MatchType::None => None,
  }
}

/// (vidyut's `Padya` type is not exported; its name tells jātis from vṛttas.)
fn padya_match(name: &str, m: MatchType) -> Option<MeterMatch> {
  let kind = if CHANDAS.jatis().iter().any(|j| j.name() == name) {
    MeterKind::Jati
  } else {
    MeterKind::Vrtta
  };
  Some(MeterMatch {
    name: if name == UPAJATI_SLP1 {
      UPAJATI.into()
    } else {
      to_deva(name)
    },
    kind,
    fit: fit(m)?,
    note: None,
  })
}

/// What the 5th–7th syllables of an odd pāda make it: pathyā (`None`) or one of the vipulās.
/// `Err` when no śloka has this pattern.
fn odd_cadence(w: &[Weight]) -> std::result::Result<Option<&'static str>, ()> {
  use Weight::{G, L};
  match w {
    [L, G, G] => Ok(None),
    [L, L, L] => Ok(Some("na-vipulā")),
    [G, L, L] => Ok(Some("bha-vipulā")),
    [G, G, G] => Ok(Some("ma-vipulā")),
    [G, L, G] => Ok(Some("ra-vipulā")),
    _ => Err(()),
  }
}

/// Anuṣṭubh: whole half-verses of 16 syllables (or full pādas of 8). Even pādas have the 5th
/// laghu, 6th guru, 7th laghu; odd pādas are pathyā (L G G there) or one of the four vipulās. In
/// no pāda are the 2nd and 3rd both laghu.
fn anushtubh(rows: &[Vec<Akshara>]) -> Option<MeterMatch> {
  use Weight::{G, L};
  let flat: Vec<Weight> = rows.iter().flatten().map(|a| a.weight()).collect();
  if flat.is_empty() || !flat.len().is_multiple_of(8) {
    return None;
  }
  if flat.chunks(8).any(|pada| pada[1..3] == [L, L]) {
    return None;
  }
  let found = |fit, note| {
    Some(MeterMatch {
      name: ANUSHTUBH.into(),
      kind: MeterKind::Anushtubh,
      fit,
      note,
    })
  };
  // A lone pāda can be odd or even: only the shared 5th laghu / 6th guru is checked.
  if flat.len() == 8 {
    return (flat[4..6] == [L, G])
      .then(|| found(Fit::Pada, None))
      .flatten();
  }
  if !flat.len().is_multiple_of(16) {
    return None;
  }
  let mut vipulas: Vec<&str> = Vec::new();
  for half in flat.chunks(16) {
    if half[12..15] != [L, G, L] {
      return None;
    }
    if let Some(v) = odd_cadence(&half[4..7]).ok()?
      && !vipulas.contains(&v)
    {
      vipulas.push(v);
    }
  }
  let fit = if flat.len() >= 32 {
    Fit::Full
  } else {
    Fit::Pada
  };
  found(fit, (!vipulas.is_empty()).then(|| vipulas.join(", ")))
}

/// Scans a verse (Devanagari; a line per pāda or half-verse, daṇḍas also end lines) and names
/// its meter.
pub fn identify(text: &str) -> Result<Scansion> {
  let c = &*CHANDAS;
  let lines = lines(text)?;
  let joined = lines.join("\n");
  let m = c.classify(&joined);
  let rows = m.aksharas();
  let mut best = m
    .padya()
    .as_ref()
    .and_then(|p| padya_match(p.name(), m.match_type()));
  let all = c.classify_all(&joined);
  let mut others = all
    .padyas()
    .iter()
    .zip(all.match_types())
    .filter_map(|(p, &t)| padya_match(p.name(), t))
    .filter(|o| best.as_ref().is_none_or(|b| b.name != o.name))
    .fold(Vec::<MeterMatch>::new(), |mut acc, o| {
      // vidyut's catalogue has a few names twice (variants); list each once.
      if !acc.iter().any(|a| a.name == o.name) {
        acc.push(o);
      }
      acc
    });
  // Anuṣṭubh is checked here: it beats a partial match (short vṛttas match the start of anything),
  // and a whole śloka also beats a jāti whose mātrās it happens to have. A full vṛtta wins:
  // anuṣṭubh then stays a candidate.
  if let Some(a) = anushtubh(rows) {
    if best
      .as_ref()
      .is_none_or(|b| b.fit != Fit::Full || (b.kind == MeterKind::Jati && a.fit == Fit::Full))
    {
      if let Some(b) = best.take() {
        others.insert(0, b);
      }
      best = Some(a);
    } else {
      others.insert(0, a);
    }
  }
  Ok(Scansion {
    lines: rows.iter().map(|r| scanned(r)).collect(),
    best,
    others,
  })
}

#[derive(Serialize, ToSchema)]
pub struct MeterPada {
  /// `L` / `G`, `.` for "either" (pāda-final syllables).
  pub pattern: String,
  pub ganas: Vec<String>,
  /// Caesura (yati) after these syllable counts.
  pub yati: Vec<usize>,
}

#[derive(Serialize, ToSchema)]
pub struct MeterInfo {
  pub name: String,
  pub kind: MeterKind,
  /// Vṛtta: one entry per distinct pāda (samavṛttas have one).
  pub padas: Vec<MeterPada>,
  /// Jāti: mātrās per pāda.
  pub matras: Vec<i32>,
  /// Syllables per pāda (vṛtta, anuṣṭubh).
  pub syllables: Vec<usize>,
}

/// The meter catalogue: anuṣṭubh, the vṛttas (shortest first), then the jātis.
pub fn meters() -> Vec<MeterInfo> {
  let c = &*CHANDAS;
  let mut out = vec![MeterInfo {
    name: ANUSHTUBH.into(),
    kind: MeterKind::Anushtubh,
    padas: vec![
      MeterPada {
        pattern: "....LGG.".into(),
        ganas: vec![],
        yati: vec![],
      },
      MeterPada {
        pattern: "....LGL.".into(),
        ganas: vec![],
        yati: vec![],
      },
    ],
    matras: vec![],
    syllables: vec![8, 8, 8, 8],
  }];
  let mut vrttas: Vec<MeterInfo> = c
    .vrttas()
    .iter()
    .map(|v| {
      let mut padas: Vec<MeterPada> = Vec::new();
      for p in v.padas() {
        let pattern: String = p
          .weights()
          .iter()
          .map(|w| match w {
            VrttaWeight::G => 'G',
            VrttaWeight::L => 'L',
            VrttaWeight::Any => '.',
          })
          .collect();
        if padas.iter().any(|x| x.pattern == pattern) {
          continue;
        }
        padas.push(MeterPada {
          ganas: ganas(&pattern.replace('.', "G")),
          yati: p.yati().to_vec(),
          pattern,
        });
      }
      MeterInfo {
        name: to_deva(v.name()),
        kind: MeterKind::Vrtta,
        syllables: v.padas().iter().map(|p| p.weights().len()).collect(),
        padas,
        matras: vec![],
      }
    })
    .collect();
  vrttas.push(MeterInfo {
    name: UPAJATI.into(),
    kind: MeterKind::Vrtta,
    padas: vec![MeterPada {
      pattern: ".GLGGLLGLGG".into(),
      // इन्द्रवज्रा starts with त, उपेन्द्रवज्रा with ज.
      ganas: ["त/ज", "त", "ज", "ग", "ग"].map(String::from).to_vec(),
      yati: vec![],
    }],
    matras: vec![],
    syllables: vec![11; 4],
  });
  vrttas.sort_by_key(|m| m.syllables.first().copied().unwrap_or(0));
  out.extend(vrttas);
  out.extend(c.jatis().iter().map(|j| MeterInfo {
    name: to_deva(j.name()),
    kind: MeterKind::Jati,
    padas: vec![],
    matras: j.matras().to_vec(),
    syllables: vec![],
  }));
  out
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn identifies_meters() {
    let s = identify("मातः समस्तजगतां मधुकैटभारेः").unwrap();
    assert_eq!(s.lines[0].pattern, "GGLGLLLGLLGLGG");
    assert_eq!(s.lines[0].ganas.join(" "), "त भ ज ज ग ग");
    assert_eq!(s.best.unwrap().name, "वसन्ततिलका");
    let gita = "धर्मक्षेत्रे कुरुक्षेत्रे समवेता युयुत्सवः।\nमामकाः पाण्डवाश्चैव किमकुर्वत सञ्जय॥१॥";
    let s = identify(gita).unwrap();
    assert_eq!(s.best.unwrap().name, "अनुष्टुप्");
    assert!(identify("abc").is_err());
    let pada = identify("वागर्थाविव सम्पृक्तौ").unwrap();
    assert_eq!(pada.best.unwrap().name, "अनुष्टुप्");
    assert!(!pada.others.is_empty());
    assert!(meters().len() > 140);
  }

  /// Ślokas of the Gītā, the Rāmāyaṇa, Raghuvaṃśa 1 and the subhāṣitas.
  const SLOKAS: &[&str] = &[
    "धर्मक्षेत्रे कुरुक्षेत्रे समवेता युयुत्सवः।\nमामकाः पाण्डवाश्चैव किमकुर्वत सञ्जय॥",
    "दृष्ट्वा तु पाण्डवानीकं व्यूढं दुर्योधनस्तदा।\nआचार्यमुपसङ्गम्य राजा वचनमब्रवीत्॥",
    "पश्यैतां पाण्डुपुत्राणामाचार्य महतीं चमूम्।\nव्यूढां द्रुपदपुत्रेण तव शिष्येण धीमता॥",
    "अशोच्यानन्वशोचस्त्वं प्रज्ञावादांश्च भाषसे।\nगतासूनगतासूंश्च नानुशोचन्ति पण्डिताः॥",
    "कर्मण्येवाधिकारस्ते मा फलेषु कदाचन।\nमा कर्मफलहेतुर्भूर्मा ते सङ्गोऽस्त्वकर्मणि॥",
    "यदा यदा हि धर्मस्य ग्लानिर्भवति भारत।\nअभ्युत्थानमधर्मस्य तदात्मानं सृजाम्यहम्॥",
    "परित्राणाय साधूनां विनाशाय च दुष्कृताम्।\nधर्मसंस्थापनार्थाय सम्भवामि युगे युगे॥",
    "सर्वधर्मान्परित्यज्य मामेकं शरणं व्रज।\nअहं त्वा सर्वपापेभ्यो मोक्षयिष्यामि मा शुचः॥",
    "श्रद्धावाँल्लभते ज्ञानं तत्परः संयतेन्द्रियः।\nज्ञानं लब्ध्वा परां शान्तिमचिरेणाधिगच्छति॥",
    "क्रोधाद्भवति सम्मोहः सम्मोहात्स्मृतिविभ्रमः।\nस्मृतिभ्रंशाद्बुद्धिनाशो बुद्धिनाशात्प्रणश्यति॥",
    "वागर्थाविव सम्पृक्तौ वागर्थप्रतिपत्तये।\nजगतः पितरौ वन्दे पार्वतीपरमेश्वरौ॥",
    "क्व सूर्यप्रभवो वंशः क्व चाल्पविषया मतिः।\nतितीर्षुर्दुस्तरं मोहादुडुपेनास्मि सागरम्॥",
    "मन्दः कवियशः प्रार्थी गमिष्याम्युपहास्यताम्।\nप्रांशुलभ्ये फले लोभादुद्बाहुरिव वामनः॥",
    "विद्या ददाति विनयं विनयाद्याति पात्रताम्।\nपात्रत्वाद्धनमाप्नोति धनाद्धर्मं ततः सुखम्॥",
    "मा निषाद प्रतिष्ठां त्वमगमः शाश्वतीः समाः।\nयत्क्रौञ्चमिथुनादेकमवधीः काममोहितम्॥",
    "गुरुर्ब्रह्मा गुरुर्विष्णुर्गुरुर्देवो महेश्वरः।\nगुरुः साक्षात्परं ब्रह्म तस्मै श्रीगुरवे नमः॥",
    "अयं निजः परो वेति गणना लघुचेतसाम्।\nउदारचरितानां तु वसुधैव कुटुम्बकम्॥",
    "यत्र योगेश्वरः कृष्णो यत्र पार्थो धनुर्धरः।\nतत्र श्रीर्विजयो भूतिर्ध्रुवा नीतिर्मतिर्मम॥",
    "अनन्तविजयं राजा कुन्तीपुत्रो युधिष्ठिरः।\nनकुलः सहदेवश्च सुघोषमणिपुष्पकौ॥",
    "ध्यायतो विषयान्पुंसः सङ्गस्तेषूपजायते।\nसङ्गात्सञ्जायते कामः कामात्क्रोधोऽभिजायते॥",
    "श्रुतिविप्रतिपन्ना ते यदा स्थास्यति निश्चला।\nसमाधावचला बुद्धिस्तदा योगमवाप्स्यसि॥",
    "अथ व्यवस्थितान्दृष्ट्वा धार्तराष्ट्रान्कपिध्वजः।\nप्रवृत्ते शस्त्रसम्पाते धनुरुद्यम्य पाण्डवः॥",
    "योगस्थः कुरु कर्माणि सङ्गं त्यक्त्वा धनञ्जय।\nसिद्ध्यसिद्ध्योः समो भूत्वा समत्वं योग उच्यते॥",
    "यदृच्छया चोपपन्नं स्वर्गद्वारमपावृतम्।\nसुखिनः क्षत्रियाः पार्थ लभन्ते युद्धमीदृशम्॥",
  ];

  #[test]
  fn reads_real_slokas() {
    for v in SLOKAS {
      let best = identify(v).unwrap().best.unwrap();
      assert_eq!(best.name, ANUSHTUBH, "{v}");
      assert!(best.fit == Fit::Full, "{v}");
    }
    let note = |v: &str| identify(v).unwrap().best.unwrap().note;
    // विद्या ददाति विनयं (na), स्मृतिभ्रंशाद्बुद्धिनाशः (ra).
    let find = |s: &str| SLOKAS.iter().find(|v| v.starts_with(s)).unwrap();
    assert_eq!(note(find("विद्या")).as_deref(), Some("na-vipulā"));
    assert_eq!(note(find("क्रोधाद्")).as_deref(), Some("ra-vipulā"));
    assert_eq!(note(SLOKAS[0]), None);
  }

  /// A half-verse with these weights (ता = G, त = L).
  fn half(pattern: &str) -> Vec<Vec<Akshara>> {
    let text: String = pattern
      .chars()
      .map(|c| if c == 'G' { "tA" } else { "ta" })
      .collect();
    CHANDAS.classify(&text).aksharas().to_vec()
  }

  #[test]
  fn checks_anushtubh_cadences() {
    let note = |odd: &str| {
      let m = anushtubh(&half(&format!("GGGG{odd}GGGGGLGLG")));
      m.map(|m| m.note.unwrap_or_default())
    };
    assert_eq!(note("LGG").as_deref(), Some(""));
    assert_eq!(note("LLL").as_deref(), Some("na-vipulā"));
    assert_eq!(note("GLL").as_deref(), Some("bha-vipulā"));
    assert_eq!(note("GGG").as_deref(), Some("ma-vipulā"));
    assert_eq!(note("GLG").as_deref(), Some("ra-vipulā"));
    for bad in ["LGL", "LLG", "GGL"] {
      assert!(note(bad).is_none(), "{bad}");
    }
    // Even pāda: only L G L.
    assert!(anushtubh(&half("GGGGLGGGGGGGLGGG")).is_none());
    // The 2nd and 3rd are not both laghu, in either pāda.
    assert!(anushtubh(&half("GLLGLGGGGGGGLGLG")).is_none());
    assert!(anushtubh(&half("GGGGLGGGGLLGLGLG")).is_none());
    // L G L in an odd pāda: प्रमाणिका, not a śloka.
    let v = "नमामि भक्तवत्सलं कृपालुशीलकोमलम्।\nभजामि ते पदाम्बुजम् अकामिनां स्वधामदम्॥";
    let v = identify(v).unwrap();
    assert!(v.others.iter().all(|m| m.name != ANUSHTUBH));
    assert_eq!(v.best.unwrap().name, "प्रमाणिका");
  }

  #[test]
  fn identifies_upajati_and_arya() {
    let gita_11_15 = "पश्यामि देवांस्तव देव देहे\nसर्वांस्तथा भूतविशेषसङ्घान्।\n\
      ब्रह्माणमीशं कमलासनस्थम्\nऋषींश्च सर्वानुरगांश्च दिव्यान्॥";
    let best = identify(gita_11_15).unwrap().best.unwrap();
    assert_eq!(best.name, UPAJATI);
    assert!(best.kind == MeterKind::Vrtta && best.fit == Fit::Full);
    let info = meters().into_iter().find(|m| m.name == UPAJATI).unwrap();
    assert_eq!(info.syllables, vec![11; 4]);
    assert_eq!(info.padas[0].pattern, ".GLGGLLGLGG");

    // Abhijñānaśākuntala 1.2.
    let arya = "आ परितोषाद्विदुषां न साधु मन्ये प्रयोगविज्ञानम्।\n\
      बलवदपि शिक्षितानामात्मन्यप्रत्ययं चेतः॥";
    let best = identify(arya).unwrap().best.unwrap();
    assert_eq!(best.name, "आर्या");
    assert!(best.kind == MeterKind::Jati && best.fit == Fit::Full);
  }

  /// A final consonant closes the last syllable, unless the next line's vowel takes it.
  #[test]
  fn weighs_final_consonants() {
    let first = |t: &str| identify(t).unwrap().lines[0].pattern.clone();
    assert_eq!(first("अनीकम्"), "LGG");
    assert_eq!(first("अनीकम्\nएव"), "LGL");
    assert_eq!(first("अनीकम्\nतत्"), "LGG");
  }
}
