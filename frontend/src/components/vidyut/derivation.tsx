import { createContext, useContext, useState, type ReactNode } from 'react';
import { useQuery } from '@tanstack/react-query';
import { GitBranchIcon } from 'lucide-react';
import {
  Sheet,
  SheetContent,
  SheetDescription,
  SheetHeader,
  SheetTitle
} from '@/components/ui/sheet';
import { Badge } from '@/components/ui/badge';
import { SutraQuickSheet } from '@/components/dict/quick-view';
import { GrammarTerm, TermInfoIcon } from '@/components/grammar/term-info';
import {
  deriveQuery,
  type Derivation,
  type RuleRef,
  type Step,
  type WordSpec
} from '@/lib/vidyut/api';
import { ErrorNote, LoadingBlock, Segmented } from './controls';
import { cn } from '@/lib/utils';

interface Pick {
  spec: WordSpec;
  /** The form the reader clicked (selects that result when there are several). */
  form?: string;
  /** What is being derived, e.g. "भू · लट् · प्रथमपुरुषः एकवचनम्". */
  context?: string;
}

const OpenCtx = createContext<(p: Pick) => void>(() => {});

/** Lets any form in the vidyut tools open its step-by-step prakriyā in a side sheet. */
export function DerivationProvider({ children }: { children: ReactNode }) {
  const [pick, setPick] = useState<Pick | null>(null);
  return (
    <OpenCtx.Provider value={setPick}>
      {children}
      <Sheet open={pick !== null} onOpenChange={(open) => !open && setPick(null)}>
        <SheetContent side="right" className="gap-0">
          {pick ? <DerivationBody pick={pick} /> : null}
        </SheetContent>
      </Sheet>
    </OpenCtx.Provider>
  );
}

export function useOpenDerivation() {
  return useContext(OpenCtx);
}

/** A generated form; click shows how it is derived. */
export function FormButton({
  form,
  spec,
  context,
  className
}: {
  form: string;
  spec: WordSpec;
  context?: string;
  className?: string;
}) {
  const open = useOpenDerivation();
  return (
    <button
      type="button"
      onClick={() => open({ spec, form, context })}
      title="Show derivation"
      className={cn(
        '-mx-1 rounded-md px-1 text-left font-devanagari underline-offset-4 transition-colors hover:bg-primary/10 hover:text-primary focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none',
        className
      )}
    >
      {form}
    </button>
  );
}

const SOURCE: Record<RuleRef['source'], string> = {
  ashtadhyayi: '',
  varttika: 'वार्तिकम्',
  dhatupatha: 'धातुपाठः',
  unadipatha: 'उणादिपाठः',
  linganushasana: 'लिङ्गानुशासनम्',
  phit: 'फिट्सूत्रम्',
  kashika: 'काशिका',
  kaumudi: 'सिद्धान्तकौमुदी',
  other: ''
};

/** A rule's number; an Aṣṭādhyāyī one opens the sūtra on top of the derivation. */
function RuleCode({ rule, onSutra }: { rule: RuleRef; onSutra: (id: string) => void }) {
  const cls =
    'inline-flex h-6 min-w-14 items-center justify-center rounded-md border px-1.5 font-mono text-xs tabular-nums';
  const id = rule.source === 'kaumudi' ? null : rule.sutra_id;
  if (!rule.code || !id)
    return <span className={cn(cls, 'text-muted-foreground')}>{rule.code || '—'}</span>;
  return (
    <button
      type="button"
      onClick={() => onSutra(id)}
      title="Read the sūtra and its commentaries"
      className={cn(
        cls,
        'border-primary/30 bg-primary/5 font-medium text-primary transition-colors hover:border-primary/60 hover:bg-primary/15 focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none'
      )}
    >
      {rule.code}
    </button>
  );
}

/** Drops a step that repeats the previous one exactly (same rule, same result). */
function visibleSteps(d: Derivation) {
  const key = (i: number) => {
    const s = d.steps[i]!;
    return `${s.rule.source}|${s.rule.code}|${s.terms.map((t) => t.text).join('+')}`;
  };
  return d.steps.filter((_, i) => i === 0 || key(i) !== key(i - 1));
}

