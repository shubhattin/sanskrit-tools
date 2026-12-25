//! The Cheda reader (`/vidyut/cheda`): a text of any length, read passage by passage (a verse, a
//! sentence or two).
//!
//! - `POST /api/vidyut/cheda` (public): vidyut's reading of the passages: how each written chunk can
//!   split, what each word can be, the meter. Everything the page shows without AI.
//! - `POST /api/vidyut/ai/cheda` (signed in): which split and analysis is meant, what each word
//!   means here, and the prose order. A stream ([`AiEvent`]): each chunk as soon as it is read.
//! - `POST /api/vidyut/ai/translate` (signed in): a translation, only when asked for.
//! - `POST /api/vidyut/ai/outline` (signed in): the words of a passage already read laid out from the
//!   main idea down (खण्डान्वयः), and misprints; only when asked for.
//!
//! The model's side (prompts, lines) is [`crate::ai::reading`] and [`crate::ai::outline`]. Every
//! passage is cached on its own, so a changed verse costs one verse.

use super::vidyut::{READINGS, known_keys, kosha_ready};
use super::{ApiError, ApiResult};
use crate::ai::outline::{
  self, AiOutline, Draft, Words, outline_key, read_heading, read_otherwise,
};
use crate::ai::reading::{
  self, AiChunk, AiPassage, AiWord, GlossLang, Line, align_anvaya, read_key, translation_key,
};
use crate::ai::usage::Ledger;
use crate::ai::{self, AiError, AiModel, Effort, Shelf};
use crate::auth::AuthUser;
use crate::gateway::GatewayAuth;
use crate::state::AppState;
use crate::vidyut::chandas::{self, Fit, MeterMatch};
use crate::vidyut::sandhi::{self, Part, Reading};
use crate::vidyut::{InputError, to_deva, to_slp1};
use axum::Json;
use axum::body::{Body, Bytes};
use axum::extract::State;
use axum::http::{StatusCode, header};
use axum::response::Response;
use futures_util::{StreamExt, stream};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::convert::Infallible;
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};
use utoipa::ToSchema;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

pub fn openapi_router() -> OpenApiRouter<AppState> {
  OpenApiRouter::new().routes(routes!(cheda))
}

/// [`crate::app::router`] serves these behind [`crate::auth::require_user`].
pub fn ai_openapi_router() -> OpenApiRouter<AppState> {
  OpenApiRouter::new()
    .routes(routes!(ai_cheda))
    .routes(routes!(ai_translate))
    .routes(routes!(ai_outline))
}

// ---- passages -------------------------------------------------------------------------------

/// Passages of one request to vidyut, and to the model.
const MAX_PASSAGES: usize = 12;
/// Passages whose earlier answers can be fetched at once.
const MAX_CACHED: usize = 60;
const MAX_PASSAGE_CHARS: usize = 2_000;
const MAX_PASSAGE_WORDS: usize = 80;
/// Words of one request to vidyut: each can take it a few milliseconds.
const MAX_WORDS: usize = 400;
/// Of the text before the passages, the model sees the last part.
const MAX_BEFORE_CHARS: usize = 2_000;

fn check_passages(passages: &[String], max: usize) -> Result<(), ApiError> {
  if passages.is_empty() || passages.len() > max {
    return Err(ApiError::bad_request(format!(
      "Send 1 to {max} passages at a time"
    )));
  }
  if passages
    .iter()
    .any(|p| p.chars().count() > MAX_PASSAGE_CHARS)
  {
    return Err(ApiError::bad_request("A passage is too long"));
  }
  Ok(())
}

fn passage_chunks(passage: &str) -> Result<Vec<String>, InputError> {
  let chunks = sandhi::passage_chunks(passage)?;
  if chunks.len() > MAX_PASSAGE_WORDS {
    return Err(InputError(format!(
      "At most {MAX_PASSAGE_WORDS} words in a passage"
    )));
  }
  Ok(chunks)
}

/// A written word (SLP1) and the sound the next one starts with, which can change its end.
type Place = (String, Option<char>);

fn places(chunks: &[String]) -> impl Iterator<Item = Place> {
  chunks.iter().enumerate().map(|(i, c)| {
    let next = chunks.get(i + 1).and_then(|n| n.chars().next());
    (c.clone(), next)
  })
}

/// The best readings of each chunk of these passages, each worked out once however often it comes.
async fn read_chunks(
  state: &AppState,
  passages: impl Iterator<Item = &[String]>,
) -> Result<HashMap<Place, Vec<Reading>>, ApiError> {
  let blocking = |e: tokio::task::JoinError| ApiError::internal(format!("split: {e}"));
  let chunks: HashSet<Place> = passages.flat_map(places).collect();
  let lattices = tokio::task::spawn_blocking(move || {
    chunks
      .into_iter()
      .map(|p| (sandhi::lattice_before(&p.0, p.1), p))
      .collect::<Vec<_>>()
  })
  .await
  .map_err(blocking)?;
  let keys: HashSet<String> = lattices.iter().flat_map(|(l, _)| l.words()).collect();
  let (known, ready) = tokio::join!(known_keys(state, keys), kosha_ready());
  let (known, ()) = (known?, ready?);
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
  .map_err(blocking)
}

