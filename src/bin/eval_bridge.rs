//! Offline JSONL bridge between the TypeScript/Bun eval harness (`evals/`) and the production
//! Rust prompts, `vidyut` candidate generator, 3-layer parsers, and dictionary agent tools.
//!
//! Keeps 100% prompt and parser parity with production while letting the eval orchestration,
//! provider adapters, budget guards, judges, and reports live cleanly in TypeScript/Bun.
//!
//! Usage: `target/debug/eval-bridge` (reads JSON requests line by line from stdin, writes JSON
//! responses line by line to stdout; initializes Postgres + vidyut kosha once at startup).

use aisdk::core::language_model::LanguageModelOptions;
use aisdk::core::tools::ToolContext;
use sans_dict::agent::poetry::AgentKind;
use sans_dict::agent::prompt::system_prompt as agent_system_prompt;
use sans_dict::agent::tools::{AgentTools, ToolCtx, agent_tools};
use sans_dict::ai::outline::{self, Draft, Words, read_heading, read_otherwise};
use sans_dict::ai::reading::{
  self, AiChunk, AiPassage, GlossLang, Line, MAX_READINGS, MIN_LIKELIHOOD, Pick, align_anvaya,
  describe_chunk_with, describe_read, listed_with, offered_with, read_gloss_line, read_line,
  read_translation_line, resolve_with, text_input, write_tag,
};
use sans_dict::app::init_state;
use sans_dict::routes::vidyut::{READINGS, known_keys, kosha_ready};
use sans_dict::state::AppState;
use sans_dict::translit::{canon_key, convert, deva_key};
use sans_dict::vidyut::kosha;
use sans_dict::vidyut::prakriya;
use sans_dict::vidyut::sandhi::{self, Part, Reading};
use sans_dict::vidyut::{to_deva, to_slp1};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use tokio::io::{self, AsyncBufReadExt, AsyncWriteExt, BufReader};
use vidyut_lipi::Scheme;

type Place = (String, Option<char>);

fn places(chunks: &[String]) -> Vec<Place> {
  chunks
    .iter()
    .enumerate()
    .map(|(i, c)| {
      let next = chunks.get(i + 1).and_then(|n| n.chars().next());
      (c.clone(), next)
    })
    .collect()
}

