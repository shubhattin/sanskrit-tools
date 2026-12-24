// A root's conjugation and kṛdantas, shared by the Dhātu tool (`/vidyut/dhatu`) and the site's
// dhātu pages (`/dhatu/$id`). Forms open their derivation: render inside a `DerivationProvider`.
import { useState, type ReactNode } from 'react';
import { useQuery } from '@tanstack/react-query';
import { PlusIcon, Table2Icon, XIcon } from 'lucide-react';
import { DeclensionQuickSheet } from '@/components/dict/quick-view';
import { GrammarTerm, TermInfoIcon } from '@/components/grammar/term-info';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover';
import { lookupGrammarTerm } from '@/lib/grammar-terms';
import {
  krdantaQuery,
  tinantaQuery,
  vRootQuery,
  type DhatuArgs,
  type KrdantaForm,
  type KrtGroup,
  type LingaId,
  type PadaId,
  type PrayogaId,
  type SanadiId,
  type StemArgs
} from '@/lib/vidyut/api';
import {
  LAKARAS,
  LAKARA_LABEL,
  PADA_LABEL,
  PRAYOGAS,
  PURUSHAS,
  SANADIS,
  SANADI_LABEL,
  UPASARGAS,
  VACANAS
} from '@/lib/vidyut/labels';
import { cn } from '@/lib/utils';
import { Chip, ErrorNote, LoadingBlock, SectionLabel, Segmented } from './controls';
import { FormButton } from './derivation';
import { FormsTable } from './forms-table';

/** "प्र + भू + णिच्" — what a form's derivation starts from. */
function rootLabel(stems: string[], dhatu: DhatuArgs) {
  return [
    ...(dhatu.upasargas ?? []),
    stems[0] ?? '',
    ...(dhatu.sanadi ?? []).map((s) => SANADI_LABEL[s])
  ].join(' + ');
}

/* ───────────────────────────── The Dhātupāṭha's note ───────────────────────────── */

/**
 * A root's `extra` line taken apart: `to grow · बढना · अकर्मकः · SK 2232 · LSK 506` → English and
 * Hindi meaning, transitivity (or गणसूत्रम्), numbers in the (Laghu-)Siddhāntakaumudī.
 */
export function dhatuNote(extra?: string | null) {
  const note = { en: '', hi: '', terms: [] as string[], refs: [] as string[] };
  for (const part of extra?.split(' · ') ?? []) {
    if (/^L?SK \d/.test(part)) note.refs.push(part);
    else if (lookupGrammarTerm(part)) note.terms.push(part);
    else if (!note.en && /[a-z]/i.test(part)) note.en = part;
    else note.hi = note.hi ? `${note.hi} · ${part}` : part;
  }
  return note;
}

/* ───────────────────────────── Sanādi & upasargas ───────────────────────────── */

const toggled = <T,>(list: T[], x: T) =>
  list.includes(x) ? list.filter((y) => y !== x) : [...list, x];

/** Picks the sanādi suffixes and upasargas the forms are made with (order matters for both). */
export function DhatuControlsBar({
  sanadi,
  upa,
  onSanadi,
  onUpa,
  className
}: {
  sanadi: SanadiId[];
  upa: string[];
  onSanadi: (next: SanadiId[]) => void;
  onUpa: (next: string[]) => void;
  className?: string;
}) {
  return (
    <div className={cn('flex flex-col gap-3 sm:flex-row sm:flex-wrap sm:gap-x-8', className)}>
      <ControlGroup name="Sanādi" term="सनादि">
        {SANADIS.map((s) => (
          <Chip
            key={s.id}
            on={sanadi.includes(s.id)}
            order={sanadi.length > 1 ? sanadi.indexOf(s.id) + 1 : undefined}
            title={s.hint}
            onClick={() => onSanadi(toggled(sanadi, s.id))}
          >
            {s.label}
            <span className="font-sans text-[11px] text-muted-foreground">{s.hint}</span>
          </Chip>
        ))}
      </ControlGroup>
      <ControlGroup name="Upasarga" term="उपसर्गः">
        {upa.map((u) => (
          <Chip key={u} on onClick={() => onUpa(toggled(upa, u))} title="Remove">
            {u}
            <XIcon className="size-3" aria-hidden />
          </Chip>
        ))}
        <UpasargaPicker chosen={upa} onToggle={(u) => onUpa(toggled(upa, u))} />
      </ControlGroup>
    </div>
  );
}