#[derive(Deserialize, ToSchema)]
pub struct ChedaRequest {
  /// 1 to 12 passages in Devanagari, in order (a verse, a sentence or two), each up to 80 words,
  /// together up to 400.
  passages: Vec<String>,
}

#[derive(Serialize, ToSchema)]
pub struct ChedaChunk {
  /// A written word (what stands between two spaces).
  chunk: String,
  /// How it reads as words, likeliest first.
  readings: Vec<Reading>,
}

#[derive(Serialize, ToSchema)]
pub struct ChedaPassage {
  chunks: Vec<ChedaChunk>,
  /// The meter, when whole pādas fit one.
  meter: Option<MeterMatch>,
}

/// The meter of a passage, when it scans as verse. Two pādas at least: any eight syllables of prose
/// can be a pāda of a śloka.
fn meter(passage: &str) -> Option<MeterMatch> {
  let scan = chandas::identify(passage).ok()?;
  let syllables: usize = scan.lines.iter().map(|l| l.syllables.len()).sum();
  scan
    .best
    .filter(|m| m.fit != Fit::Prefix && syllables >= 16)
}

#[utoipa::path(
    post,
    path = "/api/vidyut/cheda",
    operation_id = "vidyut.cheda",
    tag = "vidyut",
    request_body = ChedaRequest,
    responses(
        (status = 200, description = "Per passage: its written words with their best readings, and its meter", body = Vec<ChedaPassage>),
        (status = 400, description = "Empty / not Devanagari / too long", body = super::ErrorBody),
        (status = 500, description = "Database error", body = super::ErrorBody),
    )
)]
pub async fn cheda(
  State(state): State<AppState>,
  Json(r): Json<ChedaRequest>,
) -> ApiResult<Vec<ChedaPassage>> {
  check_passages(&r.passages, MAX_PASSAGES)?;
  let passages: Vec<Vec<String>> = r
    .passages
    .iter()
    .map(|p| passage_chunks(p))
    .collect::<Result<_, _>>()?;
  if passages.iter().map(Vec::len).sum::<usize>() > MAX_WORDS {
    return Err(ApiError::bad_request(format!(
      "At most {MAX_WORDS} words at a time"
    )));
  }
  let readings = read_chunks(&state, passages.iter().map(Vec::as_slice)).await?;
  Ok(Json(
    passages
      .iter()
      .zip(&r.passages)
      .map(|(chunks, text)| ChedaPassage {
        chunks: places(chunks)
          .map(|p| ChedaChunk {
            chunk: to_deva(&p.0),
            readings: readings[&p].clone(),
          })
          .collect(),
        meter: meter(text),
      })
      .collect(),
  ))
}

// ---- the AI's reading -----------------------------------------------------------------------

/// What the AI streams send (server-sent events, one JSON object each).
#[derive(Serialize, ToSchema, Debug)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AiEvent {
  /// One written word read.
  Chunk {
    passage: usize,
    index: usize,
    chunk: AiChunk,
  },
  /// A passage read to its end, with the prose order. Not `whole`: some of it did not come.
  Passage {
    passage: usize,
    reading: AiPassage,
    whole: bool,
  },
  Translation {
    passage: usize,
    text: String,
  },
  /// An outline as far as it is written; `done` once it is whole.
  Outline {
    passage: usize,
    outline: AiOutline,
    done: bool,
  },
  /// The model failed; what came before stands.
  Error {
    message: String,
  },
  /// The end. `missing`: passages without a (whole) answer.
  Done {
    missing: Vec<usize>,
  },
}

type Events = UnboundedSender<AiEvent>;

#[derive(Deserialize, ToSchema)]
pub struct AiChedaRequest {
  /// The passages as sent to `/api/vidyut/cheda`, up to 12 (60 with `cached_only`).
  passages: Vec<String>,
  /// What stands before them, for the sense.
  #[serde(default)]
  before: Vec<String>,
  /// Language of the meanings.
  #[serde(default)]
  lang: GlossLang,
  /// How long the model thinks. Each effort has its own readings.
  #[serde(default)]
  effort: Effort,
  /// Which model reads. Each has its own readings; none named: the server's default.
  #[serde(default)]
  model: Option<AiModel>,
  /// Only what was read before: no model call.
  #[serde(default)]
  cached_only: bool,
  /// Read the passages again, also those read before; the new readings take the place of the old
  /// ones, for everyone. Admins only, and not with `cached_only`.
  #[serde(default)]
  force: bool,
}

impl AiChedaRequest {
  /// Who may have passages read again, and when it makes sense.
  fn check_force(&self, admin: bool) -> Result<(), ApiError> {
    if self.force && !admin {
      return Err(ApiError(
        StatusCode::FORBIDDEN,
        "Only an admin can have passages read again".into(),
      ));
    }
    if self.force && self.cached_only {
      return Err(ApiError::bad_request(
        "`force` reads again, `cached_only` never reads: send one of them",
      ));
    }
    Ok(())
  }
}

/// One spacing, so that the same passage is the same question.
fn tidy(passages: &[String]) -> Vec<String> {
  passages
    .iter()
    .map(|p| p.split_whitespace().collect::<Vec<_>>().join(" "))
    .collect()
}