fn tidy(s: &str) -> String {
  s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Convert a full `PadaInfo.key` suffix (e.g. `जगत् napumsaka sasthi eka`) back to short tag (`n6sg`).
fn parse_key_short_tag(key: &str) -> Option<String> {
  let parts: Vec<&str> = key.split_whitespace().collect();
  if parts.last() == Some(&"avyaya") {
    return Some("ind".into());
  }
  if parts.len() >= 3 {
    let n = parts.len();
    let vac = match parts[n - 1] {
      "eka" => Some("sg"),
      "dvi" => Some("du"),
      "bahu" => Some("pl"),
      _ => None,
    };
    if let Some(v) = vac {
      let vib = match parts[n - 2] {
        "prathama" => Some("1"),
        "dvitiya" => Some("2"),
        "trtiya" => Some("3"),
        "caturthi" => Some("4"),
        "panchami" => Some("5"),
        "sasthi" => Some("6"),
        "saptami" => Some("7"),
        "sambodhana" => Some("voc"),
        _ => None,
      };
      let lin = match parts[n - 3] {
        "pum" => Some("m"),
        "stri" => Some("f"),
        "napumsaka" => Some("n"),
        _ => None,
      };
      if let (Some(l), Some(c)) = (lin, vib) {
        return Some(format!("{l}{c}{v}"));
      }
    }
  }
  if parts.len() >= 4 {
    let n = parts.len();
    let voice = match parts[n - 1] {
      "kartari" => Some(""),
      "karmani" => Some(" karmani"),
      "bhave" => Some(" bhave"),
      _ => None,
    };
    let vac = match parts[n - 2] {
      "eka" => Some("sg"),
      "dvi" => Some("du"),
      "bahu" => Some("pl"),
      _ => None,
    };
    let pur = match parts[n - 3] {
      "prathama" => Some("3"),
      "madhyama" => Some("2"),
      "uttama" => Some("1"),
      _ => None,
    };
    let lak = parts[n - 4];
    if let (Some(vo), Some(v), Some(p)) = (voice, vac, pur) {
      return Some(format!("{lak} {p}{v}{vo}"));
    }
  }
  None
}

async fn compute_readings(
  state: &AppState,
  passages: &[Vec<String>],
) -> Result<HashMap<Place, Vec<Reading>>, String> {
  let chunks: HashSet<Place> = passages.iter().flat_map(|p| places(p)).collect();
  let lattices = tokio::task::spawn_blocking(move || {
    chunks
      .into_iter()
      .map(|p| (sandhi::lattice_before(&p.0, p.1), p))
      .collect::<Vec<_>>()
  })
  .await
  .map_err(|e| format!("lattice join: {e}"))?;
  let keys: HashSet<String> = lattices.iter().flat_map(|(l, _)| l.words()).collect();
  let known = known_keys(state, keys).await.map_err(|e| e.1)?;
  tokio::task::spawn_blocking(move || {
    let is_known = |k: &str| known.contains(k);
    lattices
      .into_iter()
      .map(|(lattice, place)| {
        let readings = sandhi::readings(&lattice, &is_known, READINGS);
        let readings = sandhi::with_cheda(readings, &place.0, &is_known, READINGS);
        (place, readings)
      })
      .collect()
  })
  .await
  .map_err(|e| format!("readings join: {e}"))
}

fn parse_lang(s: Option<&str>) -> Result<GlossLang, String> {
  match s.unwrap_or("en") {
    "en" => Ok(GlossLang::En),
    "hi" => Ok(GlossLang::Hi),
    "bn" => Ok(GlossLang::Bn),
    "mr" => Ok(GlossLang::Mr),
    "ta" => Ok(GlossLang::Ta),
    "te" => Ok(GlossLang::Te),
    "kn" => Ok(GlossLang::Kn),
    "Ml" | "ml" => Ok(GlossLang::Ml),
    "gu" => Ok(GlossLang::Gu),
    "pa" => Ok(GlossLang::Pa),
    "or" => Ok(GlossLang::Or),
    "as" => Ok(GlossLang::As),
    "ne" => Ok(GlossLang::Ne),
    other => Err(format!("unknown lang: {other}")),
  }
}

#[derive(Deserialize)]
struct Request {
  id: Value,
  op: String,
  #[serde(default)]
  params: Value,
}

#[derive(Deserialize)]
struct BuildChedaParams {
  passages: Vec<String>,
  #[serde(default)]
  lang: Option<String>,
  #[serde(default)]
  max_readings: Option<usize>,
  #[serde(default)]
  min_likelihood: Option<f32>,
}

async fn handle_build_cheda(state: &AppState, params: Value) -> Result<Value, String> {
  let p: BuildChedaParams = serde_json::from_value(params).map_err(|e| e.to_string())?;
  let lang = parse_lang(p.lang.as_deref())?;
  let max_r = p.max_readings.unwrap_or(MAX_READINGS);
  let min_l = p.min_likelihood.unwrap_or(MIN_LIKELIHOOD);

  let tidied: Vec<String> = p.passages.iter().map(|s| tidy(s)).collect();
  let mut chunk_lists = Vec::with_capacity(tidied.len());
  for text in &tidied {
    chunk_lists.push(sandhi::passage_chunks(text).map_err(|e| e.0)?);
  }
  let readings_map = compute_readings(state, &chunk_lists).await?;

  let indexed: Vec<(usize, &str)> = tidied
    .iter()
    .enumerate()
    .map(|(i, t)| (i, t.as_str()))
    .collect();
  let mut user_input = text_input(&[], &indexed);
  user_input.push_str("\nCANDIDATES\n");

  let mut passages_out = Vec::with_capacity(tidied.len());
  for (p_idx, (text, chunks)) in tidied.iter().zip(&chunk_lists).enumerate() {
    let mut chunks_out = Vec::with_capacity(chunks.len());
    for (c_idx, place) in places(chunks).into_iter().enumerate() {
      let deva = to_deva(&place.0);
      let r = &readings_map[&place];
      describe_chunk_with(&mut user_input, p_idx, c_idx, &deva, r, max_r, min_l);
      let offered = offered_with(r, max_r, min_l);
      let offered_json: Vec<Value> = offered
        .iter()
        .enumerate()
        .map(|(i, rd)| {
          json!({
            "letter": ((b'A' + i as u8) as char).to_string(),
            "likelihood": rd.likelihood,
            "cheda": rd.cheda,
            "words": rd.parts.iter().map(|pt| pt.text.clone()).collect::<Vec<_>>(),
          })
        })
        .collect();
      chunks_out.push(json!({
        "index": c_idx,
        "chunk": deva,
        "readings": r,
        "offered": offered_json,
      }));
    }
    passages_out.push(json!({
      "index": p_idx,
      "text": text,
      "chunks": chunks_out,
    }));
  }

  Ok(json!({
    "system_prompt": reading::read_prompt(lang),
    "user_input": user_input,
    "max_readings": max_r,
    "min_likelihood": min_l,
    "passages": passages_out,
  }))
}

#[derive(Deserialize)]
struct ScoreReadingChunk {
  chunk: String,
  readings: Vec<Reading>,
}

#[derive(Deserialize)]
struct ScoreReadingParams {
  chunks: Vec<ScoreReadingChunk>,
  raw_output: String,
  #[serde(default)]
  max_readings: Option<usize>,
  #[serde(default)]
  min_likelihood: Option<f32>,
}

async fn handle_score_reading(state: &AppState, params: Value) -> Result<Value, String> {
  let p: ScoreReadingParams = serde_json::from_value(params).map_err(|e| e.to_string())?;
  let max_r = p.max_readings.unwrap_or(MAX_READINGS);
  let min_l = p.min_likelihood.unwrap_or(MIN_LIKELIHOOD);

  let mut total_nonempty_lines = 0usize;
  let mut parsed_chunk_lines = 0usize;
  let mut unparsed_lines: Vec<String> = Vec::new();
  let mut has_anvaya = false;
  let mut anvaya_raw: Vec<(String, bool)> = Vec::new();
  let mut chunk_line_dupes = 0usize;
  let mut seen_chunks: HashSet<usize> = HashSet::new();

  let mut wrong_field_count_chunks = 0usize;
  let mut out_of_range_reading_chunks = 0usize;
  let mut out_of_range_analysis_words = 0usize;
  let mut question_missing_word_chunks = 0usize;
  let mut empty_gloss_words = 0usize;
  let mut resolve_dropped_chunks = 0usize;
  let mut silent_fallback_words = 0usize;
  let mut custom_split_chunks = 0usize;
  let mut stated_tag_words = 0usize;

  let mut resolved_chunks: Vec<Option<AiChunk>> = vec![None; p.chunks.len()];
  let mut layer2_chunks: Vec<Value> = vec![Value::Null; p.chunks.len()];

  // Collect any custom words to batch DB known_keys lookup.
  let mut own_keys: HashSet<String> = HashSet::new();
  let mut parsed_lines = Vec::new();
  for raw_line in p.raw_output.lines() {
    let trimmed = raw_line.trim();
    if trimmed.is_empty() {
      continue;
    }
    total_nonempty_lines += 1;
    match read_line(trimmed) {
      Some(line) => {
        if let Line::Chunk { words, .. } = &line {
          for w in words {
            if let Some(word) = &w.word
              && let Ok(slp1) = to_slp1(word)
            {
              own_keys.insert(sandhi::word_key(&sandhi::pada_final(&slp1)));
            }
          }
        }
        parsed_lines.push(line);
      }
      None => {
        unparsed_lines.push(trimmed.to_string());
      }
    }
  }
  let known = known_keys(state, own_keys).await.map_err(|e| e.1)?;

  for line in parsed_lines {
    match line {
      Line::Anvaya { passage, words } => {
        if passage == 0 {
          has_anvaya = true;
          anvaya_raw = words;
        }
      }
      Line::Chunk {
        passage,
        chunk,
        reading: r_opt,
        words,
      } => {
        if passage != 0 || chunk >= p.chunks.len() {
          continue;
        }
        parsed_chunk_lines += 1;
        if !seen_chunks.insert(chunk) {
          chunk_line_dupes += 1;
        }
        let ch = &p.chunks[chunk];
        let offered = offered_with(&ch.readings, max_r, min_l);
        let listed = listed_with(&ch.readings, max_r, min_l);

        // Layer 1 diagnostics BEFORE resolve_with masks anything.
        let mut l2_words: Vec<Value> = Vec::new();
        let mut mode = "listed";

        match r_opt {
          Some(ri) => {
            if let Some(rd) = offered.get(ri) {
              // Check the single-stated-compound special case that resolve_with accepts.
              let single_compound_override =
                rd.parts.len() > 1 && words.len() == 1 && matches!(words[0].pick, Pick::Stated(..));
              if !single_compound_override && words.len() != rd.parts.len() {
                wrong_field_count_chunks += 1;
              }
              for (wi, part) in rd.parts.iter().enumerate() {
                let wl = words.get(wi);
                match wl {
                  None => {
                    empty_gloss_words += 1;
                    silent_fallback_words += 1;
                    l2_words.push(json!({
                      "word": part.text,
                      "pick_kind": "missing_field",
                      "fallback_used": true,
                      "gloss": "",
                    }));
                  }
                  Some(w) => {
                    if w.gloss.trim().is_empty() {
                      empty_gloss_words += 1;
                    }
                    match &w.pick {
                      Pick::Listed(n) => {
                        let found = listed
                          .iter()
                          .find(|(txt, _)| *txt == part.text)
                          .and_then(|(_, a)| a.get(*n).copied());
                        let fallback = found.is_none();
                        if fallback {
                          out_of_range_analysis_words += 1;
                          silent_fallback_words += 1;
                        }
                        l2_words.push(json!({
                          "word": part.text,
                          "pick_kind": "listed",
                          "listed_index": n,
                          "matched_lemma": found.map(|a| a.lemma.clone()),
                          "matched_tag": found.and_then(|a| a.tag()).map(write_tag),
                          "fallback_used": fallback,
                          "gloss": w.gloss,
                        }));
                      }
                      Pick::Stated(stem, tag) => {
                        stated_tag_words += 1;
                        l2_words.push(json!({
                          "word": part.text,
                          "pick_kind": "stated",
                          "stated_stem": stem,
                          "stated_tag": write_tag(*tag),
                          "fallback_used": false,
                          "gloss": w.gloss,
                        }));
                      }
                      Pick::None => {
                        silent_fallback_words += 1;
                        l2_words.push(json!({
                          "word": part.text,
                          "pick_kind": "none",
                          "fallback_used": true,
                          "gloss": w.gloss,
                        }));
                      }
                    }
                  }
                }
              }
            } else {
              out_of_range_reading_chunks += 1;
            }
          }
          None => {
            mode = "custom";
            custom_split_chunks += 1;
            if words.iter().any(|w| w.word.is_none()) {
              question_missing_word_chunks += 1;
            }
            for w in &words {
              if w.gloss.trim().is_empty() {
                empty_gloss_words += 1;
              }
              match &w.pick {
                Pick::Stated(stem, tag) => {
                  stated_tag_words += 1;
                  l2_words.push(json!({
                    "word": w.word,
                    "pick_kind": "stated",
                    "stated_stem": stem,
                    "stated_tag": write_tag(*tag),
                    "fallback_used": false,
                    "gloss": w.gloss,
                  }));
                }
                Pick::Listed(n) => {
                  l2_words.push(json!({
                    "word": w.word,
                    "pick_kind": "listed",
                    "listed_index": n,
                    "fallback_used": false,
                    "gloss": w.gloss,
                  }));
                }
                Pick::None => {
                  silent_fallback_words += 1;
                  l2_words.push(json!({
                    "word": w.word,
                    "pick_kind": "none",
                    "fallback_used": true,
                    "gloss": w.gloss,
                  }));
                }
              }
            }
          }
        }

        let make = |w: &str| {
          let form = sandhi::pada_final(&to_slp1(w).ok()?);
          (!sandhi::word_key(&form).is_empty()).then(|| Part::new(&form, &|k| known.contains(k)))
        };
        let resolved = resolve_with(&ch.chunk, &ch.readings, r_opt, words, make, max_r, min_l);
        if resolved.is_none() {
          resolve_dropped_chunks += 1;
          mode = "dropped";
        }
        resolved_chunks[chunk] = resolved;
        layer2_chunks[chunk] = json!({
          "chunk_index": chunk,
          "chunk": ch.chunk,
          "mode": mode,
          "reading_index": r_opt,
          "reading_letter": r_opt.map(|i| ((b'A' + i as u8) as char).to_string()),
          "words": l2_words,
        });
      }
    }
  }

  let missing_chunks = (0..p.chunks.len())
    .filter(|i| !seen_chunks.contains(i))
    .count();
  let aligned_anvaya = align_anvaya(anvaya_raw.clone(), &resolved_chunks);
  let passage = AiPassage {
    chunks: resolved_chunks,
    anvaya: aligned_anvaya,
  };
  let complete = passage.complete();

  // Compute canonical words + tags for Layer 3 (what the user actually sees).
  let mut layer3_chunks = Vec::with_capacity(passage.chunks.len());
  for (i, ch_opt) in passage.chunks.iter().enumerate() {
    match ch_opt {
      None => layer3_chunks.push(Value::Null),
      Some(c) => {
        let words_json: Vec<Value> = c
          .words
          .iter()
          .map(|w| {
            // Find the matching PadaInfo to report normalized lemma + short tag.
            let mut found_tag: Option<String> = None;
            let mut found_lemma: Option<String> = None;
            if let Some(key) = &w.analysis_key {
              let search_parts: Vec<&Part> = match &c.parts {
                Some(pts) => pts.iter().collect(),
                None => p.chunks[i]
                  .readings
                  .iter()
                  .flat_map(|r| r.parts.iter())
                  .collect(),
              };
              'outer: for pt in search_parts {
                for a in &pt.analyses {
                  if &a.key == key {
                    found_lemma = Some(a.lemma.clone());
                    found_tag = a.tag().map(write_tag);
                    break 'outer;
                  }
                }
              }
            }
            if found_tag.is_none()
              && let Some(key) = &w.analysis_key
            {
              found_tag = parse_key_short_tag(key);
            }
            json!({
              "word": w.word,
              "analysis_key": w.analysis_key,
              "lemma": found_lemma,
              "tag": found_tag,
              "gloss": w.gloss,
            })
          })
          .collect();
        layer3_chunks.push(json!({
          "chunk": c.chunk,
          "words": words_json,
        }));
      }
    }
  }

  let anvaya_total_words: usize = passage.chunks.iter().flatten().map(|c| c.words.len()).sum();
  let anvaya_aligned_count = passage.anvaya.iter().filter(|a| a.at.is_some()).count();

  Ok(json!({
    "layer1": {
      "total_nonempty_lines": total_nonempty_lines,
      "parsed_chunk_lines": parsed_chunk_lines,
      "unparsed_lines": unparsed_lines,
      "has_anvaya": has_anvaya,
      "chunk_line_dupes": chunk_line_dupes,
      "missing_chunks": missing_chunks,
      "wrong_field_count_chunks": wrong_field_count_chunks,
      "out_of_range_reading_chunks": out_of_range_reading_chunks,
      "out_of_range_analysis_words": out_of_range_analysis_words,
      "question_missing_word_chunks": question_missing_word_chunks,
      "empty_gloss_words": empty_gloss_words,
      "resolve_dropped_chunks": resolve_dropped_chunks,
      "silent_fallback_words": silent_fallback_words,
      "custom_split_chunks": custom_split_chunks,
      "stated_tag_words": stated_tag_words,
    },
    "layer2": {
      "chunks": layer2_chunks,
      "anvaya_raw": anvaya_raw,
    },
    "layer3": {
      "complete": complete,
      "anvaya_aligned_count": anvaya_aligned_count,
      "anvaya_total_words": anvaya_total_words,
      "chunks": layer3_chunks,
      "passage": passage,
    },
  }))
}

