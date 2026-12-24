//! `/api/vidyut/*`: the web face of [`crate::vidyut`] (Ambuda's vidyut grammar tools).
//!
//! Handlers only parse the request, call the core, and join in what the site knows: the
//! Dhātupāṭha root's page on this site, and which sandhi split parts are dictionary words.
//! Pure computation, no auth (public like the rest of the read API), except the AI readings
//! ([`ai_openapi_router`], `/api/vidyut/ai/*`): paid model calls, for signed-in users.

use super::{ApiError, ApiResult, stmt};
use crate::ai::{self, AiCheda, AiError, AiPick};
use crate::auth::AuthUser;
use crate::entities::dhatus;
use crate::state::AppState;
use crate::translit::{deva_key, nasal_spellings};
use crate::vidyut::chandas::{self, MeterInfo, Scansion};
use crate::vidyut::kosha;
use crate::vidyut::prakriya::{
  self, Conjugation, Declension, Derivation, DhatuArgs, KrtGroup, LingaId, PrayogaId, RootInfo,
  SamasaKind, SamasaPada, SamasaResult, StemArgs, TaddhitaForm, WordSpec,
};
use crate::vidyut::sandhi::{self, Akshara, Part, Reading, SandhiRule};
use crate::vidyut::to_deva;
use crate::vidyut::{InputError, Result as VResult};
use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use sea_orm::{ColumnTrait, EntityTrait, FromQueryResult, QueryFilter};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use utoipa::ToSchema;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

pub fn openapi_router() -> OpenApiRouter<AppState> {
  OpenApiRouter::new()
    .routes(routes!(roots))
    .routes(routes!(root))
    .routes(routes!(site_root_match))
    .routes(routes!(tinanta))
    .routes(routes!(krdanta))
    .routes(routes!(subanta))
    .routes(routes!(stryanta))
    .routes(routes!(taddhita))
    .routes(routes!(samasa))
    .routes(routes!(derive))
    .routes(routes!(chandas_identify))
    .routes(routes!(meters))
    .routes(routes!(sandhi_join))
    .routes(routes!(sandhi_split))
    .routes(routes!(sandhi_split_at))
    .routes(routes!(pada))
    .routes(routes!(sandhi_rules))
}

/// The AI readings. [`crate::app::router`] serves them behind [`crate::auth::require_user`].
pub fn ai_openapi_router() -> OpenApiRouter<AppState> {
  OpenApiRouter::new()
    .routes(routes!(ai_cheda))
    .routes(routes!(ai_meter))
    .routes(routes!(ai_join))
}

impl From<InputError> for ApiError {
  fn from(e: InputError) -> Self {
    ApiError::bad_request(e.0)
  }
}

fn ok<T>(r: VResult<T>) -> ApiResult<T> {
  Ok(Json(r?))
}

/// Longest text accepted (a few verses).
const MAX_TEXT: usize = 2_000;

fn check_len(s: &str) -> Result<(), ApiError> {
  if s.chars().count() > MAX_TEXT {
    return Err(ApiError::bad_request("Text is too long"));
  }
  Ok(())
}

// ---- prakriyā -------------------------------------------------------------------------------

#[derive(Deserialize)]
pub struct RootsParams {
  q: Option<String>,
  gana: Option<u8>,
}

#[utoipa::path(
    get,
    path = "/api/vidyut/dhatus",
    operation_id = "vidyut.dhatus",
    tag = "vidyut",
    params(
        ("q" = Option<String>, Query, description = "Root in Devanagari (भू, एधँ), a meaning word, or a code (1.1, 01.0001)"),
        ("gana" = Option<u8>, Query, description = "Only this gaṇa (1-10)"),
    ),
    responses(
        (status = 200, description = "Matching roots of vidyut's Dhātupāṭha (max 60)", body = Vec<RootInfo>),
        (status = 400, description = "Not Devanagari", body = super::ErrorBody),
    )
)]
pub async fn roots(Query(p): Query<RootsParams>) -> ApiResult<Vec<RootInfo>> {
  ok(prakriya::search_roots(
    p.q.as_deref().unwrap_or(""),
    p.gana,
    60,
  ))
}

#[derive(Serialize, ToSchema)]
pub struct RootDetail {
  root: RootInfo,
  /// This root's page on the site (`/dhatu/{id}`), when the site's Dhātupāṭha has it.
  dhatu_id: Option<i32>,
}