/// The end of what stands before the passages.
fn tail(before: &[String]) -> Vec<String> {
  let mut room = MAX_BEFORE_CHARS;
  let mut out: Vec<String> = tidy(before)
    .into_iter()
    .rev()
    .take_while(|p| {
      let n = p.chars().count();
      let fits = n <= room;
      room = room.saturating_sub(n);
      fits
    })
    .collect();
  out.reverse();
  out
}

fn events_response(rx: tokio::sync::mpsc::UnboundedReceiver<AiEvent>) -> Response {
  let frames = stream::unfold(rx, |mut rx| async {
    let event = rx.recv().await?;
    let json = serde_json::to_string(&event).unwrap_or_default();
    Some((
      Ok::<_, Infallible>(Bytes::from(format!("data: {json}\n\n"))),
      rx,
    ))
  });
  Response::builder()
    // Not compressed (CompressionLayer leaves event streams alone), so nothing waits in a buffer.
    .header(header::CONTENT_TYPE, "text/event-stream")
    .header(header::CACHE_CONTROL, "no-cache")
    .header("x-accel-buffering", "no")
    .body(Body::from_stream(frames.boxed()))
    .expect("the headers are valid")
}

fn report(tx: &Events, e: AiError) {
  let message = match e {
    AiError::Upstream(m) => {
      eprintln!("vidyut ai: {m}");
      "The AI did not answer"
    }
    AiError::NotConfigured => "AI is not configured",
    AiError::RateLimited => "Too many AI requests; please try again later",
  };
  let _ = tx.send(AiEvent::Error {
    message: message.into(),
  });
}

#[utoipa::path(
    post,
    path = "/api/vidyut/ai/cheda",
    operation_id = "vidyut.aiCheda",
    tag = "vidyut",
    request_body = AiChedaRequest,
    responses(
        (status = 200, description = "The passages read in context, as server-sent events: `chunk` for each written word, `passage` when one is whole (at once if it was read before), `error`, `done`", body = AiEvent, content_type = "text/event-stream"),
        (status = 400, description = "Bad text, or `force` with `cached_only`", body = super::ErrorBody),
        (status = 401, description = "Not signed in", body = super::ErrorBody),
        (status = 403, description = "`force` without the admin role", body = super::ErrorBody),
        (status = 429, description = "Rate limit exceeded", body = super::ErrorBody),
        (status = 503, description = "AI not configured", body = super::ErrorBody),
    )
)]
pub async fn ai_cheda(
  State(state): State<AppState>,
  auth: AuthUser,
  gateway: GatewayAuth,
  Json(r): Json<AiChedaRequest>,
) -> Result<Response, ApiError> {
  r.check_force(auth.admin)?;
  check_passages(
    &r.passages,
    if r.cached_only {
      MAX_CACHED
    } else {
      MAX_PASSAGES
    },
  )?;
  let model = ai::model_for(r.model);
  let shelf = Shelf::of(&auth);
  let texts = tidy(&r.passages);
  let key = |lang, p: usize| read_key(&model, lang, r.effort, &texts[p]);
  let all = 0..texts.len();

  // In this language, and (for meanings alone) in any other.
  let mut langs = vec![r.lang];
  if !r.cached_only {
    langs.extend(GlossLang::ALL.into_iter().filter(|l| *l != r.lang));
  }
  let keys = langs
    .iter()
    .flat_map(|&l| all.clone().map(move |p| (l, p)))
    .map(|(l, p)| key(l, p))
    .collect();
  let cached: HashMap<String, AiPassage> = if r.force {
    HashMap::new()
  } else {
    ai::cached(&state.db, &shelf, keys).await
  };

  let (tx, rx) = unbounded_channel();
  let mut ask: Vec<usize> = Vec::new();
  let mut reword: Vec<(usize, AiPassage)> = Vec::new();
  for p in all {
    if let Some(reading) = cached.get(&key(r.lang, p)).cloned() {
      let _ = tx.send(AiEvent::Passage {
        passage: p,
        reading,
        whole: true,
      });
    } else if let Some(other) = langs[1..]
      .iter()
      .find_map(|&l| cached.get(&key(l, p)).cloned())
    {
      reword.push((p, other));
    } else {
      ask.push(p);
    }
  }
  if r.cached_only {
    let _ = tx.send(AiEvent::Done { missing: ask });
    return Ok(events_response(rx));
  }

  let wanted = ask.len() + reword.len();
  // Split before answering: a passage vidyut cannot read is a plain 400.
  let mut chunks: Vec<(usize, Vec<String>)> = Vec::new();
  for &p in &ask {
    chunks.push((p, passage_chunks(&texts[p])?));
  }
  if wanted > 0 {
    if !gateway.configured() {
      return Err(AiError::NotConfigured.into());
    }
    ai::check_rate_limit(&auth, wanted * r.effort.weight())?;
  }
  let job = Job {
    ledger: Ledger::of(&auth),
    state,
    gateway,
    shelf,
    model,
    lang: r.lang,
    effort: r.effort,
    force: r.force,
    texts,
    before: tail(&r.before),
    tx,
  };
  tokio::spawn(async move {
    let (read, reworded) = tokio::join!(job.read(chunks), job.reword(reword));
    job.end([read, reworded].concat()).await;
  });
  Ok(events_response(rx))
}