#[derive(Deserialize)]
struct BuildOutlineItem {
  text: String,
  reading: AiPassage,
}

#[derive(Deserialize)]
struct BuildOutlineParams {
  passages: Vec<BuildOutlineItem>,
}

async fn handle_build_outline(state: &AppState, params: Value) -> Result<Value, String> {
  let p: BuildOutlineParams = serde_json::from_value(params).map_err(|e| e.to_string())?;
  let tidied: Vec<String> = p.passages.iter().map(|it| tidy(&it.text)).collect();
  let mut chunk_lists = Vec::with_capacity(tidied.len());
  for text in &tidied {
    chunk_lists.push(sandhi::passage_chunks(text).map_err(|e| e.0)?);
  }
  let splits = compute_readings(state, &chunk_lists).await?;

  let indexed: Vec<(usize, &str)> = tidied
    .iter()
    .enumerate()
    .map(|(i, t)| (i, t.as_str()))
    .collect();
  let mut user_input = text_input(&[], &indexed);
  user_input.push_str("\nWORDS\n");

  let mut passages_out = Vec::with_capacity(p.passages.len());
  for (p_idx, (item, chunks)) in p.passages.iter().zip(&chunk_lists).enumerate() {
    let words = Words::of(&item.reading);
    let odd: Vec<String> = places(chunks)
      .into_iter()
      .enumerate()
      .filter_map(|(i, place)| {
        let written = to_deva(&place.0);
        if let Some(rw) = read_otherwise(&item.reading, i) {
          return Some(format!("{written} (read as {rw})"));
        }
        let known = |r: &Reading| r.parts.iter().all(|x| x.known);
        (!splits[&place].first().is_some_and(known)).then_some(written)
      })
      .collect();
    outline::describe(&mut user_input, p_idx, &words, &odd);
    let written: Vec<String> = chunks.iter().map(|c| to_deva(c)).collect();
    let numbered: Vec<Value> = words
      .summary()
      .into_iter()
      .enumerate()
      .map(
        |(i, (text, key, gloss))| json!({ "index": i, "text": text, "key": key, "gloss": gloss }),
      )
      .collect();
    passages_out.push(json!({
      "index": p_idx,
      "text": tidied[p_idx],
      "word_count": words.len(),
      "numbered_words": numbered,
      "check": odd,
      "written": written,
    }));
  }

  Ok(json!({
    "system_prompt": outline::PROMPT,
    "user_input": user_input,
    "passages": passages_out,
  }))
}

