// A root's conjugation and kṛdantas in the preview dialog: the Dhātu tool's tables, with the root's
// name, gaṇa and code above them. Loaded when one is first opened.
import { useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import { GrammarTerm, TermInfoIcon } from '@/components/grammar/term-info';
import { Badge } from '@/components/ui/badge';
import { DialogDescription, DialogHeader, DialogTitle } from '@/components/ui/dialog';
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs';
import { ErrorNote, LoadingBlock } from '@/components/vidyut/controls';
import { DerivationProvider } from '@/components/vidyut/derivation';
import { DhatuConjugations, DhatuKrdantas } from '@/components/vidyut/dhatu-forms';
import type { SiteTarget } from '@/lib/site-links';
import { vRootQuery, type PrayogaId } from '@/lib/vidyut/api';
import { GANAS, SANADI_LABEL, devaNum } from '@/lib/vidyut/labels';

type Target = Extract<SiteTarget, { kind: 'conjugation' }>;

export default function ConjugationView({ target }: { target: Target }) {
  const { dhatu } = target;
  const root = useQuery(vRootQuery(dhatu.code));
  const [prayoga, setPrayoga] = useState<PrayogaId>(target.prayoga ?? 'kartari');
  const [tab, setTab] = useState<'tin' | 'krt'>(target.krt ? 'krt' : 'tin');

  if (root.isPending)
    return (
      <>
        <DialogTitle className="sr-only">Root {dhatu.code}</DialogTitle>
        <LoadingBlock rows={4} label="Loading root" />
      </>
    );
  if (root.isError)
    return (
      <>
        <DialogTitle>Root {dhatu.code}</DialogTitle>
        <ErrorNote error={root.error} />
      </>
    );
  const r = root.data.root;
  const gana = GANAS[r.gana - 1]!;
  const derived = [
    ...(dhatu.upasargas ?? []).map((u) => `${u}-`),
    ...(dhatu.sanadi ?? []).map((s) => SANADI_LABEL[s])
  ];

  return (
    // The derivation sheet a form opens must stack on this dialog.
    <DerivationProvider>
      <DialogHeader className="gap-1.5">
        <div className="flex flex-wrap items-baseline gap-x-3 gap-y-1">
          <DialogTitle className="deva-display text-2xl sm:text-3xl">{r.aupadeshika}</DialogTitle>
          <span className="font-devanagari text-base text-muted-foreground">
            {r.roots.join(' / ')} · {r.artha}
          </span>
        </div>
        <DialogDescription render={<div />} className="flex flex-wrap items-center gap-1.5">
          <Badge variant="secondary" className="h-6 font-devanagari">
            <GrammarTerm term={gana} label={`${devaNum(r.gana)} · ${gana}`} side="bottom" />
          </Badge>
          {derived.length ? (
            <Badge variant="outline" className="h-6 font-devanagari">
              {derived.join(' ')}
            </Badge>
          ) : null}
          <span className="font-mono text-xs tabular-nums">{r.code}</span>
        </DialogDescription>
      </DialogHeader>
      <Tabs value={tab} onValueChange={(v) => setTab(v === 'krt' ? 'krt' : 'tin')}>
        <div className="flex items-center gap-1">
          <TabsList>
            <TabsTrigger value="tin" className="px-3">
              Conjugation <span className="font-devanagari text-xs">तिङन्तम्</span>
            </TabsTrigger>
            <TabsTrigger value="krt" className="px-3">
              Kṛdanta <span className="font-devanagari text-xs">कृदन्तम्</span>
            </TabsTrigger>
          </TabsList>
          <TermInfoIcon term={tab === 'krt' ? 'कृदन्तम्' : 'तिङन्तम्'} />
        </div>
        <TabsContent value="tin" className="animate-surface pt-2">
          <DhatuConjugations dhatu={dhatu} prayoga={prayoga} onPrayoga={setPrayoga} />
        </TabsContent>
        <TabsContent value="krt" className="animate-surface pt-2">
          <DhatuKrdantas dhatu={dhatu} />
        </TabsContent>
      </Tabs>
    </DerivationProvider>
  );
}