#[utoipa::path(
    get,
    path = "/api/vidyut/dhatus/{code}",
    operation_id = "vidyut.dhatu",
    tag = "vidyut",
    params(("code" = String, Path, description = "Dhātupāṭha code (01.0001 or 1.1)")),
    responses(
        (status = 200, description = "One root", body = RootDetail),
        (status = 404, description = "Unknown code", body = super::ErrorBody),
    )
)]
pub async fn root(
  State(state): State<AppState>,
  Path(code): Path<String>,
) -> ApiResult<RootDetail> {
  let root = prakriya::root(&code).ok_or_else(|| ApiError::not_found("Unknown Dhātupāṭha code"))?;
  // The site's Dhātupāṭha uses the same codes.
  let dhatu_id = dhatus::Entity::find()
    .filter(dhatus::Column::Number.eq(&root.code))
    .one(&state.db)
    .await?
    .map(|d| d.id);
  Ok(Json(RootDetail { root, dhatu_id }))
}

#[utoipa::path(
    get,
    path = "/api/vidyut/dhatus/site/{id}",
    operation_id = "vidyut.siteDhatu",
    tag = "vidyut",
    params(("id" = i32, Path, description = "Root id of the site's Dhātupāṭha (`/dhatu/{id}`)")),
    responses(
        (status = 200, description = "The same root in vidyut's Dhātupāṭha", body = RootInfo),
        (status = 404, description = "No such root, or vidyut has no matching root", body = super::ErrorBody),
    )
)]
pub async fn site_root_match(
  State(state): State<AppState>,
  Path(id): Path<i32>,
) -> ApiResult<RootInfo> {
  let d = dhatus::Entity::find_by_id(id)
    .one(&state.db)
    .await?
    .ok_or_else(|| ApiError::not_found("Dhātu not found"))?;
  // The site's gaṇasūtras are the only rows vidyut does not have.
  prakriya::root(&d.number)
    .map(Json)
    .ok_or_else(|| ApiError::not_found("vidyut has no matching root"))
}

#[derive(Deserialize, ToSchema)]
pub struct TinantaRequest {
  dhatu: DhatuArgs,
  prayoga: PrayogaId,
}

#[utoipa::path(
    post,
    path = "/api/vidyut/tinanta",
    operation_id = "vidyut.tinanta",
    tag = "vidyut",
    request_body = TinantaRequest,
    responses(
        (status = 200, description = "Every lakāra of the root in this prayoga, per pada", body = Conjugation),
        (status = 400, description = "Bad root / upasarga, or no forms", body = super::ErrorBody),
    )
)]
pub async fn tinanta(Json(r): Json<TinantaRequest>) -> ApiResult<Conjugation> {
  ok(prakriya::conjugate(&r.dhatu, r.prayoga))
}

#[derive(Deserialize, ToSchema)]
pub struct KrdantaRequest {
  dhatu: DhatuArgs,
}

#[utoipa::path(
    post,
    path = "/api/vidyut/krdanta",
    operation_id = "vidyut.krdanta",
    tag = "vidyut",
    request_body = KrdantaRequest,
    responses(
        (status = 200, description = "Kṛdanta stems of the root, grouped", body = Vec<KrtGroup>),
        (status = 400, description = "Bad root / upasarga", body = super::ErrorBody),
    )
)]
pub async fn krdanta(Json(r): Json<KrdantaRequest>) -> ApiResult<Vec<KrtGroup>> {
  ok(prakriya::krdantas(&r.dhatu))
}

#[derive(Deserialize, ToSchema)]
pub struct SubantaRequest {
  stem: StemArgs,
  linga: LingaId,
}

/// `-at` stems (`भगवत्`, `गच्छत्`, …) consult the kosha to tell participles from `matup`
/// stems; decompress it off the async workers on the first such request.
async fn ensure_kosha_for_stem(stem: &StemArgs) -> Result<(), ApiError> {
  if let StemArgs::Basic { stem } = stem
    && stem.trim().ends_with("त्")
  {
    kosha_ready().await?;
  }
  Ok(())
}

#[utoipa::path(
    post,
    path = "/api/vidyut/subanta",
    operation_id = "vidyut.subanta",
    tag = "vidyut",
    request_body = SubantaRequest,
    responses(
        (status = 200, description = "Declension table", body = Declension),
        (status = 400, description = "Bad stem", body = super::ErrorBody),
    )
)]
pub async fn subanta(Json(r): Json<SubantaRequest>) -> ApiResult<Declension> {
  ensure_kosha_for_stem(&r.stem).await?;
  ok(prakriya::decline(&r.stem, r.linga))
}

#[derive(Deserialize, ToSchema)]
pub struct StemRequest {
  stem: StemArgs,
}