struct Job {
  state: AppState,
  /// Who the model calls go out as.
  gateway: GatewayAuth,
  /// Its model calls, for `ai_usage`.
  ledger: Ledger,
  shelf: Shelf,
  model: String,
  lang: GlossLang,
  effort: Effort,
  /// Clear other-language cached copies at this effort when a re-read succeeds.
  force: bool,
  texts: Vec<String>,
  before: Vec<String>,
  tx: Events,
}

/// A passage being read.
struct Open {
  passage: usize,
  chunks: Vec<Place>,
  read: Vec<Option<AiChunk>>,
  anvaya: Vec<(String, bool)>,
  sent: bool,
  whole: bool,
}

impl Open {
  fn reading(&self) -> AiPassage {
    let mut anvaya = self.anvaya.clone();
    let mut words = self.read.iter().flatten().flat_map(|c| &c.words);
    // The order of a single word goes without saying.
    if let (true, Some(only), None) = (anvaya.is_empty(), words.next(), words.next()) {
      anvaya.push((only.word.clone(), false));
    }
    AiPassage {
      anvaya: align_anvaya(anvaya, &self.read),
      chunks: self.read.clone(),
    }
  }
}

impl Job {
  /// The passages' text for the prompt.
  fn input(&self, passages: impl Iterator<Item = usize>) -> String {
    let texts: Vec<(usize, &str)> = passages.map(|p| (p, self.texts[p].as_str())).collect();
    reading::text_input(&self.before, &texts)
  }

  /// Puts a question about some of the passages to the model.
  async fn lines(
    &self,
    kind: &'static str,
    passages: usize,
    prompt: &str,
    input: &str,
  ) -> Result<ai::Lines, AiError> {
    let question = ai::Question {
      kind,
      model: &self.model,
      effort: self.effort,
      passages,
      prompt,
      input,
    };
    ai::lines(&self.gateway, &self.ledger, question).await
  }

  /// Ends the stream. What the model calls used is written down first: on Vercel nothing runs
  /// after the response is through.
  async fn end(&self, missing: Vec<usize>) {
    self.ledger.settle(&self.state.db, &self.gateway).await;
    let _ = self.tx.send(AiEvent::Done { missing });
  }

  async fn keep(&self, passage: usize, reading: &AiPassage) {
    let key = read_key(&self.model, self.lang, self.effort, &self.texts[passage]);
    ai::store(
      &self.state.db,
      &self.shelf,
      &key,
      "cheda",
      &self.model,
      reading,
    )
    .await;
    if self.force {
      let stale = GlossLang::ALL
        .into_iter()
        .filter(|&l| l != self.lang)
        .map(|l| read_key(&self.model, l, self.effort, &self.texts[passage]))
        .collect();
      ai::forget(&self.state.db, &self.shelf, stale).await;
    }
  }

  /// Sends a passage that is through, and keeps it when nothing is missing.
  async fn finish(&self, open: &mut Open) {
    if std::mem::replace(&mut open.sent, true) {
      return;
    }
    let reading = open.reading();
    open.whole = reading.complete();
    if open.whole {
      self.keep(open.passage, &reading).await;
    }
    let _ = self.tx.send(AiEvent::Passage {
      passage: open.passage,
      reading,
      whole: open.whole,
    });
  }

  /// Reads passages afresh. Returns those not read whole.
  async fn read(&self, passages: Vec<(usize, Vec<String>)>) -> Vec<usize> {
    if passages.is_empty() {
      return vec![];
    }
    let mut open: Vec<Open> = passages
      .iter()
      .map(|(passage, chunks)| Open {
        passage: *passage,
        read: vec![None; chunks.len()],
        chunks: places(chunks).collect(),
        anvaya: vec![],
        sent: false,
        whole: false,
      })
      .collect();
    if let Err(e) = self.read_into(&passages, &mut open).await {
      report(&self.tx, e);
    }
    for o in &mut open {
      if o.read.iter().any(Option::is_some) {
        self.finish(o).await;
      }
    }
    open
      .iter()
      .filter(|o| !o.whole)
      .map(|o| o.passage)
      .collect()
  }

  async fn read_into(
    &self,
    passages: &[(usize, Vec<String>)],
    open: &mut [Open],
  ) -> Result<(), AiError> {
    let failed = |e: ApiError| AiError::Upstream(e.1);
    let readings = read_chunks(&self.state, passages.iter().map(|(_, c)| c.as_slice()))
      .await
      .map_err(failed)?;
    let mut input = self.input(open.iter().map(|o| o.passage));
    input.push_str("\nCANDIDATES\n");
    for o in open.iter() {
      for (i, c) in o.chunks.iter().enumerate() {
        reading::describe_chunk(&mut input, o.passage, i, &to_deva(&c.0), &readings[c]);
      }
    }
    let prompt = reading::read_prompt(self.lang);
    let mut lines = self.lines("cheda", open.len(), &prompt, &input).await?;
    while let Some(line) = lines.next().await {
      let line = line?;
      if self.tx.is_closed() {
        // The reader left.
        return Ok(());
      }
      match reading::read_line(&line) {
        Some(Line::Chunk {
          passage,
          chunk,
          reading,
          words,
        }) => {
          let Some(o) = open.iter_mut().find(|o| o.passage == passage) else {
            continue;
          };
          let Some(place) = o.chunks.get(chunk) else {
            continue;
          };
          let own: Vec<String> = words.iter().filter_map(|w| w.word.clone()).collect();
          let known = self.known(&own).await.map_err(failed)?;
          let make = |w: &str| {
            let form = sandhi::pada_final(&to_slp1(w).ok()?);
            (!sandhi::word_key(&form).is_empty()).then(|| Part::new(&form, &|k| known.contains(k)))
          };
          let text = to_deva(&place.0);
          if let Some(c) = reading::resolve(&text, &readings[place], reading, words, make) {
            o.read[chunk] = Some(c.clone());
            let _ = self.tx.send(AiEvent::Chunk {
              passage,
              index: chunk,
              chunk: c,
            });
          }
        }
        Some(Line::Anvaya { passage, words }) => {
          if let Some(o) = open.iter_mut().find(|o| o.passage == passage) {
            o.anvaya = words;
            self.finish(o).await;
          }
        }
        None => {}
      }
    }
    Ok(())
  }