#[derive(Deserialize)]
struct ScoreOutlineParams {
  reading: AiPassage,
  written: Vec<String>,
  raw_output: String,
}

fn handle_score_outline(params: Value) -> Result<Value, String> {
  let p: ScoreOutlineParams = serde_json::from_value(params).map_err(|e| e.to_string())?;
  let words = Words::of(&p.reading);
  let total_words = words.len();
  let mut draft = Draft::new(words, p.written);

  let mut total_nonempty_lines = 0usize;
  let mut accepted_lines = 0usize;
  let mut rejected_lines = 0usize;
  let mut depth_clamps = 0usize;
  let mut attempted_misprints = 0usize;
  let mut accepted_misprints = 0usize;
  let mut attempted_hyphenations = 0usize;
  let mut kept_hyphenations = 0usize;
  let mut seen_heading = false;
  let mut active = false;

  for raw_line in p.raw_output.lines() {
    let trimmed = raw_line.trim();
    if trimmed.is_empty() {
      continue;
    }
    total_nonempty_lines += 1;
    if let Some(heading) = read_heading(trimmed) {
      seen_heading = true;
      active = heading == Some(0);
      continue;
    }
    if !seen_heading {
      active = true;
    }
    if !active {
      continue;
    }
    if trimmed.starts_with('!') {
      attempted_misprints += 1;
      if draft.read(trimmed) {
        accepted_misprints += 1;
        accepted_lines += 1;
      } else {
        rejected_lines += 1;
      }
      continue;
    }
    // Check raw depth before Draft clamps it, and check attempted hyphenated words.
    let mut fields = trimmed.split('|').map(str::trim);
    let raw_depth = fields.next().and_then(|d| d.parse::<usize>().ok());
    let prev_deepest = draft.outline.lines.last().map_or(0, |l| l.depth + 1);
    let raw_hyphen_count = fields
      .filter(|f| {
        f.split_once(char::is_whitespace)
          .is_some_and(|(id, text)| id != "-" && text.contains('-'))
      })
      .count();
    attempted_hyphenations += raw_hyphen_count;

    let before_lines = draft.outline.lines.len();
    if draft.read(trimmed) {
      accepted_lines += 1;
      if let Some(d) = raw_depth
        && d > prev_deepest
      {
        depth_clamps += 1;
      }
      if draft.outline.lines.len() > before_lines {
        let added = &draft.outline.lines[before_lines];
        kept_hyphenations += added.words.iter().filter(|w| w.text.contains('-')).count();
      }
    } else {
      rejected_lines += 1;
    }
  }

  let placed_words = draft.placed_count();
  let usable = draft.usable();
  let coverage = if total_words == 0 {
    0.0
  } else {
    placed_words as f64 / total_words as f64
  };
  let dropped_hyphenations = attempted_hyphenations.saturating_sub(kept_hyphenations);

  Ok(json!({
    "layer1": {
      "total_nonempty_lines": total_nonempty_lines,
      "accepted_lines": accepted_lines,
      "rejected_lines": rejected_lines,
      "depth_clamps": depth_clamps,
      "attempted_misprints": attempted_misprints,
      "accepted_misprints": accepted_misprints,
      "attempted_hyphenations": attempted_hyphenations,
      "kept_hyphenations": kept_hyphenations,
      "dropped_hyphenations": dropped_hyphenations,
    },
    "layer3": {
      "usable": usable,
      "total_words": total_words,
      "placed_words": placed_words,
      "coverage": coverage,
      "outline": draft.outline,
    },
  }))
}