function ControlGroup({
  name,
  term,
  children
}: {
  name: string;
  term: string;
  children: ReactNode;
}) {
  return (
    <div role="group" aria-label={name} className="flex flex-col gap-1">
      <div className="flex items-center gap-0.5">
        <SectionLabel>{name}</SectionLabel>
        <TermInfoIcon term={term} />
      </div>
      <div className="flex flex-wrap items-center gap-1.5">{children}</div>
    </div>
  );
}

function UpasargaPicker({ chosen, onToggle }: { chosen: string[]; onToggle: (u: string) => void }) {
  return (
    <Popover>
      <PopoverTrigger render={<Button variant="outline" size="sm" className="h-7 rounded-full" />}>
        <PlusIcon aria-hidden /> Add
      </PopoverTrigger>
      <PopoverContent align="start" className="w-72">
        <p className="text-xs text-muted-foreground">
          Pick in order: the first is outermost (उप + सम् + गम्).
        </p>
        <div className="flex flex-wrap gap-1.5">
          {UPASARGAS.map((u) => (
            <Chip
              key={u}
              on={chosen.includes(u)}
              order={chosen.includes(u) ? chosen.indexOf(u) + 1 : undefined}
              onClick={() => onToggle(u)}
            >
              {u}
            </Chip>
          ))}
        </div>
      </PopoverContent>
    </Popover>
  );
}

/* ───────────────────────────── Tiṅanta ───────────────────────────── */

/** The ten lakāras of a root in one prayoga and pada. */
export function DhatuConjugations({
  dhatu,
  prayoga,
  onPrayoga
}: {
  dhatu: DhatuArgs;
  prayoga: PrayogaId;
  onPrayoga: (p: PrayogaId) => void;
}) {
  const q = useQuery(tinantaQuery(dhatu, prayoga));
  const [padaPick, setPadaPick] = useState<PadaId | null>(null);
  const tables = q.data?.tables ?? [];
  const pada = tables.find((t) => t.pada === padaPick) ?? tables[0];
  const base = q.data ? rootLabel([q.data.root.roots[0] ?? ''], dhatu) : '';
  const derived = !!(dhatu.sanadi?.length || dhatu.upasargas?.length);

  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
        <div className="flex items-center gap-0.5">
          <Segmented
            label="Prayoga"
            value={prayoga}
            onChange={onPrayoga}
            options={PRAYOGAS.map((p) => ({
              id: p.id,
              label: (
                <>
                  <span className="font-devanagari">{p.label}</span>{' '}
                  <span className="text-[11px] font-normal text-muted-foreground max-sm:hidden">
                    {p.hint}
                  </span>
                </>
              ),
              hint: p.hint
            }))}
          />
          <TermInfoIcon term={PRAYOGAS.find((p) => p.id === prayoga)!.label} />
        </div>
        {tables.length > 1 && pada ? (
          <div className="flex items-center gap-0.5">
            <Segmented
              label="Pada"
              value={pada.pada}
              onChange={setPadaPick}
              options={tables.map((t) => ({
                id: t.pada,
                label: <span className="font-devanagari">{PADA_LABEL[t.pada]}</span>
              }))}
            />
            <TermInfoIcon term={PADA_LABEL[pada.pada]} />
          </div>
        ) : pada ? (
          <Badge variant="outline" className="h-6 font-devanagari">
            <GrammarTerm term={PADA_LABEL[pada.pada]} />
          </Badge>
        ) : null}
        {derived && q.data?.stems.length ? (
          <span className="font-devanagari text-sm text-muted-foreground">
            {base} →{' '}
            {q.data.stems.map((s, i) => (
              <span key={s}>
                {i > 0 ? ' / ' : ''}
                <FormButton
                  form={s}
                  spec={{ kind: 'dhatu', dhatu }}
                  context={base}
                  className="text-base text-foreground"
                />
              </span>
            ))}
          </span>
        ) : null}
      </div>
      {q.isPending ? (
        <LoadingBlock rows={4} label="Conjugating" />
      ) : q.isError ? (
        <ErrorNote error={q.error} />
      ) : pada ? (
        <div
          key={`${prayoga}-${pada.pada}`}
          className="animate-surface grid grid-cols-1 gap-x-4 gap-y-5 md:grid-cols-2 xl:grid-cols-3"
        >
          {pada.lakaras.map((l) => (
            <FormsTable
              key={l.lakara}
              dense
              caption={
                <span className="flex items-baseline gap-2 px-0.5">
                  <GrammarTerm
                    term={LAKARA_LABEL[l.lakara]}
                    className="font-devanagari text-base"
                  />
                  <span className="text-xs font-normal text-muted-foreground">
                    {LAKARAS.find((x) => x.id === l.lakara)?.hint}
                  </span>
                </span>
              }
              rows={PURUSHAS.map((p) => p.label.replace('पुरुषः', ''))}
              cols={VACANAS.map((v) => v.label.replace('वचनम्', ''))}
              cells={l.forms}
              specFor={(ri, ci) => ({
                kind: 'tinanta',
                dhatu,
                prayoga,
                lakara: l.lakara,
                purusha: PURUSHAS[ri]!.id,
                vacana: VACANAS[ci]!.id,
                pada: pada.pada
              })}
              contextFor={(ri, ci) =>
                `${base} · ${LAKARA_LABEL[l.lakara]} · ${PURUSHAS[ri]!.label} ${VACANAS[ci]!.label}`
              }
            />
          ))}
        </div>
      ) : (
        <p className="text-sm text-muted-foreground">No forms in this prayoga.</p>
      )}
    </div>
  );
}