  /// Which of the model's own words the dictionaries have.
  async fn known(&self, words: &[String]) -> Result<HashSet<String>, ApiError> {
    let keys = words
      .iter()
      .filter_map(|w| to_slp1(w).ok())
      .map(|w| sandhi::word_key(&sandhi::pada_final(&w)))
      .collect();
    known_keys(&self.state, keys).await
  }

  /// Passages read before in another language: the same reading, with new meanings.
  async fn reword(&self, mut passages: Vec<(usize, AiPassage)>) -> Vec<usize> {
    if passages.is_empty() {
      return vec![];
    }
    let mut done: HashSet<(usize, usize)> = HashSet::new();
    if let Err(e) = self.reword_into(&mut passages, &mut done).await {
      report(&self.tx, e);
    }
    let mut missing = Vec::new();
    for (p, reading) in passages {
      let whole = (0..reading.chunks.len()).all(|c| done.contains(&(p, c)));
      if whole {
        self.keep(p, &reading).await;
      } else {
        missing.push(p);
      }
      let _ = self.tx.send(AiEvent::Passage {
        passage: p,
        reading,
        whole,
      });
    }
    missing
  }

  async fn reword_into(
    &self,
    passages: &mut [(usize, AiPassage)],
    done: &mut HashSet<(usize, usize)>,
  ) -> Result<(), AiError> {
    let mut input = self.input(passages.iter().map(|(p, _)| *p));
    input.push_str("\nWORDS\n");
    for (p, reading) in passages.iter() {
      for (i, c) in reading.chunks.iter().enumerate() {
        if let Some(c) = c {
          reading::describe_read(&mut input, *p, i, c);
        }
      }
    }
    // The split and the prose order hold in any language; the meanings are to come.
    for (_, reading) in passages.iter_mut() {
      for w in reading.chunks.iter_mut().flatten().flat_map(words_of) {
        w.gloss.clear();
      }
    }
    let prompt = reading::gloss_prompt(self.lang);
    let mut lines = self
      .lines("reword", passages.len(), &prompt, &input)
      .await?;
    while let Some(line) = lines.next().await {
      let line = line?;
      if self.tx.is_closed() {
        return Ok(());
      }
      let Some((p, c, glosses)) = reading::read_gloss_line(&line) else {
        continue;
      };
      let Some(Some(chunk)) = passages
        .iter_mut()
        .find(|(x, _)| *x == p)
        .and_then(|(_, r)| r.chunks.get_mut(c))
      else {
        continue;
      };
      if glosses.len() != chunk.words.len() {
        continue;
      }
      for (w, gloss) in chunk.words.iter_mut().zip(glosses) {
        w.gloss = gloss;
      }
      done.insert((p, c));
      let _ = self.tx.send(AiEvent::Chunk {
        passage: p,
        index: c,
        chunk: chunk.clone(),
      });
    }
    Ok(())
  }
}

fn words_of(chunk: &mut AiChunk) -> &mut [AiWord] {
  &mut chunk.words
}

// ---- translation ----------------------------------------------------------------------------

#[derive(Deserialize, ToSchema)]
pub struct AiTranslateRequest {
  /// The passages as sent to `/api/vidyut/cheda`, up to 12.
  passages: Vec<String>,
  #[serde(default)]
  before: Vec<String>,
  #[serde(default)]
  lang: GlossLang,
  /// How long the model thinks. Each effort has its own translations.
  #[serde(default)]
  effort: Effort,
  /// Which model translates. Each has its own translations; none named: the server's default.
  #[serde(default)]
  model: Option<AiModel>,
}