#[derive(Deserialize)]
struct BuildTranslateParams {
  passages: Vec<String>,
  #[serde(default)]
  lang: Option<String>,
}

fn handle_build_translate(params: Value) -> Result<Value, String> {
  let p: BuildTranslateParams = serde_json::from_value(params).map_err(|e| e.to_string())?;
  let lang = parse_lang(p.lang.as_deref())?;
  let tidied: Vec<String> = p.passages.iter().map(|s| tidy(s)).collect();
  let indexed: Vec<(usize, &str)> = tidied
    .iter()
    .enumerate()
    .map(|(i, t)| (i, t.as_str()))
    .collect();
  Ok(json!({
    "system_prompt": reading::translation_prompt(lang),
    "user_input": text_input(&[], &indexed),
  }))
}

#[derive(Deserialize)]
struct ScoreTranslateParams {
  raw_output: String,
  passage_count: usize,
}

fn handle_score_translate(params: Value) -> Result<Value, String> {
  let p: ScoreTranslateParams = serde_json::from_value(params).map_err(|e| e.to_string())?;
  let mut parsed: HashMap<usize, String> = HashMap::new();
  let mut unparsed_lines = Vec::new();
  for line in p.raw_output.lines() {
    let t = line.trim();
    if t.is_empty() {
      continue;
    }
    match read_translation_line(t) {
      Some((idx, text)) if idx < p.passage_count => {
        parsed.entry(idx).or_insert(text);
      }
      _ => unparsed_lines.push(t.to_string()),
    }
  }
  let missing: Vec<usize> = (0..p.passage_count)
    .filter(|i| !parsed.contains_key(i))
    .collect();
  Ok(json!({
    "parsed": parsed,
    "unparsed_lines": unparsed_lines,
    "missing_passages": missing,
    "complete": missing.is_empty(),
  }))
}