#[utoipa::path(
    post,
    path = "/api/vidyut/stryanta",
    operation_id = "vidyut.stryanta",
    tag = "vidyut",
    request_body = StemRequest,
    responses(
        (status = 200, description = "Feminine stems", body = Vec<String>),
        (status = 400, description = "Bad stem", body = super::ErrorBody),
    )
)]
pub async fn stryanta(Json(r): Json<StemRequest>) -> ApiResult<Vec<String>> {
  ensure_kosha_for_stem(&r.stem).await?;
  ok(prakriya::stryantas(&r.stem))
}

#[derive(Deserialize, ToSchema)]
pub struct TaddhitaRequest {
  /// Devanagari stem.
  stem: String,
}

#[utoipa::path(
    post,
    path = "/api/vidyut/taddhita",
    operation_id = "vidyut.taddhita",
    tag = "vidyut",
    request_body = TaddhitaRequest,
    responses(
        (status = 200, description = "Taddhitānta stems (common suffixes first)", body = Vec<TaddhitaForm>),
        (status = 400, description = "Bad stem", body = super::ErrorBody),
    )
)]
pub async fn taddhita(Json(r): Json<TaddhitaRequest>) -> ApiResult<Vec<TaddhitaForm>> {
  ok(prakriya::taddhitas(&r.stem))
}

#[derive(Deserialize, ToSchema)]
pub struct SamasaRequest {
  padas: Vec<SamasaPada>,
  samasa_type: SamasaKind,
}

#[utoipa::path(
    post,
    path = "/api/vidyut/samasa",
    operation_id = "vidyut.samasa",
    tag = "vidyut",
    request_body = SamasaRequest,
    responses(
        (status = 200, description = "Compound stem and its nominative", body = SamasaResult),
        (status = 400, description = "Bad members or no result", body = super::ErrorBody),
    )
)]
pub async fn samasa(Json(r): Json<SamasaRequest>) -> ApiResult<SamasaResult> {
  if r.padas.len() > 6 {
    return Err(ApiError::bad_request("At most six members"));
  }
  ok(prakriya::compound(&r.padas, r.samasa_type))
}

#[utoipa::path(
    post,
    path = "/api/vidyut/derive",
    operation_id = "vidyut.derive",
    tag = "vidyut",
    request_body = WordSpec,
    responses(
        (status = 200, description = "Step-by-step derivations (one per result)", body = Vec<Derivation>),
        (status = 400, description = "Bad arguments", body = super::ErrorBody),
    )
)]
pub async fn derive(Json(spec): Json<WordSpec>) -> ApiResult<Vec<Derivation>> {
  match &spec {
    WordSpec::Vakya { words }
      if words.len() > 12 || words.iter().any(|w| w.chars().count() > 60) =>
    {
      return Err(ApiError::bad_request("Too many words"));
    }
    WordSpec::Subanta { stem, .. } | WordSpec::Stryanta { stem } => {
      ensure_kosha_for_stem(stem).await?;
    }
    _ => {}
  }
  ok(prakriya::derive(&spec))
}

// ---- chandas --------------------------------------------------------------------------------

#[derive(Deserialize, ToSchema)]
pub struct TextRequest {
  /// Devanagari text.
  pub text: String,
}

#[utoipa::path(
    post,
    path = "/api/vidyut/chandas",
    operation_id = "vidyut.chandas",
    tag = "vidyut",
    request_body = TextRequest,
    responses(
        (status = 200, description = "Scansion and meter", body = Scansion),
        (status = 400, description = "Empty / not Devanagari / too long", body = super::ErrorBody),
    )
)]
pub async fn chandas_identify(Json(r): Json<TextRequest>) -> ApiResult<Scansion> {
  check_len(&r.text)?;
  ok(chandas::identify(&r.text))
}

#[utoipa::path(
    get,
    path = "/api/vidyut/meters",
    operation_id = "vidyut.meters",
    tag = "vidyut",
    responses((status = 200, description = "Meter catalogue", body = Vec<MeterInfo>))
)]
pub async fn meters() -> Json<Vec<MeterInfo>> {
  Json(chandas::meters())
}

// ---- sandhi ---------------------------------------------------------------------------------

#[derive(Deserialize, ToSchema)]
pub struct JoinRequest {
  /// Devanagari words, in order.
  words: Vec<String>,
}

#[utoipa::path(
    post,
    path = "/api/vidyut/sandhi/join",
    operation_id = "vidyut.sandhiJoin",
    tag = "vidyut",
    request_body = JoinRequest,
    responses(
        (status = 200, description = "The joined phrase (variants when sandhi is optional)", body = Vec<String>),
        (status = 400, description = "Fewer than two words / not Devanagari", body = super::ErrorBody),
    )
)]
pub async fn sandhi_join(Json(r): Json<JoinRequest>) -> ApiResult<Vec<String>> {
  Ok(Json(join(&r)?))
}