#[utoipa::path(
    post,
    path = "/api/vidyut/ai/translate",
    operation_id = "vidyut.aiTranslate",
    tag = "vidyut",
    request_body = AiTranslateRequest,
    responses(
        (status = 200, description = "Translations as server-sent events: `translation` per passage, `error`, `done`", body = AiEvent, content_type = "text/event-stream"),
        (status = 400, description = "Bad text", body = super::ErrorBody),
        (status = 401, description = "Not signed in", body = super::ErrorBody),
        (status = 429, description = "Rate limit exceeded", body = super::ErrorBody),
        (status = 503, description = "AI not configured", body = super::ErrorBody),
    )
)]
pub async fn ai_translate(
  State(state): State<AppState>,
  auth: AuthUser,
  gateway: GatewayAuth,
  Json(r): Json<AiTranslateRequest>,
) -> Result<Response, ApiError> {
  check_passages(&r.passages, MAX_PASSAGES)?;
  let model = ai::model_for(r.model);
  let shelf = Shelf::of(&auth);
  let texts = tidy(&r.passages);
  let keys: Vec<String> = texts
    .iter()
    .map(|t| translation_key(&model, r.lang, r.effort, t))
    .collect();
  let cached: HashMap<String, String> = ai::cached(&state.db, &shelf, keys.clone()).await;
  let (tx, rx) = unbounded_channel();
  let mut ask: Vec<usize> = Vec::new();
  for (p, key) in keys.iter().enumerate() {
    match cached.get(key).cloned() {
      Some(text) => {
        let _ = tx.send(AiEvent::Translation { passage: p, text });
      }
      None => ask.push(p),
    }
  }
  if ask.is_empty() {
    let _ = tx.send(AiEvent::Done { missing: vec![] });
    return Ok(events_response(rx));
  }
  if !gateway.configured() {
    return Err(AiError::NotConfigured.into());
  }
  ai::check_rate_limit(&auth, ask.len() * r.effort.weight())?;
  let job = Job {
    ledger: Ledger::of(&auth),
    state,
    gateway,
    shelf,
    model,
    lang: r.lang,
    effort: r.effort,
    force: false,
    texts,
    before: tail(&r.before),
    tx,
  };
  tokio::spawn(async move {
    let missing = job.translate(ask, &keys).await;
    job.end(missing).await;
  });
  Ok(events_response(rx))
}

impl Job {
  async fn translate(&self, mut ask: Vec<usize>, keys: &[String]) -> Vec<usize> {
    if let Err(e) = self.translate_into(&mut ask, keys).await {
      report(&self.tx, e);
    }
    ask
  }

  /// Takes each passage off `ask` as it is translated.
  async fn translate_into(&self, ask: &mut Vec<usize>, keys: &[String]) -> Result<(), AiError> {
    let input = self.input(ask.iter().copied());
    let prompt = reading::translation_prompt(self.lang);
    let mut lines = self.lines("translate", ask.len(), &prompt, &input).await?;
    while let Some(line) = lines.next().await {
      let line = line?;
      if self.tx.is_closed() {
        return Ok(());
      }
      let Some((p, text)) = reading::read_translation_line(&line) else {
        continue;
      };
      let Some(at) = ask.iter().position(|&x| x == p) else {
        continue;
      };
      ask.remove(at);
      ai::store(
        &self.state.db,
        &self.shelf,
        &keys[p],
        "translate",
        &self.model,
        &text,
      )
      .await;
      let _ = self.tx.send(AiEvent::Translation { passage: p, text });
    }
    Ok(())
  }
}

// ---- outline --------------------------------------------------------------------------------

#[derive(Deserialize, ToSchema)]
pub struct AiOutlineRequest {
  /// Passages the AI has read, as sent to `/api/vidyut/ai/cheda`, up to 12 (60 with `cached_only`).
  passages: Vec<String>,
  /// Language they were read in: the outline is of that reading's words.
  #[serde(default)]
  lang: GlossLang,
  /// How long the model thinks: also the effort they were read with. Each has its own outlines.
  #[serde(default)]
  effort: Effort,
  /// Which model lays them out: also the one that read them. Each has its own outlines.
  #[serde(default)]
  model: Option<AiModel>,
  /// Only outlines made before: no model call.
  #[serde(default)]
  cached_only: bool,
}

/// A passage to lay out: its number in the request, the AI's reading of it and that reading's words,
/// its key in the cache.
struct ToOutline {
  passage: usize,
  reading: AiPassage,
  words: Words,
  key: String,
}

#[utoipa::path(
    post,
    path = "/api/vidyut/ai/outline",
    operation_id = "vidyut.aiOutline",
    tag = "vidyut",
    request_body = AiOutlineRequest,
    responses(
        (status = 200, description = "Outlines as server-sent events: `outline` per passage, growing until `done`; `error`; `done` (`missing`: also passages the AI has not read)", body = AiEvent, content_type = "text/event-stream"),
        (status = 400, description = "Bad text", body = super::ErrorBody),
        (status = 401, description = "Not signed in", body = super::ErrorBody),
        (status = 429, description = "Rate limit exceeded", body = super::ErrorBody),
        (status = 503, description = "AI not configured", body = super::ErrorBody),
    )
)]
pub async fn ai_outline(
  State(state): State<AppState>,
  auth: AuthUser,
  gateway: GatewayAuth,
  Json(r): Json<AiOutlineRequest>,
) -> Result<Response, ApiError> {
  let most = if r.cached_only {
    MAX_CACHED
  } else {
    MAX_PASSAGES
  };
  check_passages(&r.passages, most)?;
  let model = ai::model_for(r.model);
  let shelf = Shelf::of(&auth);
  let texts = tidy(&r.passages);
  let reading_keys: Vec<String> = texts
    .iter()
    .map(|t| read_key(&model, r.lang, r.effort, t))
    .collect();
  let readings: HashMap<String, AiPassage> =
    ai::cached(&state.db, &shelf, reading_keys.clone()).await;
  let mut missing: Vec<usize> = Vec::new();
  let mut read: Vec<ToOutline> = Vec::new();
  for (passage, k) in reading_keys.iter().enumerate() {
    match readings.get(k).cloned() {
      Some(reading) => {
        let words = Words::of(&reading);
        read.push(ToOutline {
          key: outline_key(&model, r.effort, &texts[passage], &words),
          passage,
          reading,
          words,
        });
      }
      None => missing.push(passage),
    }
  }

  let keys = read.iter().map(|o| o.key.clone()).collect();
  let cached: HashMap<String, AiOutline> = ai::cached(&state.db, &shelf, keys).await;
  let (tx, rx) = unbounded_channel();
  let mut ask: Vec<ToOutline> = Vec::new();
  for o in read {
    match cached.get(&o.key).cloned() {
      Some(outline) => {
        let _ = tx.send(AiEvent::Outline {
          passage: o.passage,
          outline,
          done: true,
        });
      }
      None => ask.push(o),
    }
  }
  if r.cached_only || ask.is_empty() {
    missing.extend(ask.iter().map(|o| o.passage));
    let _ = tx.send(AiEvent::Done { missing });
    return Ok(events_response(rx));
  }
  if !gateway.configured() {
    return Err(AiError::NotConfigured.into());
  }
  ai::check_rate_limit(&auth, ask.len() * r.effort.weight())?;
  let job = Job {
    ledger: Ledger::of(&auth),
    state,
    gateway,
    shelf,
    model,
    lang: r.lang,
    effort: r.effort,
    force: false,
    texts,
    before: vec![],
    tx,
  };
  tokio::spawn(async move {
    missing.extend(job.outline(ask).await);
    job.end(missing).await;
  });
  Ok(events_response(rx))
}