#[derive(Deserialize)]
struct BuildGlossParams {
  passages: Vec<BuildOutlineItem>,
  lang: String,
}

fn handle_build_gloss(params: Value) -> Result<Value, String> {
  let p: BuildGlossParams = serde_json::from_value(params).map_err(|e| e.to_string())?;
  let lang = parse_lang(Some(&p.lang))?;
  let tidied: Vec<String> = p.passages.iter().map(|it| tidy(&it.text)).collect();
  let indexed: Vec<(usize, &str)> = tidied
    .iter()
    .enumerate()
    .map(|(i, t)| (i, t.as_str()))
    .collect();
  let mut user_input = text_input(&[], &indexed);
  user_input.push_str("\nWORDS\n");
  for (p_idx, item) in p.passages.iter().enumerate() {
    for (c_idx, chunk) in item.reading.chunks.iter().enumerate() {
      if let Some(c) = chunk {
        describe_read(&mut user_input, p_idx, c_idx, c);
      }
    }
  }
  Ok(json!({
    "system_prompt": reading::gloss_prompt(lang),
    "user_input": user_input,
  }))
}

#[derive(Deserialize)]
struct ScoreGlossParams {
  raw_output: String,
  chunk_word_counts: Vec<usize>,
}

fn handle_score_gloss(params: Value) -> Result<Value, String> {
  let p: ScoreGlossParams = serde_json::from_value(params).map_err(|e| e.to_string())?;
  let mut glosses: Vec<Option<Vec<String>>> = vec![None; p.chunk_word_counts.len()];
  let mut wrong_count_chunks = 0usize;
  let mut unparsed_lines = Vec::new();
  for line in p.raw_output.lines() {
    let t = line.trim();
    if t.is_empty() {
      continue;
    }
    match read_gloss_line(t) {
      Some((0, c, gs)) if c < p.chunk_word_counts.len() => {
        if gs.len() == p.chunk_word_counts[c] {
          glosses[c] = Some(gs);
        } else {
          wrong_count_chunks += 1;
        }
      }
      _ => unparsed_lines.push(t.to_string()),
    }
  }
  let complete = glosses.iter().all(Option::is_some);
  Ok(json!({
    "complete": complete,
    "wrong_count_chunks": wrong_count_chunks,
    "unparsed_lines": unparsed_lines,
    "glosses": glosses,
  }))
}