function DerivationBody({ pick }: { pick: Pick }) {
  const q = useQuery(deriveQuery(pick.spec));
  const results = q.data ?? [];
  const initial = Math.max(
    0,
    results.findIndex((d) => d.text === pick.form)
  );
  const [chosen, setChosen] = useState<number | null>(null);
  const [sutraId, setSutraId] = useState<string | null>(null);
  const idx = chosen ?? initial;
  const d = results[idx];

  return (
    <>
      <SheetHeader className="gap-2 border-b bg-linear-to-br from-primary/10 via-transparent to-saffron/10 p-4 pr-12 sm:p-6 sm:pr-12">
        <SheetDescription className="flex items-center gap-1.5 text-xs" render={<div />}>
          <GitBranchIcon className="size-3.5 text-primary" aria-hidden />
          Derivation, rule by rule
          <TermInfoIcon term="प्रक्रिया" side="bottom" />
        </SheetDescription>
        <SheetTitle className="deva-display text-2xl sm:text-3xl">
          {d?.text ?? pick.form ?? 'प्रक्रिया'}
        </SheetTitle>
        {pick.context ? (
          <p className="font-devanagari text-sm text-muted-foreground">{pick.context}</p>
        ) : null}
        {results.length > 1 ? (
          <Segmented
            size="sm"
            label="Result"
            value={String(idx)}
            onChange={(v) => setChosen(Number(v))}
            options={results.map((r, i) => ({
              id: String(i),
              label: <span className="font-devanagari">{r.text}</span>
            }))}
            className="mt-1 self-start"
          />
        ) : null}
      </SheetHeader>
      <div className="min-h-0 flex-1 overflow-y-auto overscroll-contain p-4 sm:p-6">
        {q.isPending ? (
          <LoadingBlock rows={8} label="Deriving" />
        ) : q.isError ? (
          <ErrorNote error={q.error} />
        ) : !d ? (
          <p className="text-sm text-muted-foreground">vidyut produced no derivation.</p>
        ) : (
          <div key={idx} className="animate-surface">
            {d.optional_rules.length > 0 ? (
              <OptionalRules
                rules={d.optional_rules}
                several={results.length > 1}
                onSutra={setSutraId}
              />
            ) : null}
            <Steps steps={visibleSteps(d)} onSutra={setSutraId} />
          </div>
        )}
      </div>
      <SutraQuickSheet
        sutraId={sutraId}
        open={sutraId !== null}
        onOpenChange={(open) => !open && setSutraId(null)}
      />
    </>
  );
}

function OptionalRules({
  rules,
  several,
  onSutra
}: {
  rules: Derivation['optional_rules'];
  several: boolean;
  onSutra: (id: string) => void;
}) {
  return (
    <div className="mb-5 rounded-xl border border-saffron/30 bg-saffron/5 p-3 text-xs">
      <p className="mb-2 font-medium">
        Optional rules behind this form{several ? ' (why there are several)' : ''}
      </p>
      <div className="flex flex-wrap gap-x-3 gap-y-1.5">
        {rules.map((o, i) => (
          <span key={i} className="inline-flex items-center gap-1">
            <RuleCode rule={o.rule} onSutra={onSutra} />
            <Badge variant={o.applied ? 'secondary' : 'outline'}>
              {o.applied ? 'applied' : 'not applied'}
            </Badge>
          </span>
        ))}
      </div>
    </div>
  );
}

/** The steps on a rail: a filled dot where the rule changed the text, a hollow one elsewhere. */
function Steps({ steps, onSutra }: { steps: Step[]; onSutra: (id: string) => void }) {
  return (
    <ol className="flex flex-col">
      {steps.map((s, i) => {
        const changed = s.terms.some((t) => t.changed);
        const last = i === steps.length - 1;
        return (
          <li key={i} className={cn('relative pl-6', !last && 'pb-5')}>
            {last ? null : (
              <span aria-hidden className="absolute top-4 -bottom-2 left-[5px] w-px bg-border" />
            )}
            <span
              aria-hidden
              className={cn(
                'absolute top-2 left-0 size-[11px] rounded-full border-2',
                changed ? 'border-primary bg-primary' : 'border-border bg-popover',
                last && 'ring-4 ring-primary/15'
              )}
            />
            <p className="font-devanagari text-lg leading-snug">
              {s.terms.map((t, j) => (
                <span key={j}>
                  {j > 0 ? <span className="px-1 text-muted-foreground/70">+</span> : null}
                  <span className={cn(t.changed && 'font-semibold text-primary')}>{t.text}</span>
                </span>
              ))}
            </p>
            <div className="mt-1 flex items-start gap-2">
              <RuleCode rule={s.rule} onSutra={onSutra} />
              <RuleText rule={s.rule} />
            </div>
          </li>
        );
      })}
    </ol>
  );
}

function RuleText({ rule }: { rule: RuleRef }) {
  const source = SOURCE[rule.source];
  if (!rule.text && !source) return null;
  return (
    <p className="min-w-0 pt-0.5 font-devanagari text-sm leading-snug text-muted-foreground">
      {source ? <GrammarTerm term={source} className="mr-1.5 text-xs text-foreground/80" /> : null}
      {rule.url ? (
        <a
          href={rule.url}
          target="_blank"
          rel="noreferrer"
          className="underline decoration-border underline-offset-2 hover:text-foreground"
        >
          {rule.text}
        </a>
      ) : (
        rule.text
      )}
    </p>
  );
}
