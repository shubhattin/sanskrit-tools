# Dictionary & Poetry agent (`/agent`)

A chat assistant with two modes (`kind`):
- **`general` (Dictionary)**: answers Sanskrit questions from this site's data: dictionaries,
  inflection tables (śabdarūpa / dhāturūpa / kṛdanta), the dhātupāṭha and the Aṣṭādhyāyī with
  commentaries, plus web search.
- **`poetry` (Poetry & Chandas)**: creative Sanskrit poetry partner over the same dictionaries and
  grammar plus deterministic prosody tools (`vidyut_scan`, `find_words_by_pattern`,
  `propose_poetry`) that verify every word, compound, verse replacement and śloka with
  `vidyut-chandas`.

- Backend: `src/agent/` (Rust, [aisdk](https://aisdk.rs) tool loop) + `src/routes/agent.rs`.
- Models the picker offers (`AgentModel::SELECTABLE`):
  - `gpt-6.1-sol` → `openai/gpt-6.1-sol` (Vercel AI Gateway, default reasoning; default for `general`)
  - `gpt-6.3-astra` → `gpt-6.3-astra` (OpenAI Responses API directly via `OPENAI_API_KEY`,
    `reasoning: { effort: "high", summary: "auto" }`, `store: false`,
    `include: ["reasoning.encrypted_content"]`, `prompt_cache_key`; default for `poetry`; available
    in `general` too for creative and hard tasks)
  - `gemini-helium` → `google/gemini-helium` (Vercel AI Gateway)
  - `gemini-4-neon` → `google/gemini-4-neon` (Vercel AI Gateway)
  Retired, still known so that old chats, replies and usage rows keep their names and list prices:
  `gpt-6-luna` → `openai/gpt-6-luna` (still the chat-title model) and `claude-sonnet-5.5` →
  `anthropic/claude-sonnet-5.5`. A turn that names a retired model runs on the mode's default.
- The choice is not remembered: every new chat starts on its mode's default (`gpt-6.1-sol` for
  `general`, `gpt-6.3-astra` for `poetry`); a pick on the New chat screen goes with that chat's
  first message, a pick in a chat applies to its next messages, and a chat opens on its own last
  model (a retired one: the mode's default).
- Model calls use the **Responses API** (`src/agent/gateway.rs`): Vercel AI Gateway
  (`https://ai-gateway.vercel.sh/v1/responses`) for gateway models and OpenAI
  (`https://api.openai.com/v1/responses`) directly for `gpt-6.3-astra`. Claude (retired) is sent
  `providerOptions.gateway.caching = "auto"` (Anthropic caches only when asked; OpenAI and Google
  cache on their own).
- Gateway requests carry `session_id` (the chat id) for sticky routing; direct OpenAI requests
  carry `prompt_cache_key` (truncated to 64 chars), `store: false`, and
  `include: ["reasoning.encrypted_content"]`. OpenAI models receive `reasoning.summary = "auto"`
  (with `effort: "high"` for `gpt-6.3-astra`). Encrypted reasoning items from gateway models are
  stored under `providerMetadata.gateway.reasoning_items`; direct OpenAI ones under
  `providerMetadata.openai.reasoning_items` (and prior-turn reasoning is dropped on direct OpenAI
  calls), so switching models mid-chat across providers never fails decryption.
- Cost per model call, first found:
  - Gateway models: inline `response.provider_metadata.gateway.gatewayCost`, then `.cost`, then
    `usage.cost`; else the gateway's `GET /v1/generation?id=…` lookup (background, 3 s per try,
    waited up to 6 s at reply finish); else an estimate at list prices (`AgentModel::rates`).
  - Direct OpenAI (`gpt-6.3-astra`): calculated immediately from `usage` at OpenAI's tiered list
    prices (`≤ 272k` input tokens: $8 / $0.40 cached / $40 output per 1M; `> 272k` input tokens
    for the whole request: $16 / $0.80 cached / $60 output per 1M).
  - `web_search` tool calls (direct OpenAI `gpt-6-luna` + native `web_search`): return their own
    estimated `cost` (tokens + $0.01/search), which is added into the reply's total `metadata.cost`.
- Web search: the `web_search` function tool, through OpenAI's Responses API with its native
  `web_search` tool (model `gpt-6-luna`). It returns a factual summary with source URLs and its
  estimated USD cost; the same for every chat model. Needs `OPENAI_API_KEY`.
- Storage: `agent_chats` (including `kind`), `agent_messages` (AI SDK `UIMessage` parts as JSON).
- Env: gateway models need `AI_GATEWAY_API_KEY` (local / self-hosted), the request's
  `x-vercel-oidc-token` header (added by Vercel), or `VERCEL_OIDC_TOKEN`. Direct OpenAI
  (`gpt-6.3-astra`) and `web_search` use `OPENAI_API_KEY`. Chat titles prefer the gateway and fall
  back to direct OpenAI (`gpt-6-luna`) when only `OPENAI_API_KEY` is configured.

## HTTP

| Method | Path | Body / query | Response |
|---|---|---|---|
| POST | `/api/agent/chat` | `{ id, message, model, dicts, kind? }` | UI message stream (SSE, AI SDK v5+ protocol) |
| GET | `/api/agent/chat/{id}/stream` | – | the reply being generated, replayed from its start then live (`useChat({ resume: true })`); 204 when none runs on this instance |
| GET | `/api/agent/context` | `dicts`=comma slugs, `kind`=`general`\|`poetry` | `AgentContext` |
| GET | `/api/agent/chats` | – | `AgentChatSummary[]` (newest first, max 300) |
| GET | `/api/agent/chats/{id}` | – | `{ chat: AgentChat, messages: AgentUIMessage[] }` (404 if unknown) |
| PATCH | `/api/agent/chats/{id}` | `{ title }` | `AgentChatSummary` |
| DELETE | `/api/agent/chats/{id}` | – | 204 |
| POST | `/api/agent/chats/{id}/stop` | – | 204 (aborts the reply being generated, on any instance) |

`POST /api/agent/chat`:
- `id`: chat id generated by the client (`useChat` id); the chat row is created on the first message.
- `message`: only the new user `UIMessage` (`{ id, role: 'user', parts: [{ type: 'text', text }] }`);
  history is loaded from the database. Resending a stored message id (regenerate) replays the
  history up to that message and replaces what followed.
- `kind`: `'general' | 'poetry'` (optional, defaults to `'general'`). Stored when creating a new
  chat; ignored on subsequent turns of an existing chat.
- `model`: `'gpt-6.1-sol' | 'gpt-6.3-astra' | 'gemini-helium' | 'gemini-4-neon'` (a retired id is
  accepted and runs on the chat mode's default; an unknown one is a 400).
- `dicts`: the reader's preferred dictionary slugs (home-page search preference). The agent
  searches these by default; it may search any other dictionary when useful or when asked.
- A message sent while a reply is still generating stops that reply first.
- The new user message is stored when the turn starts; the reply keeps generating and is saved
  even if the client disconnects. A client opening a chat whose `streaming` is true reconnects
  to `/api/agent/chat/{id}/stream` (same instance only — on another instance it gets 204 and
  polls the chat until the saved reply lands).

```ts
type AgentModelId = 'gpt-6.1-sol' | 'gpt-6.3-astra' | 'gemini-helium' | 'gemini-4-neon';
type AgentKind = 'general' | 'poetry';

interface AgentChatSummary {
  id: string; title: string;
  kind: AgentKind;
  model: string;                  // the last turn's model: an AgentModelId, or a retired one
  streaming: boolean;
  created_at: string; updated_at: string;   // ISO
}
interface AgentChat extends AgentChatSummary { dicts: string[]; }

interface AgentMessageMetadata {
  model?: string;                 // an AgentModelId, or a retired one in older replies
  cost?: number;                  // USD charged across model calls + web_search calls
  usage?: { inputTokens?: number; outputTokens?: number; cachedInputTokens?: number;
            cacheWriteTokens?: number; reasoningTokens?: number };
  webSearches?: number;           // finished web_search tool calls in this reply
}

type AgentUIMessage = UIMessage<AgentMessageMetadata, never, AgentUITools>;

/** Exactly what the model is given (for the Context dialog). */
interface AgentContext {
  kind: AgentKind;
  system_prompt: string;                    // full text, Markdown
  tools: { name: string; description: string; parameters: unknown }[];  // JSON Schema
  server_tools: { type: string; parameters: unknown }[];  // none currently
  max_tool_calls: number;                   // 24 for general, 48 for poetry
  models: { id: AgentModelId; provider_id: string;
            provider: 'gateway' | 'openai'; effort?: string }[];
}
```

Assistant message parts, in order: `step-start`, `reasoning` (text; `providerMetadata.gateway.
reasoning_items` kept for replay — the UI ignores it; replies stored before the gateway keep them
under `providerMetadata.openrouter`, still replayed; a reasoning part with empty `text` only
carries encrypted reasoning and must not be rendered), `text`, `tool-<name>` (states
`input-streaming` → `input-available` → `output-available` | `output-error`).

## Tools (`AgentUITools`)

The dictionary and `vidyut_*` tools are also those of the MCP server (`docs/api.md` § MCP server): both
register them with `add_dictionary_tools` (`src/agent/tools.rs`).

All Sanskrit input may be in any script (Devanagari, IAST, HK, ITRANS, SLP1); output headwords
are Devanagari. `text` fields are plain text (HTML stripped) and may be truncated (`…`).
Links in the UI: entry → `/entry/$id`, paradigm → `/paradigm/$id`, dhātu → `/dhatu/$id`,
sūtra → `/sutra/$id`, dictionary → `/dict/$slug`; a vidyut tool's `page` → `/vidyut/…`.
None of them leaves the chat (`frontend/src/components/agent/preview/`, parsed by
`frontend/src/lib/site-links.ts`; the same for links the model writes in its replies): an entry,
sūtra, dhātu or declension (`/vidyut/nama?stem=`) opens in a popover beside the link, or in a dialog
on a small screen; a paradigm, a conjugation (`/vidyut/dhatu?code=`) and a text to read word by word
(`/vidyut/cheda?q=`) in a dialog. Ctrl / ⌘ / middle click opens the page in a new tab, and other
pages (`/vidyut/chandas?v=`, `/dict/$slug`) and the web always do. Verses (in replies, user messages
and poetry cards) carry a button that reads them in the Cheda dialog.

```ts
type AgentUITools = {
  web_search: {                            // through OpenAI's web_search, same for every model
    input: { query: string };
    output: { summary: string; sources: { url: string; title?: string }[]; cost?: number };
  };
  search_dictionaries: {
    input: { query: string; dicts?: string[]; mode?: 'sa' | 'en'; limit?: number };
    output: {
      query: string; mode: 'sa' | 'en'; slp1: string[];
      searched: string[] | 'all';            // dictionary slugs searched
      results: { dict: string; dict_name: string; total: number;
                 entries: { id: number; headword: string; match: string; text: string }[] }[];
      forms: { form: string; lemma: string; root: string | null; analysis: string;
               source: string; paradigm_ids: number[] }[];   // inflected-form analysis
      did_you_mean: string[];
    };
  };
  get_entry: {
    input: { id: number };
    output: { id: number; headword: string; dict: string; dict_name: string; text: string;
              truncated: boolean; sutra_id: string | null; dhatu_id: number | null };
  };
  suggest_headwords: {
    input: { prefix: string; limit?: number };
    output: { items: { headword: string; count: number }[] };
  };
  browse_dictionary: {
    input: { dict: string; headword: string; before?: number; after?: number };
    output: { dict: string; dict_name: string; center: number;
              items: { id: number; seq: number; headword: string }[] };
  };
  find_paradigms: {                          // declension / conjugation / kṛdanta tables
    input: { query: string };                // stem (prātipadika) or root
    output: { query: string; total: number;
              paradigms: { id: number; source: string; lemma: string; root: string | null;
                           label: string | null }[] };
  };
  get_paradigm: {
    input: { id: number; group?: string; title?: string };   // filter conjugation tables
    output: { id: number; source: string; lemma: string; root: string | null;
              label: string | null; tables: ParadigmTable[];  // same shape as /api/paradigms/{id}
              groups: { group: string | null; titles: (string | null)[] }[];  // all available
              filtered: boolean };
  };
  search_dhatus: {
    input: { query?: string; gana?: number };
    output: { total: number; dhatus: Dhatu[] };            // max 40
  };
  get_dhatu: {
    input: { id: number };
    output: { dhatu: Dhatu;
              works: { dict: string; dict_name: string;
                       entries: { id: number; headword: string; text: string }[] }[] };
  };
  search_sutras: {
    input: { query: string };                // number prefix (1.1, 3.2.123) or text
    output: { total: number; sutras: { id: string; text: string }[] };   // max 40
  };
  get_sutra: {
    input: { id: string; commentaries?: string[] };          // commentary slugs
    output: { sutra: { id: string; text: string }; prev: string | null; next: string | null;
              commentaries: { dict: string; dict_name: string; text: string;
                              truncated: boolean }[] };
  };
  // Grammar tools on vidyut (src/agent/vidyut_tools.rs → src/vidyut). Roots / stems / words in
  // any script; ids as in docs/api.md § Vidyut. `page` = the matching /vidyut/* tool page.
  vidyut_conjugate: {
    input: { root: string; gana?: number; prayoga?: PrayogaId; lakara?: LakaraId;
             sanadi?: SanadiId[]; upasargas?: string[] };       // root: any script or code 08.0010
    output: { root: VidyutRoot; homonyms: VidyutRoot[]; stems: string[]; prayoga: PrayogaId;
              columns: 'eka | dvi | bahu';
              tables: { pada: PadaId; lakara: LakaraId; rows: string[] }[];  // "प्रथमपुरुषः: a | b | c"
              page: string };
  };
  vidyut_decline: {
    input: { stem: string; linga: LingaId };
    output: { stem: string; linga: LingaId; columns: string; rows: string[]; page: string };
  };
  vidyut_krdantas: {
    input: { root: string; gana?: number; sanadi?: SanadiId[]; upasargas?: string[] };
    output: { root: VidyutRoot; homonyms: VidyutRoot[];
              groups: { group: string; items: string[] }[];   // "क्त — past passive participle: कृत"
              page: string };
  };
  vidyut_derivation: {
    input: { root?: string; gana?: number; sanadi?: SanadiId[]; upasargas?: string[];
             prayoga?: PrayogaId; lakara?: LakaraId; purusha?: PurushaId;   // verb form
             stem?: string; linga?: LingaId; vibhakti?: VibhaktiId;          // noun form
             vacana?: VacanaId;
             form?: string;       // with root / stem: pick a variant; alone: derive the form
             analysis?: string }; // as vidyut_analyze reads it (one of its analyses; default 1st)
    output: { results: string[]; form: string;
              optional_rules: { rule: string; applied: boolean }[];
              steps: { rule: string; sutra_id: string | null; text: string | null;
                       result: string }[];                                  // max 80
              truncated: boolean };
  };
  vidyut_sandhi: {
    input: { join?: string[]; split?: string };
    output: { words: string[]; joined: string[]; page: string }
          | { note: string; chunks: { chunk: string;
                readings: { reading: string;      // "तथा✓ + एव✓" (✓ = dictionary or kosha word)
                            cheda: boolean;       // cheda's segmentation
                            words: string[] }[];  // "उद्भवनम् = उद्भवन (उद्भू + ल्युट्) napumsaka prathama eka"
                splits: string[] }[];             // two-word, max 12
              page: string };  // readings: best 3 whole readings
  };
  vidyut_analyze: {
    input: { text: string };   // word, phrase or verse, any script
    output: { note: string;
              chunks: { chunk: string;
                reading: string | null;              // best: cheda's, else the optimizer's
                by: 'cheda' | 'optimizer' | null;
                words: { word: string; in_dictionaries: boolean;
                         analyses: string[] }[];     // max 5, likeliest first (PadaInfo.key)
                other_readings: string[] }[];       // max 3
              page: string };
  };
  vidyut_meter: {
    input: { verse: string };
    output: { meter: MeterMatch | null;
              lines: { syllables: string; pattern: string; ganas: string; matras: number }[];
              also_compatible: string[]; page: string };
  };
  // Poetry mode only (`kind === 'poetry'`, `src/agent/poetry.rs`):
  vidyut_scan: {
    input: { items: string[]; target_pattern?: string; allow_padanta?: boolean;
             left_context?: string; right_context?: string; target_meter?: string };
    output: { target_pattern: string | null; target_meter: string | null;
              items: { text: string; syllables: { text: string; guru: boolean }[];
                       pattern: string; pretty: string; ganas: string; matras: number;
                       matches_pattern: boolean | null; mismatch: string | null;
                       boundary: { starts_with_conjunct: boolean; starts_with_vowel: boolean;
                                   ends_with_hal_or_visarga: boolean; warnings: string[] };
                       in_context?: { full_text: string; pattern: string;
                                      context_preserved: boolean; meter: string | null;
                                      note: string | null };
                       meter?: MeterMatch | null; matches_meter?: boolean | null;
                       lines?: { syllables: string; pattern: string; ganas: string;
                                 matras: number }[];
                       error?: string }[] };
  };
  find_words_by_pattern: {
    input: { query: string; mode?: 'auto' | 'sa' | 'en'; pattern?: string;
             allow_padanta?: boolean; linga?: LingaId; vibhakti?: VibhaktiId;
             vacana?: VacanaId; limit?: number };
    output: { query: string; mode: 'sa' | 'en'; target_pattern: string | null;
              inflected: boolean; total_scanned: number;
              matches: { word: string; stem: string; pattern: string; pretty: string;
                         ganas: string; source: string; entry_id: number | null; gloss: string;
                         starts_with_conjunct: boolean; starts_with_vowel: boolean }[];
              near_matches: { word: string; stem: string; pattern: string; pretty: string;
                              source: string; entry_id: number | null; gloss: string }[] };
  };
  propose_poetry: {
    input: { kind: 'words' | 'replacements' | 'verses'; title: string;
             target_pattern?: string; target_meter?: string; allow_padanta?: boolean;
             original_text?: string; replaced_span?: string; revises_tool_call_id?: string;
             items: { text: string; iast: string; meaning: string; vigraha?: string;
                      grammar?: string; note?: string; full_line?: string;
                      source_words?: string[] }[] };
    output: { ok: boolean; errors: string[]; warnings: string[];
              kind: 'words' | 'replacements' | 'verses'; title: string;
              target_pattern: string | null; target_pattern_pretty: string | null;
              target_meter: string | null; original_text: string | null;
              replaced_span: string | null;
              original_scansion: { meter: MeterMatch | null;
                                   lines: { text: string; pattern: string; pretty: string;
                                            ganas: string; matras: number }[] } | null;
              revises_tool_call_id?: string;
              items: { text: string; iast: string; meaning: string; vigraha: string | null;
                       grammar: string | null; note: string | null; full_line: string | null;
                       lines: { syllables: { text: string; guru: boolean }[]; pattern: string;
                                pretty: string; ganas: string; matras: number }[];
                       meter: MeterMatch | null;
                       full_line_scansion: { pattern: string; pretty: string; ganas: string;
                                             matras: number } | null;
                       attestation: 'dictionary' | 'kosha' | 'compound';
                       references: { word: string; entry_id: number; dict: string }[];
                       boundary_warnings: string[] }[] };
  };
};

interface VidyutRoot { code: string; upadesha: string; root: string; artha: string; gana: number }
```

`ParadigmTable` and `Dhatu` are the API types in `docs/api.md`; the vidyut ids and `MeterMatch`
are in its § Vidyut.
