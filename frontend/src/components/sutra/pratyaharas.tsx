import { useDeferredValue, useMemo, useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import { PanelRightOpenIcon } from 'lucide-react';
import { SutraQuickSheet } from '@/components/dict/quick-view';
import { NewTabRouteIcon } from '@/components/grammar/term-info';
import { ErrorNote, LoadingBlock } from '@/components/vidyut/controls';
import { pratyaharasQuery, sutraIdIn, type Pratyahara } from '@/lib/ashtadhyayi';
import { matchKey, useTextCandidates } from '@/lib/sutra-match';
import { SutraFilterInput } from './filter-input';
import { Credit } from './shivasutras';

interface Row {
  name: string;
  varnas: string[];
  /** The list as text: a description for the one that has no plain list (सङ्). */
  list: string;
  sutra: string;
  sutraId: string | null;
  /** What stands around the sūtra number: "वार्त्तिकम्", an uṇādi reference. */
  source: string;
}

function toRow(p: Pratyahara): Row {
  return {
    name: p.name,
    varnas: p.list.split(',').map((v) => v.trim()),
    list: p.list,
    sutra: p.sutra.replace(/<<|>>/g, '').trim(),
    sutraId: sutraIdIn(p.sutranum.match(/\[\[.*?\]\]/)?.[0] ?? ''),
    source: p.sutranum
      .replace(/\[\[.*?\]\]/g, '')
      .replace(/[()]/g, '')
      .replace(/^[\s-]+|[\s-]+$/g, '')
  };
}

/** 0: its name, 1: it has the sound, 2: its example sūtra; -1: no match. */
function rank(row: Row, key: string): number {
  if (matchKey(row.name, true).startsWith(key)) return 0;
  if (row.varnas.some((v) => matchKey(v, true) === key)) return 1;
  return matchKey(row.sutra).includes(key) ? 2 : -1;
}

/** The pratyāhāras (sound classes and affix ranges) with an example of each. */
export function Pratyaharas() {
  const q = useQuery(pratyaharasQuery());
  const [text, setText] = useState('');
  const [openSutraId, setOpenSutraId] = useState<string | null>(null);
  // The names are usually written in IAST (ac, ic), where the typing scheme wants `ch` for च्.
  const { keys, pending } = useTextCandidates(useDeferredValue(text).replace(/c(?!h)/g, 'ch'));
  const rows = useMemo(() => (q.data ?? []).map(toRow), [q.data]);
  const shown = useMemo(() => {
    if (keys.length === 0) return rows;
    return rows
      .map((row) => ({
        row,
        rank: Math.min(...keys.map((k) => rank(row, k)).filter((r) => r >= 0))
      }))
      .filter((x) => Number.isFinite(x.rank))
      .sort((a, b) => a.rank - b.rank)
      .map((x) => x.row);
  }, [rows, keys]);

  if (q.isPending) return <LoadingBlock rows={6} label="Loading the pratyāhāras" />;
  if (q.isError) return <ErrorNote error={q.error} />;
  return (
    <div className="flex flex-col gap-4">
      <SutraFilterInput
        value={text}
        onChange={setText}
        label="Filter pratyāhāras"
        placeholder="Name (ac, अच्), a sound in it (k, क्) or its sūtra…"
        typingPlaceholder="अच्, क्…"
        pending={pending}
      />
      <p className="text-sm text-muted-foreground tabular-nums" role="status">
        {keys.length > 0
          ? `${shown.length} of ${rows.length} pratyāhāras`
          : `${rows.length} pratyāhāras`}
      </p>
      <ul className="grid grid-cols-1 gap-2.5 md:grid-cols-2 xl:grid-cols-3">
        {shown.map((row) => (
          // अण् is there twice, with a different list.
          <li key={`${row.name}|${row.list}`}>
            <PratyaharaCard row={row} onOpenSutra={setOpenSutraId} />
          </li>
        ))}
      </ul>
      <Credit />
      <SutraQuickSheet
        sutraId={openSutraId}
        open={openSutraId !== null}
        onOpenChange={(open) => {
          if (!open) setOpenSutraId(null);
        }}
      />
    </div>
  );
}

function PratyaharaCard({ row, onOpenSutra }: { row: Row; onOpenSutra: (id: string) => void }) {
  const sutra = (
    <>
      {row.sutra}
      {row.sutraId || row.source ? (
        <span className="ml-1.5 text-xs text-muted-foreground">
          {[row.source, row.sutraId].filter(Boolean).join(' ')}
        </span>
      ) : null}
    </>
  );
  return (
    <article className="card-interactive flex h-full flex-col gap-2 rounded-xl p-3 sm:p-4">
      <div className="flex items-baseline justify-between gap-2">
        <h2 className="font-devanagari text-2xl font-semibold">{row.name}</h2>
        {row.varnas.length > 1 ? (
          <span className="text-xs text-muted-foreground tabular-nums">{row.varnas.length}</span>
        ) : null}
      </div>
      <p className="font-devanagari text-base leading-relaxed text-foreground/85">{row.list}</p>
      {row.sutraId ? (
        <div className="mt-auto flex items-center gap-1 border-t pt-2">
          <button
            type="button"
            onClick={() => onOpenSutra(row.sutraId!)}
            className="group flex min-w-0 flex-1 items-center gap-1.5 text-left font-devanagari text-sm font-medium text-primary"
          >
            <span className="min-w-0 flex-1 underline-offset-4 group-hover:underline">{sutra}</span>
            <PanelRightOpenIcon
              className="size-3.5 shrink-0 opacity-70 group-hover:opacity-100"
              aria-hidden
            />
          </button>
          <NewTabRouteIcon
            to="/sutra/$id"
            params={{ id: row.sutraId }}
            preload={false}
            label="Open sūtra in new tab"
          />
        </div>
      ) : (
        <p className="mt-auto border-t pt-2 font-devanagari text-sm">{sutra}</p>
      )}
    </article>
  );
}
