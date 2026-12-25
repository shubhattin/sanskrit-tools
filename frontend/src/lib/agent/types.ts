// Typed mirror of `docs/agent.md` (types only — no runtime imports from the
// server). `ParadigmTable` and `Dhatu` are the shared API types from
// `frontend/src/lib/api/types.ts`.

import type { UIMessage } from 'ai';
import type { Dhatu, ParadigmTable } from '@/lib/api/types';

/** The models the picker offers. Saved chats and replies may name retired ones too
 * (`gpt-6-luna`, `claude-sonnet-5.5`), hence `string` there. */
export type AgentModelId = 'gpt-6.1-sol' | 'gpt-6.3-astra' | 'gemini-helium' | 'gemini-4-neon';

/** What a chat is for: it sets the system prompt and tools, and never changes. */
export type AgentKind = 'general' | 'poetry';

export interface AgentChatSummary {
  id: string;
  title: string;
  kind: AgentKind;
  /** The model of its last turn; may be a retired one. */
  model: string;
  streaming: boolean;
  /** ISO timestamps. */
  created_at: string;
  updated_at: string;
}

export interface AgentChat extends AgentChatSummary {
  dicts: string[];
}

export interface AgentMessageMetadata {
  /** May be a retired model. */
  model?: string;
  /** USD charged for the reply's model calls and web searches, as the gateway / provider reports it (estimated at list prices when it does not). */
  cost?: number;
  usage?: {
    inputTokens?: number;
    outputTokens?: number;
    cachedInputTokens?: number;
    /** Input tokens written to the provider's cache (Anthropic). */
    cacheWriteTokens?: number;
    reasoningTokens?: number;
  };
  /** Finished web_search tool calls in this reply. */
  webSearches?: number;
}

