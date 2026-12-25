import { useState } from 'react';
import { useNavigate } from '@tanstack/react-router';
import { nanoid } from 'nanoid';
import { BookOpenIcon, FeatherIcon, SparklesIcon, type LucideIcon } from 'lucide-react';
import {
  AGENT_KIND_META,
  AGENT_KINDS,
  defaultModelForKind,
  type AgentKind,
  type AgentModelId
} from '@/lib/agent/models';
import { Button } from '@/components/ui/button';
import { COMPOSER_PLACEHOLDER, ChatComposer, type ComposerDraft } from './chat-composer';
import { ModelPicker } from './model-picker';
import { MobileHistoryButton } from './agent-sidebar';
import { setPendingMessage } from './pending-message';
import { PoetryInfoPopover } from './poetry/poetry-info-popover';

const KIND_ICONS: Record<AgentKind, LucideIcon> = { general: BookOpenIcon, poetry: FeatherIcon };

const INTRO: Record<AgentKind, string> = {
  general:
    'Ask about Sanskrit words, roots and sūtras — the agent reads this site’s dictionaries, inflection tables, dhātupāṭha and commentaries, plus the web.',
  poetry:
    'Ask for a word, a line or a whole śloka — every suggestion is scanned syllable by syllable before you see it.'
};

/** `draft`: goes to the composer instead of being sent, as the reader has text to add. */
const SUGGESTIONS: Record<AgentKind, { label: string; draft?: string }[]> = {
  general: [
    { label: 'Decline राम in all cases' },
    { label: 'Conjugate भू in लट् and लङ्' },
    { label: 'What does Kāśikā say on 1.1.1?' },
    { label: 'Meaning and etymology of धर्म across dictionaries' }
  ],
  poetry: [
    { label: 'Words for Viṣṇu matching _ _ . _ _ .' },
    { label: 'Replace पद्माक्ष in गोविन्द पद्माक्ष नमो नमस्ते (Indravajrā)' },
    { label: 'Replace सागरम् (_ . _) with other ocean synonyms in dvitīyā' },
    {
      label: 'Polish this śloka and suggest metrical alternatives',
      draft: 'Polish this śloka and suggest metrical alternatives:\n'
    }
  ]
};

/** What the chat is for. Native radios: arrow keys and focus work by themselves. */
function KindPicker({
  value,
  onChange
}: {
  value: AgentKind;
  onChange: (kind: AgentKind) => void;
}) {
  return (
    <div className="grid gap-3 sm:grid-cols-2" role="radiogroup" aria-label="Mode">
      {AGENT_KINDS.map((kind) => {
        const Icon = KIND_ICONS[kind];
        return (
          <label
            key={kind}
            className="group/kind relative flex cursor-pointer flex-col gap-1.5 rounded-xl border border-border bg-card p-4 text-left transition-colors hover:border-foreground/20 hover:bg-muted/40 has-checked:border-primary has-checked:bg-primary/10 has-checked:ring-1 has-checked:ring-primary/40 has-focus-visible:ring-3 has-focus-visible:ring-ring/50"
          >
            <input
              type="radio"
              name="agent-kind"
              value={kind}
              checked={value === kind}
              onChange={() => onChange(kind)}
              className="sr-only"
            />
            <span className="flex items-center gap-2 text-sm font-semibold">
              <Icon
                className="size-4 text-muted-foreground group-has-checked/kind:text-primary"
                aria-hidden
              />
              {AGENT_KIND_META[kind].label}
            </span>
            <span className="text-xs leading-relaxed text-muted-foreground">
              {AGENT_KIND_META[kind].description}
            </span>
          </label>
        );
      })}
    </div>
  );
}

/** Empty state: mode, composer, and starter prompts. Sending navigates to the new chat. */
export function NewChatPanel() {
  const navigate = useNavigate();
  // Not remembered: every new chat starts on the Dictionary mode and its default model.
  const [kind, setKind] = useState<AgentKind>('general');
  // A pick made after choosing the mode wins over the mode's default; it goes with this chat only.
  const [pickedModel, setPickedModel] = useState<AgentModelId | null>(null);
  const model = pickedModel ?? defaultModelForKind(kind);
  const [ticket, setTicket] = useState<{ message: ComposerDraft; nonce: number } | null>(null);

  const start = (draft: ComposerDraft) => {
    const text = draft.text.trim();
    if (!text) return;
    const id = nanoid();
    setPendingMessage(id, { text, model, kind });
    void navigate({ to: '/agent/$chatId', params: { chatId: id } });
  };

  return (
    <div className="flex h-full min-h-0 flex-1 flex-col">
      <header className="flex items-center gap-2 px-3 py-2 md:hidden">
        <MobileHistoryButton />
        <span className="text-sm font-semibold">New chat</span>
      </header>
      <div className="min-h-0 flex-1 overflow-y-auto">
        <div className="mx-auto flex w-full max-w-2xl flex-col gap-6 px-4 py-8 md:py-14">
          <div className="flex flex-col items-center gap-1 text-center">
            <p className="flex items-center gap-1.5 text-xs font-semibold tracking-widest text-primary uppercase">
              <SparklesIcon className="size-3.5" aria-hidden /> Sanskrit agent
            </p>
            <h1 className="font-devanagari text-3xl font-bold tracking-tight">किं पृच्छसि?</h1>
            <p className="max-w-md text-sm leading-relaxed text-muted-foreground">{INTRO[kind]}</p>
          </div>

          <KindPicker
            value={kind}
            onChange={(next) => {
              setKind(next);
              setPickedModel(null);
            }}
          />

          <ChatComposer
            onSend={start}
            busy={false}
            placeholder={COMPOSER_PLACEHOLDER[kind]}
            toolbar={
              <>
                <ModelPicker value={model} onChange={setPickedModel} />
                {kind === 'poetry' ? <PoetryInfoPopover /> : null}
              </>
            }
            editTicket={ticket}
            autoFocus
          />

          <div className="flex flex-wrap justify-center gap-2">
            {SUGGESTIONS[kind].map(({ label, draft }) => (
              <Button
                key={label}
                variant="outline"
                size="sm"
                className="h-auto max-w-full shrink rounded-full py-1.5 whitespace-normal"
                onClick={() => {
                  if (draft === undefined) start({ text: label });
                  else
                    setTicket((prev) => ({
                      message: { text: draft },
                      nonce: (prev?.nonce ?? 0) + 1
                    }));
                }}
              >
                <span className="font-devanagari">{label}</span>
              </Button>
            ))}
          </div>
        </div>
      </div>
    </div>
  );
}