async fn handle_agent_init(state: &AppState, tools: &AgentTools) -> Result<Value, String> {
  let dictionaries = state.dictionaries().await.map_err(|e| e.to_string())?;
  let prompt = agent_system_prompt(&dictionaries, &[], AgentKind::General);
  Ok(json!({
    "system_prompt": prompt,
    "tools": tools.specs,
  }))
}

#[derive(Deserialize)]
struct AgentExecParams {
  name: String,
  #[serde(default)]
  arguments: Value,
}

async fn handle_agent_exec(tools: &AgentTools, params: Value) -> Result<Value, String> {
  let p: AgentExecParams = serde_json::from_value(params).map_err(|e| e.to_string())?;
  let tool = tools
    .tools
    .iter()
    .find(|t| t.name == p.name)
    .ok_or_else(|| format!("unknown tool: {}", p.name))?;
  let ctx = ToolContext::new(LanguageModelOptions::default());
  let out = tool
    .execute
    .call(ctx, p.arguments)
    .await
    .map_err(|e| e.to_string())?;
  Ok(json!({ "output": out }))
}

#[derive(Deserialize)]
struct WordsParams {
  words: Vec<String>,
}

fn handle_prakriya_join(params: Value) -> Result<Value, String> {
  let p: WordsParams = serde_json::from_value(params).map_err(|e| e.to_string())?;
  let forms = prakriya::join_words(&p.words).map_err(|e| e.0)?;
  Ok(json!({ "forms": forms }))
}

