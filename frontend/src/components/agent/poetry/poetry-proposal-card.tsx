import type { ReactNode } from 'react';
import {
  BookOpenIcon,
  CheckIcon,
  CircleCheckIcon,
  CombineIcon,
  CopyIcon,
  FeatherIcon,
  ShapesIcon,
  TriangleAlertIcon,
  type LucideIcon
} from 'lucide-react';
import type {
  AgentUITools,
  PoetryAttestation,
  PoetryMeter,
  PoetryProposalKind
} from '@/lib/agent/types';
import { cn } from '@/lib/utils';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Skeleton } from '@/components/ui/skeleton';
import { Spinner } from '@/components/ui/spinner';
import { TraceDescription, TraceIcon, TraceLine, TraceTitle } from '@/components/ui/trace';
import { copy } from '@/components/vidyut/cheda/copy';
import type { PoetryProposalPart } from '../message-parts';
import { ChedaButton, SiteLink } from '../preview/site-preview';
import { useDictShortNames } from '../tools/tool-shell';
import { Pattern } from './pattern';

type Proposal = AgentUITools['propose_poetry']['output'];
type ProposalItem = Proposal['items'][number];
type ScanLine = ProposalItem['lines'][number];

const KIND_LABEL: Record<PoetryProposalKind, string> = {
  words: 'Words',
  replacements: 'Replacement',
  verses: 'Śloka'
};

const ATTESTATION: Record<PoetryAttestation, { label: string; title: string; icon: LucideIcon }> = {
  dictionary: { label: 'Dictionary', title: 'Found in the dictionaries', icon: BookOpenIcon },
  kosha: { label: 'Grammar', title: 'A form the grammar derives', icon: ShapesIcon },
  compound: { label: 'Samāsa', title: 'A compound made of attested words', icon: CombineIcon }
};

function itemText(item: ProposalItem): string {
  return [
    item.text,
    item.iast,
    item.full_line,
    item.meaning,
    item.vigraha ? `Vigraha: ${item.vigraha}` : null,
    item.grammar ? `Grammar: ${item.grammar}` : null
  ]
    .filter(Boolean)
    .join('\n');
}

function CopyButton({ text, what }: { text: string; what: string }) {
  return (
    <Button
      variant="ghost"
      size="icon-xs"
      type="button"
      aria-label={`Copy ${what.toLowerCase()}`}
      title={`Copy ${what.toLowerCase()}`}
      className="text-muted-foreground"
      onClick={() => void copy(text, what)}
    >
      <CopyIcon />
    </Button>
  );
}

/** The meter found; checked when whole pādas or more fit it, not just its beginning. */
function MeterPill({ meter, checked = false }: { meter: PoetryMeter; checked?: boolean }) {
  const fits = checked && meter.fit !== 'prefix';
  return (
    <Badge
      variant="outline"
      title={meter.note ?? undefined}
      className={cn('h-6 font-devanagari', fits && 'border-primary/40 bg-primary/5 text-primary')}
    >
      {meter.name}
      {fits ? <CheckIcon aria-label="verified" /> : null}
    </Badge>
  );
}

/** `text` with the first occurrence of `span` marked. */
function Marked({ text, span }: { text: string; span: string | null }) {
  const at = span ? text.indexOf(span) : -1;
  if (!span || at < 0) return text;
  return (
    <>
      {text.slice(0, at)}
      <mark className="rounded-sm bg-saffron/20 px-0.5 text-inherit">{span}</mark>
      {text.slice(at + span.length)}
    </>
  );
}

function ScanMeta({ ganas, matras }: { ganas: string; matras: number }) {
  return (
    <span className="text-[11px] text-muted-foreground tabular-nums">
      {ganas ? <span className="font-devanagari text-xs">{ganas} · </span> : null}
      {matras} mātrās
    </span>
  );
}

/** One line, syllable by syllable: guru (—) tinted, laghu (⏑) plain. */
function SyllableStrip({ line }: { line: ScanLine }) {
  return (
    <div className="flex min-w-0 flex-wrap items-center gap-x-3 gap-y-1">
      <ol className="flex min-w-0 flex-wrap gap-1" aria-label={`Scansion ${line.pretty}`}>
        {line.syllables.map((syllable, i) => (
          <li
            key={i}
            title={syllable.guru ? 'guru' : 'laghu'}
            className={cn(
              'flex min-w-7 flex-col items-center rounded-md border px-1 pt-0.5 pb-1',
              syllable.guru ? 'border-primary/35 bg-primary/8' : 'border-transparent bg-muted/60'
            )}
          >
            <span className="font-devanagari text-sm leading-normal">{syllable.text}</span>
            <span
              aria-hidden
              className={cn(
                'flex h-3 items-center leading-none font-bold',
                syllable.guru ? 'text-[11px] text-primary' : 'text-lg text-muted-foreground'
              )}
            >
              {syllable.guru ? '—' : '⏑'}
            </span>
          </li>
        ))}
      </ol>
      <ScanMeta ganas={line.ganas} matras={line.matras} />
    </div>
  );
}

