// All forms of a word's stem or root, over whatever is open: an icon button and its table, with the
// word's own place marked. On a phone the table takes a dialog.
import { useState, type ReactNode } from 'react';
import { useQuery } from '@tanstack/react-query';
import { Table2Icon } from 'lucide-react';
import { GrammarTerm, NewTabRouteIcon } from '@/components/grammar/term-info';
import { Button } from '@/components/ui/button';
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
  DialogTrigger
} from '@/components/ui/dialog';
import { Popover, PopoverContent, PopoverTitle, PopoverTrigger } from '@/components/ui/popover';
import {
  subantaQuery,
  tinantaQuery,
  type LakaraId,
  type LingaId,
  type PadaInfo,
  type WordSpec
} from '@/lib/vidyut/api';
import {
  LAKARAS,
  LAKARA_LABEL,
  LINGAS,
  LINGA_LABEL,
  PADA_LABEL,
  PURUSHAS,
  VACANAS,
  VIBHAKTIS
} from '@/lib/vidyut/labels';
import { useIsPhone } from '@/lib/use-media';
import { ErrorNote, LoadingBlock, Segmented } from './controls';
import { FormsTable } from './forms-table';

type Subanta = Extract<WordSpec, { kind: 'subanta' }>;
type Tinanta = Extract<WordSpec, { kind: 'tinanta' }>;

/** The button; nothing for a word without a table (an indeclinable). */
export function FormsButton({ analysis: a, form }: { analysis: PadaInfo; form: string }) {
  const phone = useIsPhone();
  const w = a.word;
  if (w?.kind !== 'subanta' && w?.kind !== 'tinanta') return null;
  const label = w.kind === 'subanta' ? 'All cases (declension)' : 'All persons (conjugation)';
  const trigger = (
    <Button
      variant="ghost"
      size="icon-sm"
      aria-label={label}
      title={label}
      className="text-muted-foreground hover:text-primary data-popup-open:bg-primary/10 data-popup-open:text-primary"
    />
  );
  const icon = <Table2Icon aria-hidden />;
  const body =
    w.kind === 'subanta' ? (
      <Declension word={w} lemma={a.lemma} />
    ) : (
      <Conjugation word={w} lemma={a.lemma} form={form} />
    );
  if (phone)
    return (
      <Dialog>
        <DialogTrigger render={trigger}>{icon}</DialogTrigger>
        <DialogContent>
          <DialogHeader>
            <DialogTitle className="font-devanagari text-xl leading-normal">{a.lemma}</DialogTitle>
            <DialogDescription className="sr-only">{label}</DialogDescription>
          </DialogHeader>
          {body}
        </DialogContent>
      </Dialog>
    );
  return (
    <Popover>
      <PopoverTrigger render={trigger}>{icon}</PopoverTrigger>
      <PopoverContent
        side="right"
        align="start"
        sideOffset={14}
        collisionPadding={12}
        className="surface-raised max-h-(--available-height) w-[min(34rem,calc(100vw-1.5rem))] gap-3 overflow-y-auto overscroll-contain rounded-2xl p-3.5"
      >
        <PopoverTitle className="pr-8 font-devanagari text-xl leading-normal font-bold">
          {a.lemma}
        </PopoverTitle>
        {body}
      </PopoverContent>
    </Popover>
  );
}

/** Choices above a table, and the full tool in a new tab. */
function Bar({ children, page }: { children: ReactNode; page: ReactNode }) {
  return (
    <div className="flex items-start justify-between gap-2">
      <div className="flex min-w-0 flex-wrap items-center gap-1.5">{children}</div>
      {page}
    </div>
  );
}