fn join(r: &JoinRequest) -> Result<Vec<String>, ApiError> {
  if r.words.len() > 12 || r.words.iter().any(|w| w.chars().count() > 60) {
    return Err(ApiError::bad_request("Too many words"));
  }
  Ok(prakriya::join_words(&r.words)?)
}

#[derive(Serialize, ToSchema)]
pub struct Split {
  left: String,
  right: String,
  /// The part is a word: in the dictionaries or generated by the grammar.
  left_known: bool,
  right_known: bool,
}

#[derive(Serialize, ToSchema)]
pub struct ChunkSplit {
  pub chunk: String,
  /// The chunk as akṣaras of varṇas (`at` positions for `/sandhi/split-at`).
  aksharas: Vec<Akshara>,
  /// The best whole readings (all words), best first: dictionary words, then fewest words.
  pub readings: Vec<Reading>,
  /// Two-word candidates: both parts known first, then one, then the rest (each in split order).
  splits: Vec<Split>,
}

#[derive(FromQueryResult)]
struct Known {
  k: String,
}

const KNOWN_SQL: &str = "select k from unnest($1::text[]) as k \
   where exists (select 1 from entry_keys e where e.key_slp1 = k) \
      or exists (select 1 from paradigm_forms f where f.form_slp1 = k)";

/// Each spelling to look up, with the keys it stands for.
fn known_probes(keys: HashSet<String>) -> HashMap<String, Vec<String>> {
  let mut spelled: HashMap<String, Vec<String>> = HashMap::new();
  for k in keys.into_iter().filter(|k| !k.is_empty()) {
    for s in nasal_spellings(&k) {
      spelled.entry(s).or_default().push(k.clone());
    }
  }
  spelled
}

/// Which of these keys (SLP1 letters) are headwords or inflected forms in the dictionaries, with
/// their nasals spelled either way (संचार / सञ्चार, वनं / वनम्).
async fn known_keys(state: &AppState, keys: HashSet<String>) -> Result<HashSet<String>, ApiError> {
  let mut spelled = known_probes(keys);
  if spelled.is_empty() {
    return Ok(HashSet::new());
  }
  let probes: Vec<String> = spelled.keys().cloned().collect();
  Ok(
    Known::find_by_statement(stmt(KNOWN_SQL, vec![probes.into()]))
      .all(&state.db)
      .await?
      .into_iter()
      .filter_map(|r| spelled.remove(&r.k))
      .flatten()
      .collect(),
  )
}

const READINGS: usize = 5;

/// vidyut's kosha + cheda, decompressed on first use (off the async workers).
async fn kosha_ready() -> Result<(), ApiError> {
  tokio::task::spawn_blocking(kosha::load)
    .await
    .map_err(|e| ApiError::internal(format!("kosha: {e}")))
}

async fn split_chunks(state: &AppState, text: &str) -> Result<Vec<ChunkSplit>, ApiError> {
  check_len(text)?;
  let chunks = sandhi::chunks(text)?;
  let lattices: Vec<_> = chunks.iter().map(|c| sandhi::lattice(c)).collect();
  let pairs: Vec<_> = chunks.iter().map(|c| sandhi::two_word(c, 120)).collect();
  let mut keys: HashSet<String> = lattices.iter().flat_map(|l| l.words()).collect();
  keys.extend(
    pairs
      .iter()
      .flatten()
      .flat_map(|s| [deva_key(&s.left), deva_key(&s.right)]),
  );
  let (known, ready) = tokio::join!(known_keys(state, keys), kosha_ready());
  let (known, ()) = (known?, ready?);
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

#[utoipa::path(
    post,
    path = "/api/vidyut/sandhi/split",
    operation_id = "vidyut.sandhiSplit",
    tag = "vidyut",
    request_body = TextRequest,
    responses(
        (status = 200, description = "Per chunk: best whole readings, syllables and two-word candidates", body = Vec<ChunkSplit>),
        (status = 400, description = "Empty / not Devanagari / too long", body = super::ErrorBody),
        (status = 500, description = "Database error", body = super::ErrorBody),
    )
)]
pub async fn sandhi_split(
  State(state): State<AppState>,
  Json(r): Json<TextRequest>,
) -> ApiResult<Vec<ChunkSplit>> {
  Ok(Json(split_chunks(&state, &r.text).await?))
}

#[derive(Deserialize, ToSchema)]
pub struct SplitAtRequest {
  /// One chunk (a word without spaces), Devanagari.
  chunk: String,
  /// Varṇa position from `ChunkSplit.aksharas`: the words meet at this sound.
  at: usize,
}

#[derive(Serialize, ToSchema)]
pub struct PinnedSplit {
  left: Part,
  /// The rest, read as words by the optimizer.
  right: Reading,
}