function OriginalBlock({ proposal }: { proposal: Proposal }) {
  const { original_text: text, original_scansion: scansion } = proposal;
  if (!text) return null;
  return (
    <div className="flex flex-col gap-1.5 border-b border-border/70 bg-muted/40 px-4 py-3">
      <div className="flex flex-wrap items-center gap-2">
        <span className="text-xs font-medium text-muted-foreground">Original</span>
        {scansion?.meter ? <MeterPill meter={scansion.meter} /> : null}
        <ChedaButton text={text} className="ml-auto" />
      </div>
      <p className="font-devanagari text-base leading-relaxed whitespace-pre-line text-foreground/80">
        <Marked text={text} span={proposal.replaced_span} />
      </p>
      {scansion?.lines.map((line, i) => (
        <p key={i} className="flex flex-wrap items-baseline gap-x-3 text-xs text-muted-foreground">
          <Pattern text={line.pretty} />
          <ScanMeta ganas={line.ganas} matras={line.matras} />
        </p>
      ))}
    </div>
  );
}

/** For a replacement: the whole pāda with the new word in place, and its own scansion. */
function FullLine({ item }: { item: ProposalItem }) {
  if (!item.full_line) return null;
  const scan = item.full_line_scansion;
  return (
    <div className="flex flex-col gap-1 rounded-lg border border-primary/25 bg-primary/5 px-3 py-2">
      <div className="flex items-start gap-1.5">
        <p className="min-w-0 flex-1 font-devanagari text-lg leading-relaxed font-medium whitespace-pre-line">
          <Marked text={item.full_line} span={item.text} />
        </p>
        <ChedaButton text={item.full_line} />
        <CopyButton text={item.full_line} what="Line" />
      </div>
      <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
        {item.meter ? <MeterPill meter={item.meter} checked /> : null}
        {scan ? (
          <>
            <Pattern text={scan.pretty} className="text-xs text-muted-foreground" />
            <ScanMeta ganas={scan.ganas} matras={scan.matras} />
          </>
        ) : null}
      </div>
    </div>
  );
}

function Attestation({ item }: { item: ProposalItem }) {
  const shortName = useDictShortNames();
  const { label, title, icon: Icon } = ATTESTATION[item.attestation];
  return (
    <div className="flex flex-wrap items-center gap-1.5">
      <Badge variant="secondary" title={title}>
        <Icon aria-hidden />
        {label}
      </Badge>
      {item.references.map((ref, i) => (
        <Badge
          key={i}
          variant="outline"
          className="font-devanagari"
          render={<SiteLink to={{ kind: 'entry', id: ref.entry_id }} />}
        >
          {ref.word}
          <span className="text-muted-foreground">{shortName(ref.dict)}</span>
        </Badge>
      ))}
    </div>
  );
}

function Detail({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex gap-2">
      <dt className="w-16 shrink-0 text-xs leading-relaxed text-muted-foreground">{label}</dt>
      <dd className="min-w-0 flex-1 font-devanagari text-[13px] leading-relaxed">{children}</dd>
    </div>
  );
}

function ItemDetails({ item }: { item: ProposalItem }) {
  if (!item.vigraha && !item.grammar && !item.note) return null;
  return (
    <dl className="flex flex-col gap-0.5">
      {item.vigraha ? <Detail label="Vigraha">{item.vigraha}</Detail> : null}
      {item.grammar ? <Detail label="Grammar">{item.grammar}</Detail> : null}
      {item.note ? <Detail label="Note">{item.note}</Detail> : null}
    </dl>
  );
}

function ItemRow({
  item,
  index,
  kind
}: {
  item: ProposalItem;
  index: number;
  kind: PoetryProposalKind;
}) {
  return (
    <li className="flex min-w-0 flex-col gap-2.5 px-4 py-4">
      <div className="flex items-start gap-2">
        <span className="pt-1.5 text-xs text-muted-foreground tabular-nums">#{index + 1}</span>
        <div className="min-w-0 flex-1">
          <p
            className={cn(
              'font-devanagari leading-relaxed font-semibold break-words whitespace-pre-line',
              kind === 'verses' ? 'text-lg' : 'text-xl'
            )}
          >
            {item.text}
          </p>
          <p className="text-sm break-words whitespace-pre-line text-muted-foreground italic">
            {item.iast}
          </p>
        </div>
        {kind === 'verses' && item.meter ? <MeterPill meter={item.meter} checked /> : null}
        {item.full_line ? null : <ChedaButton text={item.text} />}
        <CopyButton text={item.text} what={kind === 'verses' ? 'Śloka' : 'Word'} />
      </div>

      <div className="flex min-w-0 flex-col gap-1.5">
        {item.lines.map((line, i) => (
          <SyllableStrip key={i} line={line} />
        ))}
      </div>

      <FullLine item={item} />
      <p className="text-sm leading-relaxed text-pretty">{item.meaning}</p>
      <ItemDetails item={item} />
      <Attestation item={item} />

      {item.boundary_warnings.length > 0 ? (
        <p className="flex items-start gap-1.5 text-xs leading-relaxed text-amber-700 dark:text-amber-400">
          <TriangleAlertIcon className="mt-0.5 size-3.5 shrink-0" aria-hidden />
          <span>{item.boundary_warnings.join(' · ')}</span>
        </p>
      ) : null}
    </li>
  );
}