function Declension({ word: w, lemma }: { word: Subanta; lemma: string }) {
  const [linga, setLinga] = useState<LingaId>(w.linga);
  const q = useQuery(subantaQuery(w.stem, linga));
  const name = q.data?.stems.join(' / ') || lemma;
  return (
    <>
      <Bar
        page={
          <NewTabRouteIcon
            to="/vidyut/nama"
            search={{ stem: lemma, linga, from: w.stem.kind === 'basic' ? undefined : w.stem }}
            label="Open in the Nāma tool, in a new tab"
            preload={false}
          />
        }
      >
        <Segmented
          size="sm"
          label="Liṅga"
          value={linga}
          onChange={setLinga}
          options={LINGAS.map((l) => ({
            id: l.id,
            label: <span className="font-devanagari">{l.label}</span>
          }))}
        />
      </Bar>
      {q.isPending ? (
        <LoadingBlock rows={8} label="Declining" />
      ) : q.isError ? (
        <ErrorNote error={q.error} />
      ) : (
        <FormsTable
          dense
          className="animate-surface"
          rows={VIBHAKTIS.map((v) => v.label)}
          cols={VACANAS.map((v) => v.label)}
          cells={q.data.forms}
          marked={
            linga === w.linga
              ? {
                  row: VIBHAKTIS.findIndex((v) => v.id === w.vibhakti),
                  col: VACANAS.findIndex((v) => v.id === w.vacana)
                }
              : undefined
          }
          specFor={(ri, ci) => ({
            kind: 'subanta',
            stem: w.stem,
            linga,
            vibhakti: VIBHAKTIS[ri]!.id,
            vacana: VACANAS[ci]!.id
          })}
          contextFor={(ri, ci) =>
            `${name} · ${LINGA_LABEL[linga]} · ${VIBHAKTIS[ri]!.label} ${VACANAS[ci]!.label}`
          }
        />
      )}
    </>
  );
}

function Conjugation({ word: w, lemma, form }: { word: Tinanta; lemma: string; form: string }) {
  const [lakara, setLakara] = useState<LakaraId>(w.lakara);
  const q = useQuery(tinantaQuery(w.dhatu, w.prayoga));
  const at = {
    row: PURUSHAS.findIndex((p) => p.id === w.purusha),
    col: VACANAS.findIndex((v) => v.id === w.vacana)
  };
  const tables = q.data?.tables ?? [];
  const has = (t: (typeof tables)[number]) =>
    !!t.lakaras.find((l) => l.lakara === w.lakara)?.forms[at.row]?.[at.col]?.includes(form);
  // The pada the word is in; a sandhi-changed form is not found, then the root's first.
  const table = tables.find(has) ?? tables[0];
  const cells = table?.lakaras.find((l) => l.lakara === lakara)?.forms;
  return (
    <>
      <Bar
        page={
          <NewTabRouteIcon
            to="/vidyut/dhatu"
            search={{
              code: w.dhatu.code,
              upa: w.dhatu.upasargas?.length ? w.dhatu.upasargas : undefined,
              sanadi: w.dhatu.sanadi?.length ? w.dhatu.sanadi : undefined
            }}
            label="Open in the Dhātu tool, in a new tab"
            preload={false}
          />
        }
      >
        <Segmented
          size="sm"
          label="Lakāra"
          value={lakara}
          onChange={setLakara}
          options={LAKARAS.map((l) => ({
            id: l.id,
            hint: l.hint,
            label: <span className="font-devanagari">{l.label}</span>
          }))}
        />
      </Bar>
      {q.isPending ? (
        <LoadingBlock rows={3} label="Conjugating" />
      ) : q.isError ? (
        <ErrorNote error={q.error} />
      ) : table && cells ? (
        <FormsTable
          key={lakara}
          dense
          className="animate-surface"
          caption={
            <span className="flex flex-wrap items-baseline gap-x-2 text-xs font-normal text-muted-foreground">
              <GrammarTerm
                term={LAKARA_LABEL[lakara]}
                className="font-devanagari text-base font-semibold text-foreground"
              />
              {LAKARAS.find((l) => l.id === lakara)!.hint}
              <GrammarTerm term={PADA_LABEL[table.pada]} className="ml-auto font-devanagari" />
            </span>
          }
          rows={PURUSHAS.map((p) => p.label)}
          cols={VACANAS.map((v) => v.label)}
          cells={cells}
          marked={lakara === w.lakara ? at : undefined}
          specFor={(ri, ci) => ({
            kind: 'tinanta',
            dhatu: w.dhatu,
            prayoga: w.prayoga,
            lakara,
            purusha: PURUSHAS[ri]!.id,
            vacana: VACANAS[ci]!.id,
            pada: table.pada
          })}
          contextFor={(ri, ci) =>
            `${lemma} · ${LAKARA_LABEL[lakara]} · ${PURUSHAS[ri]!.label} ${VACANAS[ci]!.label}`
          }
        />
      ) : (
        <p className="text-sm text-muted-foreground">No forms in this tense.</p>
      )}
    </>
  );
}