/* ───────────────────────────── Declension in place ───────────────────────────── */

interface DeclensionPick {
  stem: StemArgs;
  label?: string;
  /** Gender shown first. */
  linga?: LingaId;
  /** The genders it has; all three by default. */
  lingas?: LingaId[];
}

/** One declension sheet for a list of stems: render `sheet`, call `decline` from its rows. */
export function useDeclensionSheet() {
  const [pick, setPick] = useState<DeclensionPick | null>(null);
  // Apart from `pick`, so the sheet keeps its heading while it slides out.
  const [open, setOpen] = useState(false);
  return {
    decline: (p: DeclensionPick) => {
      setPick(p);
      setOpen(true);
    },
    sheet: (
      <DeclensionQuickSheet
        stem={pick?.stem ?? null}
        label={pick?.label}
        defaultLinga={pick?.linga}
        lingas={pick?.lingas}
        open={open}
        onOpenChange={setOpen}
      />
    )
  };
}

export function DeclineButton({ onClick, className }: { onClick: () => void; className?: string }) {
  return (
    <Button
      variant="ghost"
      size="xs"
      onClick={onClick}
      title="Show the declension"
      className={cn('shrink-0 text-muted-foreground hover:text-primary', className)}
    >
      <Table2Icon aria-hidden /> Decline
    </Button>
  );
}

/* ───────────────────────────── Kṛdanta ───────────────────────────── */

/** `शानच् (कर्मणि)`, `शतृ (लृट्)`: the suffix with what sets it apart from its plain use. */
function krtTitle(k: KrdantaForm) {
  const extra = [k.lakara === 'lrt' ? 'लृट्' : null, k.prayoga === 'karmani' ? 'कर्मणि' : null].filter(
    Boolean
  );
  return extra.length ? `${k.label} (${extra.join(', ')})` : k.label;
}

/** The kṛt suffix explained. Its name alone can also be a class sign (श, उ): not explained then. */
function KrtName({ k }: { k: KrdantaForm }) {
  const title = krtTitle(k);
  const term = [title, k.label].find((t) => lookupGrammarTerm(t)?.category.startsWith('Kṛt'));
  return term ? <GrammarTerm term={term} label={title} /> : <span>{title}</span>;
}