impl Job {
  /// Lays the passages out. Returns those that did not come out whole.
  async fn outline(&self, mut ask: Vec<ToOutline>) -> Vec<usize> {
    if let Err(e) = self.outline_into(&mut ask).await {
      report(&self.tx, e);
    }
    ask.iter().map(|o| o.passage).collect()
  }

  /// Takes each passage off `ask` as it is laid out.
  async fn outline_into(&self, ask: &mut Vec<ToOutline>) -> Result<(), AiError> {
    let failed = |e: ApiError| AiError::Upstream(e.1);
    let mut chunks: Vec<Vec<String>> = Vec::new();
    for o in ask.iter() {
      let c = passage_chunks(&self.texts[o.passage]).map_err(|e| AiError::Upstream(e.0))?;
      chunks.push(c);
    }
    // Written words vidyut cannot read as known ones: where a misprint would be.
    let splits = read_chunks(&self.state, chunks.iter().map(Vec::as_slice))
      .await
      .map_err(failed)?;
    let mut input = self.input(ask.iter().map(|o| o.passage));
    input.push_str("\nWORDS\n");
    let mut drafts: HashMap<usize, Draft> = HashMap::new();
    for (o, chunks) in ask.iter().zip(&chunks) {
      let odd: Vec<String> = places(chunks)
        .enumerate()
        .filter_map(|(i, p)| {
          let written = to_deva(&p.0);
          if let Some(words) = read_otherwise(&o.reading, i) {
            return Some(format!("{written} (read as {words})"));
          }
          let known = |r: &Reading| r.parts.iter().all(|x| x.known);
          (!splits[&p].first().is_some_and(known)).then_some(written)
        })
        .collect();
      outline::describe(&mut input, o.passage, &o.words, &odd);
      let written = chunks.iter().map(|c| to_deva(c)).collect();
      drafts.insert(o.passage, Draft::new(o.words.clone(), written));
    }

    let mut lines = self
      .lines("outline", ask.len(), outline::PROMPT, &input)
      .await?;
    let mut open: Option<usize> = None;
    while let Some(line) = lines.next().await {
      let line = line?;
      if self.tx.is_closed() {
        return Ok(());
      }
      if let Some(p) = read_heading(&line) {
        if let Some(before) = std::mem::replace(&mut open, p) {
          self.finish_outline(before, &mut drafts, ask).await;
        }
      } else if let Some(p) = open
        && let Some(draft) = drafts.get_mut(&p)
        && draft.read(&line)
      {
        let _ = self.tx.send(AiEvent::Outline {
          passage: p,
          outline: draft.outline.clone(),
          done: false,
        });
      }
    }
    if let Some(last) = open {
      self.finish_outline(last, &mut drafts, ask).await;
    }
    Ok(())
  }