#[utoipa::path(
    post,
    path = "/api/vidyut/sandhi/split-at",
    operation_id = "vidyut.sandhiSplitAt",
    tag = "vidyut",
    request_body = SplitAtRequest,
    responses(
        (status = 200, description = "Splits with the junction at that sound, dictionary words first", body = Vec<PinnedSplit>),
        (status = 400, description = "Not one Devanagari chunk", body = super::ErrorBody),
        (status = 500, description = "Database error", body = super::ErrorBody),
    )
)]
pub async fn sandhi_split_at(
  State(state): State<AppState>,
  Json(r): Json<SplitAtRequest>,
) -> ApiResult<Vec<PinnedSplit>> {
  check_len(&r.chunk)?;
  let chunks = sandhi::chunks(&r.chunk)?;
  let [chunk] = chunks.as_slice() else {
    return Err(ApiError::bad_request("Give one word (no spaces)"));
  };
  let edges = sandhi::splits_at(chunk, r.at);
  let lattices: Vec<_> = edges
    .iter()
    .map(|(_, rest)| sandhi::lattice(rest))
    .collect();
  let mut keys: HashSet<String> = lattices.iter().flat_map(|l| l.words()).collect();
  keys.extend(edges.iter().map(|(f, _)| sandhi::word_key(f)));
  let (known, ready) = tokio::join!(known_keys(&state, keys), kosha_ready());
  let (known, ()) = (known?, ready?);
  let is_known = |k: &str| known.contains(k);
  let mut out: Vec<PinnedSplit> = edges
    .iter()
    .zip(&lattices)
    .filter_map(|((first, _), lat)| {
      Some(PinnedSplit {
        left: Part::new(first, &is_known),
        right: sandhi::readings(lat, &is_known, 1).into_iter().next()?,
      })
    })
    .collect();
  let score = |p: &PinnedSplit| {
    p.left.known as usize + p.right.parts.iter().filter(|x| x.known).count()
      - p.right.parts.iter().filter(|x| !x.known).count().min(1)
  };
  out.sort_by_key(|p| std::cmp::Reverse(score(p)));
  Ok(Json(out))
}

#[derive(Deserialize, utoipa::IntoParams)]
pub struct WordQuery {
  /// One Devanagari word (a form as written; a joined phrase is split).
  w: String,
}

#[derive(Serialize, ToSchema)]
pub struct WordAnalysis {
  /// The word, as a part (known / dictionary / analyses).
  word: Part,
  /// When the word is not one form: how it splits (cheda's reading, else the optimizer's best).
  split: Option<Reading>,
}

#[utoipa::path(
    get,
    path = "/api/vidyut/pada",
    operation_id = "vidyut.pada",
    tag = "vidyut",
    params(WordQuery),
    responses(
        (status = 200, description = "What a word form can be (every analysis vidyut's grammar gives), or how it splits", body = WordAnalysis),
        (status = 400, description = "Empty / not Devanagari / more than one word", body = super::ErrorBody),
        (status = 500, description = "Database error", body = super::ErrorBody),
    )
)]
pub async fn pada(
  State(state): State<AppState>,
  Query(q): Query<WordQuery>,
) -> ApiResult<WordAnalysis> {
  check_len(&q.w)?;
  let chunks = sandhi::chunks(&q.w)?;
  let [chunk] = chunks.as_slice() else {
    return Err(ApiError::bad_request("Give one word (no spaces)"));
  };
  // As written, else with its pre-sandhi final (रामो → रामः).
  let forms: Vec<String> = std::iter::once(sandhi::pada_final(chunk))
    .chain(sandhi::final_variants(chunk))
    .collect();
  let lat = sandhi::lattice(chunk);
  let mut keys = lat.words();
  keys.extend(forms.iter().map(|f| sandhi::word_key(f)));
  let (known, ready) = tokio::join!(known_keys(&state, keys), kosha_ready());
  let (known, ()) = (known?, ready?);
  let is_known = |k: &str| known.contains(k);
  let parts: Vec<Part> = forms.iter().map(|f| Part::new(f, &is_known)).collect();
  let part = parts.iter().find(|p| p.known).unwrap_or(&parts[0]).clone();
  // A form of its own needs no split; a dictionary-only headword (तथैव) may still be a joined
  // phrase.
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
  Ok(Json(WordAnalysis { word: part, split }))
}

#[utoipa::path(
    get,
    path = "/api/vidyut/sandhi/rules",
    operation_id = "vidyut.sandhiRules",
    tag = "vidyut",
    responses((status = 200, description = "The sandhi rule table", body = Vec<SandhiRule>))
)]
pub async fn sandhi_rules() -> Json<Vec<SandhiRule>> {
  Json(sandhi::rules())
}