const krtStem = (dhatu: DhatuArgs, k: KrdantaForm): StemArgs => ({
  kind: 'krdanta',
  dhatu,
  krt: k.krt,
  lakara: k.lakara ?? null,
  prayoga: k.prayoga ?? null
});

/** Participles, gerundives, indeclinables and nouns made from a root. */
export function DhatuKrdantas({ dhatu }: { dhatu: DhatuArgs }) {
  const q = useQuery(krdantaQuery(dhatu));
  const root = useQuery(vRootQuery(dhatu.code));
  const { decline, sheet } = useDeclensionSheet();
  const base = rootLabel(root.data?.root.roots ?? [], dhatu);
  if (q.isPending) return <LoadingBlock rows={5} label="Deriving kṛdantas" />;
  if (q.isError) return <ErrorNote error={q.error} />;

  return (
    <div className="animate-surface grid grid-cols-1 items-start gap-4 lg:grid-cols-2">
      {q.data.map((g) => (
        <KrtGroupCard key={g.key} group={g} dhatu={dhatu} base={base} onDecline={decline} />
      ))}
      {sheet}
    </div>
  );
}

/** Rows of the long "other" group before it is opened. */
const OTHER_LIMIT = 6;

function KrtGroupCard({
  group: g,
  dhatu,
  base,
  onDecline
}: {
  group: KrtGroup;
  dhatu: DhatuArgs;
  base: string;
  onDecline: (p: DeclensionPick) => void;
}) {
  const [showAll, setShowAll] = useState(false);
  const other = g.key === 'other';
  const long = other && g.items.length > OTHER_LIMIT;
  const items = long && !showAll ? g.items.slice(0, OTHER_LIMIT) : g.items;
  return (
    <section
      className={cn('overflow-hidden rounded-xl border bg-card', other && 'lg:col-span-2')}
      aria-label={g.label}
    >
      <h3 className="flex items-center gap-2 border-b bg-muted/40 px-4 py-2 text-sm font-semibold">
        {g.label}
        <span className="text-xs font-normal text-muted-foreground tabular-nums">
          {g.items.length}
        </span>
      </h3>
      <ul className={cn('divide-y', other && 'lg:grid lg:grid-cols-2 lg:divide-y-0')}>
        {items.map((k) => {
          const stem = krtStem(dhatu, k);
          return (
            <li
              key={`${k.krt}-${k.lakara ?? ''}-${k.prayoga ?? ''}`}
              className={cn(
                'flex items-center gap-x-3 px-4 py-2 transition-colors hover:bg-primary/5',
                other && 'lg:border-b'
              )}
            >
              <span className="w-32 shrink-0">
                <span className="font-devanagari font-medium">
                  <KrtName k={k} />
                </span>
                {k.gloss ? (
                  <span className="mt-0.5 block text-[11px] leading-tight text-muted-foreground">
                    {k.gloss}
                  </span>
                ) : null}
              </span>
              <span className="flex min-w-0 flex-1 flex-wrap gap-x-3 gap-y-0.5">
                {k.forms.map((f) => (
                  <FormButton
                    key={f}
                    form={f}
                    spec={{ kind: 'stem', stem }}
                    context={`${base} + ${k.label}`}
                    className="text-lg leading-snug"
                  />
                ))}
              </span>
              {k.lingas.length > 0 ? (
                <DeclineButton
                  onClick={() =>
                    onDecline({
                      stem,
                      label: k.forms.join(' / '),
                      linga: k.lingas[0],
                      lingas: k.lingas
                    })
                  }
                />
              ) : k.avyaya ? (
                <GrammarTerm
                  term="अव्ययम्"
                  className="shrink-0 font-devanagari text-xs text-muted-foreground"
                />
              ) : null}
            </li>
          );
        })}
      </ul>
      {long ? (
        <Button variant="ghost" size="sm" className="m-1.5" onClick={() => setShowAll((v) => !v)}>
          {showAll ? 'Show fewer' : `Show all ${g.items.length}`}
        </Button>
      ) : null}
    </section>
  );
}