fn handle_kosha_analyze(params: Value) -> Result<Value, String> {
  let p: WordsParams = serde_json::from_value(params).map_err(|e| e.to_string())?;
  let mut out = HashMap::new();
  for w in p.words {
    let slp1 = to_slp1(&w).map_err(|e| e.0)?;
    let analyses = kosha::usual_analyses(&slp1);
    let compact: Vec<Value> = analyses
      .iter()
      .map(|a| {
        json!({
          "lemma": a.lemma,
          "key": a.key,
          "tag": a.tag().map(write_tag),
          "dhatu": a.dhatu,
          "krt": a.krt,
        })
      })
      .collect();
    out.insert(w, compact);
  }
  Ok(json!({ "analyses": out }))
}

fn handle_iast_to_deva(params: Value) -> Result<Value, String> {
  let p: WordsParams = serde_json::from_value(params).map_err(|e| e.to_string())?;
  let out: Vec<String> = p
    .words
    .iter()
    .map(|w| convert(w, Scheme::Iast, Scheme::Devanagari))
    .collect();
  Ok(json!({ "texts": out }))
}

fn handle_canon_keys(params: Value) -> Result<Value, String> {
  let p: WordsParams = serde_json::from_value(params).map_err(|e| e.to_string())?;
  let out: Vec<String> = p.words.iter().map(|w| canon_key(&deva_key(w))).collect();
  Ok(json!({ "keys": out }))
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
  let state = init_state().await?;
  kosha_ready().await.map_err(|e| e.1)?;
  let tools = agent_tools(
    &ToolCtx {
      state: state.clone(),
      preferred_dicts: Vec::<String>::new().into(),
      web_search: None,
    },
    AgentKind::General,
  );

  let stdin = io::stdin();
  let mut stdout = io::stdout();
  let mut lines = BufReader::new(stdin).lines();

  while let Some(line) = lines.next_line().await? {
    let line = line.trim();
    if line.is_empty() {
      continue;
    }
    let req: Request = match serde_json::from_str(line) {
      Ok(r) => r,
      Err(e) => {
        let resp = json!({ "id": null, "ok": false, "error": format!("bad json: {e}") });
        stdout.write_all(resp.to_string().as_bytes()).await?;
        stdout.write_all(b"\n").await?;
        stdout.flush().await?;
        continue;
      }
    };
    let result = match req.op.as_str() {
      "ping" => Ok(json!({ "pong": true })),
      "build-cheda" => handle_build_cheda(&state, req.params).await,
      "score-reading" => handle_score_reading(&state, req.params).await,
      "build-outline" => handle_build_outline(&state, req.params).await,
      "score-outline" => handle_score_outline(req.params),
      "build-translate" => handle_build_translate(req.params),
      "score-translate" => handle_score_translate(req.params),
      "build-gloss" => handle_build_gloss(req.params),
      "score-gloss" => handle_score_gloss(req.params),
      "agent-init" => handle_agent_init(&state, &tools).await,
      "agent-exec" => handle_agent_exec(&tools, req.params).await,
      "prakriya-join" => handle_prakriya_join(req.params),
      "kosha-analyze" => handle_kosha_analyze(req.params),
      "iast-to-deva" => handle_iast_to_deva(req.params),
      "canon-keys" => handle_canon_keys(req.params),
      other => Err(format!("unknown op: {other}")),
    };
    let resp = match result {
      Ok(val) => json!({ "id": req.id, "ok": true, "result": val }),
      Err(err) => json!({ "id": req.id, "ok": false, "error": err }),
    };
    stdout.write_all(resp.to_string().as_bytes()).await?;
    stdout.write_all(b"\n").await?;
    stdout.flush().await?;
  }
  Ok(())
}