  /// Keeps and sends an outline that is through, unless too much of the passage is missing.
  async fn finish_outline(
    &self,
    passage: usize,
    drafts: &mut HashMap<usize, Draft>,
    ask: &mut Vec<ToOutline>,
  ) {
    let Some(draft) = drafts.remove(&passage).filter(Draft::usable) else {
      return;
    };
    let Some(at) = ask.iter().position(|o| o.passage == passage) else {
      return;
    };
    let o = ask.remove(at);
    ai::store(
      &self.state.db,
      &self.shelf,
      &o.key,
      "outline",
      &self.model,
      &draft.outline,
    )
    .await;
    let _ = self.tx.send(AiEvent::Outline {
      passage,
      outline: draft.outline,
      done: true,
    });
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn passages_are_tidied() {
    let p = [" धर्मक्षेत्रे\nकुरुक्षेत्रे ।".to_string()];
    assert_eq!(tidy(&p), ["धर्मक्षेत्रे कुरुक्षेत्रे ।"]);
    assert!(check_passages(&p, 1).is_ok());
    assert!(check_passages(&[], 1).is_err());
    assert!(check_passages(&["अ".repeat(MAX_PASSAGE_CHARS + 1)], 1).is_err());
    assert!(passage_chunks(&"च ".repeat(MAX_PASSAGE_WORDS)).is_ok());
    assert!(passage_chunks(&"च ".repeat(MAX_PASSAGE_WORDS + 1)).is_err());
  }

  #[test]
  fn requests_name_an_effort_or_get_the_default() {
    let effort = |body: &str| {
      let r: Result<AiChedaRequest, _> = serde_json::from_str(body);
      r.map(|r| r.effort).ok()
    };
    assert_eq!(effort(r#"{"passages":[]}"#), Some(Effort::Low));
    for (name, is) in [
      ("minimal", Effort::Minimal),
      ("low", Effort::Low),
      ("medium", Effort::Medium),
      ("high", Effort::High),
    ] {
      let body = format!(r#"{{"passages":[],"effort":"{name}"}}"#);
      assert_eq!(effort(&body), Some(is));
      let r: AiTranslateRequest = serde_json::from_str(&body).unwrap();
      assert_eq!(r.effort, is);
      let r: AiOutlineRequest = serde_json::from_str(&body).unwrap();
      assert_eq!(r.effort, is);
    }
    assert_eq!(effort(r#"{"passages":[],"effort":"max"}"#), None);
  }

  #[test]
  fn requests_may_name_a_model() {
    let model = |body: &str| {
      let r: AiChedaRequest = serde_json::from_str(body).unwrap();
      let t: AiTranslateRequest = serde_json::from_str(body).unwrap();
      let o: AiOutlineRequest = serde_json::from_str(body).unwrap();
      assert!(r.model == t.model && t.model == o.model);
      r.model
    };
    assert_eq!(model(r#"{"passages":[]}"#), None);
    for m in AiModel::ALL {
      let body = format!(r#"{{"passages":[],"model":"{}"}}"#, m.id());
      assert_eq!(model(&body), Some(m));
    }
    let retired = r#"{"passages":[],"model":"gpt-6-luna"}"#;
    assert!(serde_json::from_str::<AiChedaRequest>(retired).is_err());
  }

  #[test]
  fn only_admins_read_again() {
    let status = |body: &str, admin| {
      let r: AiChedaRequest = serde_json::from_str(body).unwrap();
      r.check_force(admin).err().map(|e| e.0)
    };
    let (force, both) = (
      r#"{"passages":[],"force":true}"#,
      r#"{"passages":[],"force":true,"cached_only":true}"#,
    );
    assert_eq!(status(force, true), None);
    assert_eq!(status(force, false), Some(StatusCode::FORBIDDEN));
    assert_eq!(status(both, false), Some(StatusCode::FORBIDDEN));
    assert_eq!(status(both, true), Some(StatusCode::BAD_REQUEST));
    for body in [
      r#"{"passages":[]}"#,
      r#"{"passages":[],"cached_only":true}"#,
    ] {
      assert_eq!(status(body, false), None);
    }
  }

  #[test]
  fn whole_is_every_word_and_their_order() {
    let chunk = |words: &[&str]| {
      let word = |w: &&str| AiWord {
        word: w.to_string(),
        analysis_key: None,
        gloss: "x".into(),
      };
      Some(AiChunk {
        chunk: words.concat(),
        words: words.iter().map(word).collect(),
        parts: None,
      })
    };
    let open = |read, anvaya: &[&str]| Open {
      passage: 0,
      chunks: vec![],
      read,
      anvaya: anvaya.iter().map(|w| (w.to_string(), false)).collect(),
      sent: false,
      whole: false,
    };
    let two = || vec![chunk(&["रामः"]), chunk(&["गच्छति"])];
    assert!(open(two(), &["रामः", "गच्छति"]).reading().complete());
    assert!(!open(two(), &[]).reading().complete());
    assert!(
      !open(vec![chunk(&["रामः"]), None], &["रामः"])
        .reading()
        .complete()
    );
    // One word has one order.
    let one = open(vec![chunk(&["अथ"])], &[]).reading();
    assert!(one.complete());
    assert_eq!(one.anvaya[0].at, Some([0, 0]));
    assert!(!open(vec![chunk(&["तथा", "एव"])], &[]).reading().complete());
  }

  #[test]
  fn context_is_the_nearest_text() {
    let before: Vec<String> = ["क", "ख", "ग"].map(|c| c.repeat(900)).into();
    let kept = tail(&before);
    assert_eq!(kept, before[1..]);
    assert!(tail(&[]).is_empty());
  }

  #[test]
  fn verses_have_a_meter_and_prose_has_none() {
    let verse = "धर्मक्षेत्रे कुरुक्षेत्रे समवेता युयुत्सवः।\nमामकाः पाण्डवाश्चैव किमकुर्वत सञ्जय॥";
    assert!(meter(verse).is_some());
    for prose in [
      "रामो वनं गच्छति",
      "अथ शब्दानुशासनम्।",
      "देवदत्तः ग्रामम् अगच्छत्। तत्र सः मित्रम् अपश्यत्।",
    ] {
      let m = meter(prose);
      assert!(m.is_none(), "{prose}: {}", m.unwrap().name);
    }
  }
}