// ---- AI readings ------------------------------------------------------------------------------

impl From<AiError> for ApiError {
  fn from(e: AiError) -> Self {
    match e {
      AiError::NotConfigured => ApiError(
        StatusCode::SERVICE_UNAVAILABLE,
        "AI is not configured (OPENROUTER_API_KEY)".into(),
      ),
      AiError::RateLimited => ApiError(
        StatusCode::TOO_MANY_REQUESTS,
        "Too many AI requests; please try again later".into(),
      ),
      AiError::Upstream(m) => {
        eprintln!("vidyut ai: {m}");
        ApiError(StatusCode::BAD_GATEWAY, "The AI did not answer".into())
      }
    }
  }
}

/// A chunk's candidates for the model: its readings by index, and once per word what it can be.
fn describe_chunk(c: &ChunkSplit) -> Value {
  let readings: Vec<Value> = c
    .readings
    .iter()
    .enumerate()
    .map(|(i, r)| {
      let words: Vec<&str> = r.parts.iter().map(|p| p.text.as_str()).collect();
      json!({ "index": i, "words": words })
    })
    .collect();
  let mut words: Vec<Value> = Vec::new();
  let mut seen: HashSet<&str> = HashSet::new();
  for p in c.readings.iter().flat_map(|r| &r.parts) {
    if !seen.insert(&p.text) {
      continue;
    }
    let source = if p.dictionary {
      "dictionary"
    } else if p.known {
      "grammar"
    } else {
      "unknown"
    };
    let analyses: Vec<&str> = analysis_keys(&c.readings, &p.text).collect();
    words.push(json!({ "word": p.text, "source": source, "analyses": analyses }));
  }
  json!({ "chunk": c.chunk, "readings": readings, "words": words })
}

/// The analyses a word has in these readings, each once (cheda's reading can lead with one that is
/// not in the others' lists).
fn analysis_keys<'a>(readings: &'a [Reading], word: &'a str) -> impl Iterator<Item = &'a str> {
  let mut seen: HashSet<&str> = HashSet::new();
  readings
    .iter()
    .flat_map(|r| &r.parts)
    .filter(move |p| p.text == word)
    .flat_map(|p| p.analyses.iter().map(|a| a.key.as_str()))
    .filter(move |k| seen.insert(k))
}

/// Holds the model's reading to the candidates: one item per chunk, only existing readings and
/// only analyses of the words they are given for. A chunk left without a reading keeps the words
/// the model listed for it.
fn check_cheda(out: &mut AiCheda, split: &[ChunkSplit]) -> Result<(), String> {
  if out.chunks.len() != split.len() {
    return Err(format!("{} chunks for {}", out.chunks.len(), split.len()));
  }
  for (c, s) in out.chunks.iter_mut().zip(split) {
    c.chunk = s.chunk.clone();
    c.reading_index = c.reading_index.filter(|&i| i < s.readings.len());
    match c.reading_index {
      Some(i) => {
        c.override_words = None;
        let parts = &s.readings[i].parts;
        let aligned = parts.len() == c.words.len();
        for (n, w) in c.words.iter_mut().enumerate() {
          let part = if aligned {
            parts.get(n)
          } else {
            parts.iter().find(|p| p.text == w.word)
          };
          if let Some(p) = part {
            w.word = p.text.clone();
          }
          w.analysis_key = w
            .analysis_key
            .take()
            .filter(|k| part.is_some_and(|p| analysis_keys(&s.readings, &p.text).any(|x| x == k)));
        }
      }
      None => {
        let words = c.override_words.take().filter(|w| !w.is_empty());
        let words = words.unwrap_or_else(|| c.words.iter().map(|w| w.word.clone()).collect());
        if words.is_empty() {
          return Err(format!("no reading of {}", s.chunk));
        }
        c.override_words = Some(words);
        for w in &mut c.words {
          w.analysis_key = w
            .analysis_key
            .take()
            .filter(|k| analysis_keys(&s.readings, &w.word).any(|x| x == k));
        }
      }
    }
  }
  Ok(())
}