function CardShell({ children, busy }: { children: ReactNode; busy?: boolean }) {
  return (
    <section
      aria-busy={busy}
      className="w-full min-w-0 overflow-hidden rounded-xl border border-border bg-card text-card-foreground shadow-sm"
    >
      {children}
    </section>
  );
}

function CardTitle({ title }: { title: string }) {
  return (
    <h3 className="flex min-w-0 items-start gap-2 text-[15px] leading-snug font-semibold">
      <FeatherIcon className="mt-0.5 size-4 shrink-0 text-saffron" aria-hidden />
      <span className="min-w-0 font-devanagari break-words">{title}</span>
    </h3>
  );
}

/** While the draft streams in and is checked. */
function ProposalPending({ title }: { title: string | undefined }) {
  return (
    <CardShell busy>
      <div className="flex flex-col gap-1.5 border-b border-border/70 px-4 py-3">
        <CardTitle title={title || 'Composing suggestions'} />
        <p role="status" className="flex items-center gap-1.5 text-xs text-muted-foreground">
          <Spinner className="size-3" />
          Verifying meter and laghu–guru…
        </p>
      </div>
      <div className="flex flex-col gap-2.5 px-4 py-4">
        <Skeleton className="h-6 w-40" />
        <div className="flex gap-1">
          {Array.from({ length: 6 }, (_, i) => (
            <Skeleton key={i} className="h-9 w-7" />
          ))}
        </div>
        <Skeleton className="h-4 w-3/4" />
      </div>
    </CardShell>
  );
}

function VerifiedCard({ proposal }: { proposal: Proposal }) {
  const { kind, items, warnings } = proposal;
  const pattern = proposal.target_pattern_pretty ?? proposal.target_pattern;
  return (
    <CardShell>
      <header className="flex items-start gap-2 border-b border-border/70 px-4 py-3">
        <div className="flex min-w-0 flex-1 flex-col gap-2">
          <CardTitle title={proposal.title} />
          <div className="flex flex-wrap items-center gap-1.5">
            <Badge variant="secondary">{KIND_LABEL[kind]}</Badge>
            {proposal.revises_tool_call_id ? <Badge variant="outline">Revised</Badge> : null}
            {pattern ? (
              <Badge variant="outline">
                <Pattern text={pattern} />
              </Badge>
            ) : null}
            {proposal.target_meter ? (
              <Badge variant="outline" className="h-6 font-devanagari">
                {proposal.target_meter}
              </Badge>
            ) : null}
            <span className="inline-flex items-center gap-1 text-xs font-medium text-primary">
              <CircleCheckIcon className="size-3.5" aria-hidden />
              Verified
            </span>
          </div>
        </div>
        <Button
          variant="outline"
          size="xs"
          type="button"
          onClick={() => void copy(items.map(itemText).join('\n\n'), 'Suggestions')}
        >
          <CopyIcon />
          Copy all
        </Button>
      </header>

      <OriginalBlock proposal={proposal} />

      <ol className="divide-y divide-border/70">
        {items.map((item, i) => (
          <ItemRow key={i} item={item} index={i} kind={kind} />
        ))}
      </ol>

      {warnings.length > 0 ? (
        <ul className="flex flex-col gap-0.5 border-t border-border/70 px-4 py-2.5 text-xs leading-relaxed text-muted-foreground">
          {warnings.map((warning, i) => (
            <li key={i}>{warning}</li>
          ))}
        </ul>
      ) : null}
    </CardShell>
  );
}

/** A `propose_poetry` call in flight or verified; failed drafts are rows of the step trace. */
export function PoetryProposalCard({
  part,
  streaming
}: {
  part: PoetryProposalPart;
  streaming: boolean;
}) {
  if (part.state === 'output-available') return <VerifiedCard proposal={part.output} />;
  if (streaming) return <ProposalPending title={part.input?.title} />;
  return (
    <TraceLine status="error">
      <TraceIcon>
        <FeatherIcon />
      </TraceIcon>
      <TraceTitle>Suggestions — interrupted</TraceTitle>
      {part.input?.title ? <TraceDescription>{part.input.title}</TraceDescription> : null}
    </TraceLine>
  );
}