export type AgentUITools = {
  web_search: {
    /** Runs through OpenAI's web_search, the same for every model. */
    input: { query: string };
    output: { summary: string; sources: { url: string; title?: string }[]; cost?: number };
  };
  search_dictionaries: {
    input: { query: string; dicts?: string[]; mode?: 'sa' | 'en'; limit?: number };
    output: {
      query: string;
      mode: 'sa' | 'en';
      slp1: string[];
      /** Dictionary slugs searched. */
      searched: string[] | 'all';
      results: {
        dict: string;
        dict_name: string;
        total: number;
        entries: { id: number; headword: string; match: string; text: string }[];
      }[];
      /** Inflected-form analysis. */
      forms: {
        form: string;
        lemma: string;
        root: string | null;
        analysis: string;
        source: string;
        paradigm_ids: number[];
      }[];
      did_you_mean: string[];
    };
  };
  get_entry: {
    input: { id: number };
    output: {
      id: number;
      headword: string;
      dict: string;
      dict_name: string;
      text: string;
      truncated: boolean;
      sutra_id: string | null;
      dhatu_id: number | null;
    };
  };
  suggest_headwords: {
    input: { prefix: string; limit?: number };
    output: { items: { headword: string; count: number }[] };
  };
  browse_dictionary: {
    input: { dict: string; headword: string; before?: number; after?: number };
    output: {
      dict: string;
      dict_name: string;
      center: number;
      items: { id: number; seq: number; headword: string }[];
    };
  };
  find_paradigms: {
    input: { query: string };
    output: {
      query: string;
      total: number;
      paradigms: {
        id: number;
        source: string;
        lemma: string;
        root: string | null;
        label: string | null;
      }[];
    };
  };
  get_paradigm: {
    input: { id: number; group?: string; title?: string };
    output: {
      id: number;
      source: string;
      lemma: string;
      root: string | null;
      label: string | null;
      /** Same shape as /api/paradigms/{id}. */
      tables: ParadigmTable[];
      /** All available groups/titles. */
      groups: { group: string | null; titles: (string | null)[] }[];
      filtered: boolean;
    };
  };
  search_dhatus: {
    input: { query?: string; gana?: number };
    output: { total: number; dhatus: Dhatu[] };
  };
  get_dhatu: {
    input: { id: number };
    output: {
      dhatu: Dhatu;
      works: {
        dict: string;
        dict_name: string;
        entries: { id: number; headword: string; text: string }[];
      }[];
    };
  };
  search_sutras: {
    input: { query: string };
    output: { total: number; sutras: { id: string; text: string }[] };
  };
  vidyut_conjugate: {
    input: {
      root: string;
      gana?: number;
      prayoga?: VidyutPrayoga;
      lakara?: VidyutLakara;
      sanadi?: VidyutSanadi[];
      upasargas?: string[];
    };
    output: {
      root: VidyutRoot;
      homonyms: VidyutRoot[];
      stems: string[];
      prayoga: VidyutPrayoga;
      columns: string;
      /** `rows`: "प्रथमपुरुषः: a | b | c". */
      tables: { pada: string; lakara: VidyutLakara; rows: string[] }[];
      page: string;
    };
  };
  vidyut_decline: {
    input: { stem: string; linga: VidyutLinga };
    output: { stem: string; linga: VidyutLinga; columns: string; rows: string[]; page: string };
  };
  vidyut_krdantas: {
    input: { root: string; gana?: number; sanadi?: VidyutSanadi[]; upasargas?: string[] };
    output: {
      root: VidyutRoot;
      homonyms: VidyutRoot[];
      groups: { group: string; items: string[] }[];
      page: string;
    };
  };
  vidyut_derivation: {
    input: {
      root?: string;
      gana?: number;
      sanadi?: VidyutSanadi[];
      upasargas?: string[];
      prayoga?: VidyutPrayoga;
      lakara?: VidyutLakara;
      purusha?: 'prathama' | 'madhyama' | 'uttama';
      stem?: string;
      linga?: VidyutLinga;
      vibhakti?: string;
      vacana?: 'eka' | 'dvi' | 'bahu';
      form?: string;
      analysis?: string;
    };
    output: {
      results: string[];
      form: string;
      optional_rules: { rule: string; applied: boolean }[];
      steps: { rule: string; sutra_id: string | null; text: string | null; result: string }[];
      truncated: boolean;
    };
  };
  vidyut_sandhi: {
    input: { join?: string[]; split?: string };
    output:
      | { words: string[]; joined: string[]; page: string }
      | {
          note: string;
          chunks: {
            chunk: string;
            readings: { reading: string; cheda: boolean; words: string[] }[];
            splits: string[];
          }[];
          page: string;
        };
  };
  vidyut_analyze: {
    input: { text: string };
    output: {
      note: string;
      chunks: {
        chunk: string;
        reading: string | null;
        by: 'cheda' | 'optimizer' | null;
        words: { word: string; in_dictionaries: boolean; analyses: string[] }[];
        other_readings: string[];
      }[];
      page: string;
    };
  };
  vidyut_meter: {
    input: { verse: string };
    output: {
      meter: { name: string; kind: string; fit: string; note: string | null } | null;
      lines: { syllables: string; pattern: string; ganas: string; matras: number }[];
      also_compatible: string[];
      page: string;
    };
  };
  /** Laghu–guru scan of words, pādas or verses against a pattern and / or meter. */
  vidyut_scan: {
    input: {
      items: string[];
      target_pattern?: string;
      allow_padanta?: boolean;
      left_context?: string;
      right_context?: string;
      target_meter?: string;
    };
    output: {
      target_pattern: string | null;
      target_meter: string | null;
      items: {
        text: string;
        syllables: PoetrySyllable[];
        pattern: string;
        pretty: string;
        ganas: string;
        matras: number;
        matches_pattern: boolean | null;
        mismatch: string | null;
        boundary: {
          starts_with_conjunct: boolean;
          starts_with_vowel: boolean;
          ends_with_hal_or_visarga: boolean;
          warnings: string[];
        };
        in_context?: {
          full_text: string;
          pattern: string;
          context_preserved: boolean;
          meter: string | null;
          note: string | null;
        };
        meter?: PoetryMeter | null;
        matches_meter?: boolean | null;
        lines?: { syllables: string; pattern: string; ganas: string; matras: number }[];
        error?: string;
      }[];
    };
  };
  find_words_by_pattern: {
    input: {
      query: string;
      mode?: 'auto' | 'sa' | 'en';
      pattern?: string;
      allow_padanta?: boolean;
      linga?: VidyutLinga;
      vibhakti?: string;
      vacana?: 'eka' | 'dvi' | 'bahu';
      limit?: number;
    };
    output: {
      query: string;
      mode: 'sa' | 'en';
      target_pattern: string | null;
      inflected: boolean;
      total_scanned: number;
      matches: {
        word: string;
        stem: string;
        pattern: string;
        pretty: string;
        ganas: string;
        source: string;
        entry_id: number | null;
        gloss: string;
        starts_with_conjunct: boolean;
        starts_with_vowel: boolean;
      }[];
      near_matches: {
        word: string;
        stem: string;
        pattern: string;
        pretty: string;
        source: string;
        entry_id: number | null;
        gloss: string;
      }[];
    };
  };
  /** Suggestions for the reader; `ok: false` sends the draft back to the model with `errors`. */
  propose_poetry: {
    input: {
      kind: PoetryProposalKind;
      title: string;
      target_pattern?: string;
      target_meter?: string;
      allow_padanta?: boolean;
      original_text?: string;
      replaced_span?: string;
      revises_tool_call_id?: string;
      items: {
        text: string;
        iast: string;
        meaning: string;
        vigraha?: string;
        grammar?: string;
        note?: string;
        full_line?: string;
        source_words?: string[];
      }[];
    };
    output: {
      ok: boolean;
      errors: string[];
      warnings: string[];
      kind: PoetryProposalKind;
      title: string;
      target_pattern: string | null;
      target_pattern_pretty: string | null;
      target_meter: string | null;
      original_text: string | null;
      replaced_span: string | null;
      original_scansion: {
        meter: PoetryMeter | null;
        lines: { text: string; pattern: string; pretty: string; ganas: string; matras: number }[];
      } | null;
      revises_tool_call_id?: string;
      items: {
        text: string;
        iast: string;
        meaning: string;
        vigraha: string | null;
        grammar: string | null;
        note: string | null;
        full_line: string | null;
        /** One per pāda / line of `text`. */
        lines: {
          syllables: PoetrySyllable[];
          pattern: string;
          pretty: string;
          ganas: string;
          matras: number;
        }[];
        meter: PoetryMeter | null;
        full_line_scansion: {
          pattern: string;
          pretty: string;
          ganas: string;
          matras: number;
        } | null;
        attestation: PoetryAttestation;
        references: { word: string; entry_id: number; dict: string }[];
        boundary_warnings: string[];
      }[];
    };
  };
  get_sutra: {
    input: { id: string; commentaries?: string[] };
    output: {
      sutra: { id: string; text: string };
      prev: string | null;
      next: string | null;
      commentaries: { dict: string; dict_name: string; text: string; truncated: boolean }[];
    };
  };
};