#[utoipa::path(
    post,
    path = "/api/vidyut/ai/cheda",
    operation_id = "vidyut.aiCheda",
    tag = "vidyut",
    request_body = TextRequest,
    responses(
        (status = 200, description = "The text read word by word: each chunk's reading, every word's analysis and meaning in context, prose order and translation", body = AiCheda),
        (status = 400, description = "Bad text", body = super::ErrorBody),
        (status = 401, description = "Not signed in", body = super::ErrorBody),
        (status = 429, description = "Rate limit exceeded", body = super::ErrorBody),
        (status = 502, description = "The AI (or the auth service) failed", body = super::ErrorBody),
        (status = 503, description = "AI not configured", body = super::ErrorBody),
    )
)]
pub async fn ai_cheda(
  State(state): State<AppState>,
  auth: AuthUser,
  Json(r): Json<TextRequest>,
) -> ApiResult<AiCheda> {
  let split = split_chunks(&state, &r.text).await?;
  // cheda over the whole text at once: its tags then see the neighbouring words.
  let hints: Vec<Value> = kosha::segment(&sandhi::chunks(&r.text)?.join(" "))
    .unwrap_or_default()
    .iter()
    .map(|w| {
      json!({
        "word": to_deva(&sandhi::pada_final(&w.text)),
        "analysis": w.pada.as_ref().map(|p| &p.key),
      })
    })
    .collect();
  let input = json!({
    "text": r.text.trim(),
    "chunks": split.iter().map(describe_chunk).collect::<Vec<_>>(),
    "cheda": hints,
  });
  let out = ai::cheda(&state.db, &auth.user_id, &input, |a| check_cheda(a, &split)).await?;
  Ok(Json(out))
}

/// Most meters put to the model (a short text fits the start of many).
const MAX_METERS: usize = 12;

#[utoipa::path(
    post,
    path = "/api/vidyut/ai/meter",
    operation_id = "vidyut.aiMeter",
    tag = "vidyut",
    request_body = TextRequest,
    responses(
        (status = 200, description = "The meter meant, among `best` + `others` of `/chandas` (`index` counts each name once); null with < 2", body = Option<AiPick>),
        (status = 400, description = "Bad verse", body = super::ErrorBody),
        (status = 401, description = "Not signed in", body = super::ErrorBody),
        (status = 429, description = "Rate limit exceeded", body = super::ErrorBody),
        (status = 502, description = "The AI (or the auth service) failed", body = super::ErrorBody),
        (status = 503, description = "AI not configured", body = super::ErrorBody),
    )
)]
pub async fn ai_meter(
  State(state): State<AppState>,
  auth: AuthUser,
  Json(r): Json<TextRequest>,
) -> ApiResult<Option<AiPick>> {
  check_len(&r.text)?;
  let scan = chandas::identify(&r.text)?;
  let mut names: Vec<String> = Vec::new();
  let mut options: Vec<Value> = Vec::new();
  let catalogue = chandas::meters();
  for m in scan.best.iter().chain(&scan.others) {
    if names.contains(&m.name) || names.len() == MAX_METERS {
      continue;
    }
    let info = catalogue.iter().find(|i| i.name == m.name);
    options.push(json!({
      "index": names.len(),
      "name": m.name,
      "meter": info.map(describe_meter),
      "fit": match m.fit {
        chandas::Fit::Full => "the whole text fits",
        chandas::Fit::Pada => "whole pādas fit",
        chandas::Fit::Prefix => "only the start fits (the text is not a whole pāda of it)",
      },
    }));
    names.push(m.name.clone());
  }
  if names.len() < 2 {
    return Ok(Json(None));
  }
  let scansion: Vec<String> = scan
    .lines
    .iter()
    .map(|l| format!("{} ({} syllables)", l.pattern, l.syllables.len()))
    .collect();
  let input = json!({ "verse": r.text.trim(), "scansion": scansion, "options": options });
  Ok(Json(Some(
    ai::meter(&state.db, &auth.user_id, &input, &names).await?,
  )))
}

fn describe_meter(m: &MeterInfo) -> String {
  match m.kind {
    chandas::MeterKind::Anushtubh => "anuṣṭubh (śloka), the commonest meter of the epics and \
      kāvya: 8 syllables a pāda, 5th-7th L G G in odd pādas (or a vipulā) and L G L in even ones"
      .to_string(),
    chandas::MeterKind::Jati => format!("jāti counted by mātrās per pāda {:?}", m.matras),
    chandas::MeterKind::Vrtta => format!(
      "vṛtta of {} syllables a pāda, pattern {}",
      m.syllables.first().copied().unwrap_or(0),
      m.padas
        .iter()
        .map(|p| p.pattern.as_str())
        .collect::<Vec<_>>()
        .join(" / ")
    ),
  }
}

