import { Link } from '@tanstack/react-router';
import { AudioWaveformIcon, CheckIcon, RefreshCwIcon, TextSearchIcon, XIcon } from 'lucide-react';
import type { AgentUITools } from '@/lib/agent/types';
import {
  TraceCollapsible,
  TraceCollapsibleContent,
  TraceCollapsibleTrigger,
  TraceDescription,
  TraceIcon,
  TraceLine,
  TraceTitle
} from '@/components/ui/trace';
import { Pattern } from '../poetry/pattern';
import type { AgentToolPart, PoetryProposalPart } from '../message-parts';
import { ToolShell, toolStepStatus } from './tool-shell';

type ScanItem = AgentUITools['vidyut_scan']['output']['items'][number];
type WordMatch = AgentUITools['find_words_by_pattern']['output']['near_matches'][number];

/** Whether the item fits everything asked of it; null when nothing was asked. */
function scanVerdict(item: ScanItem): boolean | null {
  if (item.error) return false;
  const checks = [item.matches_pattern, item.matches_meter].filter((c) => typeof c === 'boolean');
  return checks.length > 0 ? checks.every(Boolean) : null;
}

function ScanRow({ item }: { item: ScanItem }) {
  const verdict = scanVerdict(item);
  const problems = [item.error, item.mismatch, item.in_context?.note, ...item.boundary.warnings];
  return (
    <li className="flex min-w-0 flex-col gap-0.5 text-xs">
      <div className="flex min-w-0 flex-wrap items-baseline gap-x-2">
        <span className="font-devanagari text-sm font-semibold whitespace-pre-line text-foreground">
          {item.text}
        </span>
        {verdict === true ? (
          <CheckIcon className="size-3.5 self-center text-primary" aria-label="Fits" />
        ) : verdict === false ? (
          <XIcon className="size-3.5 self-center text-destructive" aria-label="Does not fit" />
        ) : null}
        {item.meter ? <span className="font-devanagari">{item.meter.name}</span> : null}
      </div>
      {item.lines && item.lines.length > 1 ? (
        item.lines.map((line, i) => (
          <p key={i} className="font-devanagari">
            {line.pattern} · {line.ganas}
          </p>
        ))
      ) : item.pretty ? (
        <p className="font-devanagari">
          <Pattern text={item.pretty} /> ·{' '}
          {[item.ganas, `${item.matras} mātrās`].filter(Boolean).join(' · ')}
        </p>
      ) : null}
      {problems.filter(Boolean).map((problem, i) => (
        <p key={i} className="text-amber-700 dark:text-amber-400">
          {problem}
        </p>
      ))}
    </li>
  );
}

export function VidyutScanStep({
  part,
  streaming
}: {
  part: AgentToolPart<'vidyut_scan'>;
  streaming: boolean;
}) {
  const status = toolStepStatus(part.state, streaming);
  const output = part.state === 'output-available' ? part.output : null;
  const count = output?.items.length ?? part.input?.items?.length ?? 0;
  const verdicts = (output?.items ?? []).map(scanVerdict).filter((v) => v !== null);
  const description = [
    output?.target_meter ?? part.input?.target_meter,
    output?.target_pattern ?? part.input?.target_pattern,
    count > 0 ? `${count} ${count === 1 ? 'text' : 'texts'}` : null,
    verdicts.length > 0 ? `${verdicts.filter(Boolean).length} fit` : null
  ]
    .filter(Boolean)
    .join(' · ');
  return (
    <ToolShell
      icon={AudioWaveformIcon}
      runningTitle="Scanning laghu–guru"
      doneTitle="Scanned laghu–guru"
      errorTitle="Scan failed"
      description={description}
      status={status}
      errorText={part.state === 'output-error' ? part.errorText : undefined}
    >
      {output ? (
        <ul className="flex min-w-0 flex-col gap-2">
          {output.items.map((item, i) => (
            <ScanRow key={i} item={item} />
          ))}
        </ul>
      ) : null}
    </ToolShell>
  );
}

function WordRows({ words }: { words: WordMatch[] }) {
  return (
    <ul className="flex min-w-0 flex-col gap-1.5">
      {words.map((w, i) => (
        <li key={i} className="min-w-0 text-xs">
          <div className="flex flex-wrap items-baseline gap-x-2">
            {w.entry_id === null ? (
              <span className="font-devanagari text-sm font-semibold text-foreground">
                {w.word}
              </span>
            ) : (
              <Link
                to="/entry/$id"
                params={{ id: String(w.entry_id) }}
                className="font-devanagari text-sm font-semibold text-primary hover:underline"
              >
                {w.word}
              </Link>
            )}
            {w.stem !== w.word ? <span className="font-devanagari">({w.stem})</span> : null}
            <Pattern text={w.pretty} />
          </div>
          {w.gloss ? <p className="line-clamp-2">{w.gloss}</p> : null}
        </li>
      ))}
    </ul>
  );
}

export function FindWordsStep({
  part,
  streaming
}: {
  part: AgentToolPart<'find_words_by_pattern'>;
  streaming: boolean;
}) {
  const status = toolStepStatus(part.state, streaming);
  const output = part.state === 'output-available' ? part.output : null;
  const description = [
    part.input?.query,
    output?.target_pattern ?? part.input?.pattern,
    output ? `${output.matches.length} found` : null
  ]
    .filter(Boolean)
    .join(' · ');
  return (
    <ToolShell
      icon={TextSearchIcon}
      runningTitle="Finding words by pattern"
      doneTitle="Found words by pattern"
      errorTitle="Word search failed"
      description={description}
      status={status}
      errorText={part.state === 'output-error' ? part.errorText : undefined}
    >
      {output ? (
        <>
          {output.matches.length > 0 ? (
            <WordRows words={output.matches} />
          ) : (
            <p className="text-xs">No word fits the pattern.</p>
          )}
          {output.near_matches.length > 0 ? (
            <div className="flex min-w-0 flex-col gap-1">
              <p className="text-xs font-semibold">Close, but not a fit</p>
              <WordRows words={output.near_matches} />
            </div>
          ) : null}
          <p className="text-[11px] tabular-nums">
            {output.total_scanned.toLocaleString()} words scanned
          </p>
        </>
      ) : null}
    </ToolShell>
  );
}

/** A draft that failed the scansion checks; the agent revises it, so it stays a quiet row. */
export function PoetryProposalNeedsFixes({ part }: { part: PoetryProposalPart }) {
  const errors =
    part.state === 'output-available'
      ? part.output.errors
      : part.state === 'output-error'
        ? [part.errorText]
        : [];
  const description = [
    part.input?.title,
    `${errors.length} ${errors.length === 1 ? 'issue' : 'issues'}`
  ]
    .filter(Boolean)
    .join(' · ');
  return (
    <TraceCollapsible>
      <TraceCollapsibleTrigger>
        <TraceLine>
          <TraceIcon>
            <RefreshCwIcon />
          </TraceIcon>
          <TraceTitle>Draft needed fixes</TraceTitle>
          <TraceDescription>{description}</TraceDescription>
        </TraceLine>
      </TraceCollapsibleTrigger>
      <TraceCollapsibleContent>
        <ul className="flex flex-col gap-1 font-devanagari text-xs">
          {errors.map((error, i) => (
            <li key={i}>{error}</li>
          ))}
        </ul>
      </TraceCollapsibleContent>
    </TraceCollapsible>
  );
}