export type PoetryProposalKind = 'words' | 'replacements' | 'verses';
export type PoetryAttestation = 'dictionary' | 'kosha' | 'compound';
export interface PoetrySyllable {
  text: string;
  guru: boolean;
}
export interface PoetryMeter {
  name: string;
  kind: string;
  fit: string;
  note: string | null;
}

export type VidyutLakara =
  | 'lat'
  | 'lit'
  | 'lut'
  | 'lrt'
  | 'lot'
  | 'lan'
  | 'vidhi_lin'
  | 'ashir_lin'
  | 'lun'
  | 'lrn';
export type VidyutPrayoga = 'kartari' | 'karmani' | 'bhave';
export type VidyutLinga = 'pum' | 'stri' | 'napumsaka';
export type VidyutSanadi = 'nic' | 'san' | 'yan' | 'yan_luk';
export interface VidyutRoot {
  code: string;
  upadesha: string;
  root: string;
  artha: string;
  gana: number;
}

export type AgentUIMessage = UIMessage<AgentMessageMetadata, never, AgentUITools>;

/** Exactly what the model is given (for the Context dialog). Mirror of `docs/agent.md`. */
export interface AgentContext {
  /** Absent from servers older than the poetry mode. */
  kind?: AgentKind;
  /** Full text, Markdown. */
  system_prompt: string;
  /** JSON Schema per tool. */
  tools: { name: string; description: string; parameters: unknown }[];
  /** Provider-run tools (currently none — web_search is an ordinary tool). */
  server_tools: { type: string; parameters: unknown }[];
  /** Per turn. */
  max_tool_calls: number;
  models: {
    id: AgentModelId;
    provider_id: string;
    provider?: 'gateway' | 'openai';
    /** Reasoning effort sent; absent = the model's default. */
    effort?: string;
  }[];
}
