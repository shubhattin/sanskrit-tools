//! The vidyut tools that look words up in the dictionaries: sandhi splits and word analysis (the
//! web API's `/api/vidyut/sandhi/split` and `/api/vidyut/pada`, `src/routes/vidyut.rs`). The rest
//! of vidyut (meter, derivations, tables) needs no data: the app calls `sans_dict::vidyut`.

use crate::store::Store;
use sans_dict::translit::{deva_key, nasal_spellings};
use sans_dict::vidyut::sandhi::{self, Akshara, Part, Reading};
use sans_dict::vidyut::{kosha, to_deva};
use std::collections::{HashMap, HashSet};

/// Longest text a tool reads (the web API's limit).
pub const MAX_TEXT: usize = 2000;
const READINGS: usize = 5;

#[derive(Clone, Debug)]
pub struct Split {
  pub left: String,
  pub right: String,
  pub left_known: bool,
  pub right_known: bool,
}

#[derive(Clone)]
pub struct ChunkSplit {
  pub chunk: String,
  pub aksharas: Vec<Akshara>,
  /// The best whole readings, best first.
  pub readings: Vec<Reading>,
  /// Two-word candidates: both parts known first, then one, then the rest.
  pub splits: Vec<Split>,
}

#[derive(Clone)]
pub struct WordAnalysis {
  pub word: Part,
  /// When the word is not one form: how it splits.
  pub split: Option<Reading>,
}

fn check(text: &str) -> Result<(), String> {
  if text.chars().count() > MAX_TEXT {
    return Err("The text is too long".into());
  }
  Ok(())
}

impl Store {
  /// Which of these keys are headwords or inflected forms in the dictionaries, with their nasals
  /// spelled either way (संचार / सञ्चार, वनं / वनम्).
  pub fn known_words(&self, keys: HashSet<String>) -> HashSet<String> {
    let mut spelled: HashMap<String, Vec<String>> = HashMap::new();
    for k in keys.into_iter().filter(|k| !k.is_empty()) {
      for s in nasal_spellings(&k) {
        spelled.entry(s).or_default().push(k.clone());
      }
    }
    let probes: Vec<String> = spelled.keys().cloned().collect();
    let found = self.known(&probes).unwrap_or_default();
    found
      .into_iter()
      .filter_map(|k| spelled.remove(&k))
      .flatten()
      .collect()
  }

  /// The sandhi splits of a Devanagari text, chunk by chunk.
  pub fn sandhi_split(&self, text: &str) -> Result<Vec<ChunkSplit>, String> {
    check(text)?;
    let chunks = sandhi::chunks(text).map_err(|e| e.to_string())?;
    let next = |i: usize| chunks.get(i + 1).and_then(|n| n.chars().next());
    let lattices: Vec<_> = chunks
      .iter()
      .enumerate()
      .map(|(i, c)| sandhi::lattice_before(c, next(i)))
      .collect();
    let pairs: Vec<_> = chunks.iter().map(|c| sandhi::two_word(c, 120)).collect();
    let mut keys: HashSet<String> = lattices.iter().flat_map(|l| l.words()).collect();
    keys.extend(
      pairs
        .iter()
        .flatten()
        .flat_map(|s| [deva_key(&s.left), deva_key(&s.right)]),
    );
    let known = self.known_words(keys);
    kosha::load();
    let is_known = |k: &str| known.contains(k);
    let is_word = |k: &str| known.contains(k) || kosha::contains(k);
    Ok(
      chunks
        .iter()
        .zip(lattices)
        .zip(pairs)
        .map(|((c, lat), pairs)| {
          let mut splits: Vec<Split> = pairs
            .into_iter()
            .map(|s| Split {
              left_known: is_word(&deva_key(&s.left)),
              right_known: is_word(&deva_key(&s.right)),
              left: s.left,
              right: s.right,
            })
            .collect();
          splits.sort_by_key(|s| std::cmp::Reverse(s.left_known as u8 + s.right_known as u8));
          ChunkSplit {
            chunk: to_deva(c),
            aksharas: sandhi::aksharas(c),
            readings: sandhi::with_cheda(
              sandhi::readings(&lat, &is_known, READINGS),
              c,
              &is_known,
              READINGS,
            ),
            splits,
          }
        })
        .collect(),
    )
  }

  /// What one word form can be, or how it splits when it is several.
  pub fn word(&self, w: &str) -> Result<WordAnalysis, String> {
    check(w)?;
    let chunks = sandhi::chunks(w).map_err(|e| e.to_string())?;
    let [chunk] = chunks.as_slice() else {
      return Err("Give one word (no spaces)".into());
    };
    let forms: Vec<String> = std::iter::once(sandhi::pada_final(chunk))
      .chain(sandhi::final_variants(chunk))
      .collect();
    let lat = sandhi::lattice(chunk);
    let mut keys = lat.words();
    keys.extend(forms.iter().map(|f| sandhi::word_key(f)));
    let known = self.known_words(keys);
    kosha::load();
    let is_known = |k: &str| known.contains(k);
    let parts: Vec<Part> = forms.iter().map(|f| Part::new(f, &is_known)).collect();
    let part = parts.iter().find(|p| p.known).unwrap_or(&parts[0]).clone();
    let split = if !part.analyses.is_empty() {
      None
    } else {
      let readings = sandhi::with_cheda(sandhi::readings(&lat, &is_known, 3), chunk, &is_known, 3);
      readings
        .iter()
        .find(|r| r.cheda)
        .or(readings.first())
        .filter(|r| r.parts.len() > 1)
        .cloned()
    };
    Ok(WordAnalysis { word: part, split })
  }
}