#[utoipa::path(
    post,
    path = "/api/vidyut/ai/join",
    operation_id = "vidyut.aiJoin",
    tag = "vidyut",
    request_body = JoinRequest,
    responses(
        (status = 200, description = "The usual written form among the variants of `/sandhi/join`; null with < 2", body = Option<AiPick>),
        (status = 400, description = "Bad words", body = super::ErrorBody),
        (status = 401, description = "Not signed in", body = super::ErrorBody),
        (status = 429, description = "Rate limit exceeded", body = super::ErrorBody),
        (status = 502, description = "The AI (or the auth service) failed", body = super::ErrorBody),
        (status = 503, description = "AI not configured", body = super::ErrorBody),
    )
)]
pub async fn ai_join(
  State(state): State<AppState>,
  auth: AuthUser,
  Json(r): Json<JoinRequest>,
) -> ApiResult<Option<AiPick>> {
  let joined = join(&r)?;
  if joined.len() < 2 {
    return Ok(Json(None));
  }
  Ok(Json(Some(
    ai::join(&state.db, &auth.user_id, &r.words, &joined).await?,
  )))
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::ai::{AiChunk, AiWord};

  /// तथैव with its readings, without a database.
  fn split() -> Vec<ChunkSplit> {
    let c = sandhi::chunks("तथैव").unwrap().remove(0);
    let dict = |_: &str| false;
    let readings = sandhi::with_cheda(
      sandhi::readings(&sandhi::lattice(&c), &dict, READINGS),
      &c,
      &dict,
      READINGS,
    );
    assert_eq!(readings[0].parts.len(), 2, "{}", readings[0].label);
    vec![ChunkSplit {
      chunk: to_deva(&c),
      aksharas: vec![],
      readings,
      splits: vec![],
    }]
  }

  fn word(word: &str, key: Option<&str>) -> AiWord {
    AiWord {
      word: word.into(),
      analysis_key: key.map(str::to_string),
      lemma: word.into(),
      grammar: "ind.".into(),
      gloss: "so".into(),
    }
  }

  fn answer(index: Option<usize>, over: Option<Vec<&str>>, words: Vec<AiWord>) -> AiCheda {
    AiCheda {
      chunks: vec![AiChunk {
        chunk: "?".into(),
        reading_index: index,
        override_words: over.map(|w| w.into_iter().map(String::from).collect()),
        words,
      }],
      anvaya: String::new(),
      translation: String::new(),
      note: None,
    }
  }

  #[test]
  fn checks_ai_cheda() {
    let split = split();
    let key = split[0].readings[0].parts[0].analyses[0].key.clone();

    let mut a = answer(
      Some(0),
      Some(vec!["x"]),
      vec![word("तथा", Some(&key)), word("एव", Some("एव made up"))],
    );
    check_cheda(&mut a, &split).unwrap();
    let c = &a.chunks[0];
    assert_eq!((c.chunk.as_str(), c.reading_index), ("तथैव", Some(0)));
    assert!(c.override_words.is_none());
    assert_eq!(c.words[0].analysis_key.as_deref(), Some(key.as_str()));
    // An invented analysis goes, what the model said of the word stays.
    assert!(c.words[1].analysis_key.is_none());
    assert_eq!(c.words[1].grammar, "ind.");

    // No such reading: the words listed are the reading.
    let mut a = answer(Some(99), None, vec![word("तथा", Some(&key))]);
    check_cheda(&mut a, &split).unwrap();
    assert_eq!(a.chunks[0].reading_index, None);
    assert_eq!(a.chunks[0].override_words, Some(vec!["तथा".to_string()]));
    assert!(a.chunks[0].words[0].analysis_key.is_some());

    assert!(check_cheda(&mut answer(None, None, vec![]), &split).is_err());
    a.chunks.clear();
    assert!(check_cheda(&mut a, &split).is_err());
  }

  #[test]
  fn probes_nasals_once() {
    let keys = ["vanaM", "vanam", "saYcAra", "Darmma", ""].map(String::from);
    let mut probes = known_probes(keys.into());
    // Shared by both keys, looked up once.
    for spelling in ["vanaM", "vanam"] {
      let mut of = probes.remove(spelling).unwrap();
      of.sort();
      assert_eq!(of, ["vanaM", "vanam"]);
    }
    assert_eq!(probes.remove("saMcAra").unwrap(), ["saYcAra"]);
    assert_eq!(probes.remove("saYcAra").unwrap(), ["saYcAra"]);
    // Nothing but the nasals varies.
    assert_eq!(probes.remove("Darmma").unwrap(), ["Darmma"]);
    assert!(probes.is_empty(), "{probes:?}");
  }

  #[test]
  fn describes_candidates() {
    let d = describe_chunk(&split()[0]);
    assert_eq!(d["readings"][0]["index"], 0);
    assert_eq!(d["readings"][0]["words"], json!(["तथा", "एव"]));
    let words = d["words"].as_array().unwrap();
    let tatha: Vec<_> = words.iter().filter(|w| w["word"] == "तथा").collect();
    assert_eq!(tatha.len(), 1, "each word once");
    assert!(!tatha[0]["analyses"].as_array().unwrap().is_empty());
  }
}
