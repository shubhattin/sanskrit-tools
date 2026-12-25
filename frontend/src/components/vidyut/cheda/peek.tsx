// Under a passage of the text as written: a quiet strip of buttons that open its पदच्छेदः, खण्डान्वयः or
// table right there, and ask the AI for more. What is open lights up its words in the verse above.
import type { ReactNode } from 'react';
import {
  LanguagesIcon,
  ListTreeIcon,
  RotateCcwIcon,
  TableIcon,
  TextSelectIcon,
  type LucideIcon
} from 'lucide-react';
import { Button } from '@/components/ui/button';
import { cn } from '@/lib/utils';
import { Outline } from './outline';
import { PadaView } from './pada-view';
import type { Peek, Shared } from './passage';
import { WordTable } from './word-table';

const PEEKS: { id: Peek; icon: LucideIcon; label: string; hint: string }[] = [
  { id: 'padas', icon: TextSelectIcon, label: 'पदच्छेदः', hint: 'word by word' },
  { id: 'outline', icon: ListTreeIcon, label: 'खण्डान्वयः', hint: 'from the main verb down' },
  { id: 'table', icon: TableIcon, label: 'Table', hint: 'every word in a row' }
];

const panelId = (passage: number) => `passage-${passage}-peek`;

export function PeekStrip({ peek, ...p }: Shared) {
  const { index } = p.passage;
  const toggle = (to: Peek) => {
    p.onPeek(index, peek === to ? null : to);
    if (to === 'outline' && peek !== to && !p.outline && !p.outlining) p.onOutline?.(index);
  };
  const shown = PEEKS.filter((k) => k.id !== 'outline' || p.onOutline || p.outline);
  const canTranslate = p.onTranslate && !p.translation && !p.translating;
  return (
    <div
      className={cn(
        '-my-1 -ml-1.5 flex items-center gap-0.5 transition-opacity duration-200',
        !peek &&
          '[@media(hover:hover)]:opacity-55 [@media(hover:hover)]:group-focus-within/passage:opacity-100 [@media(hover:hover)]:group-hover/passage:opacity-100'
      )}
    >
      {shown.map(({ id, icon: Icon, label, hint }) => (
        <Button
          key={id}
          variant="ghost"
          size="icon-sm"
          aria-label={`${label}, ${hint}`}
          title={`${label}: ${hint}`}
          aria-expanded={peek === id}
          aria-controls={peek === id ? panelId(index) : undefined}
          onClick={() => toggle(id)}
          className="text-muted-foreground aria-expanded:bg-primary/12 aria-expanded:text-primary"
        >
          <Icon aria-hidden />
        </Button>
      ))}
      {canTranslate || p.onReread ? (
        <span aria-hidden className="mx-1 h-3.5 w-px bg-border" />
      ) : null}
      {canTranslate ? (
        <Action label="Translate this passage" onClick={() => p.onTranslate!(index)}>
          <LanguagesIcon aria-hidden />
        </Action>
      ) : null}
      {p.onReread ? (
        <Action
          label="Re-read: ask the AI anew about this passage"
          onClick={() => p.onReread!(index)}
        >
          <RotateCcwIcon aria-hidden />
        </Action>
      ) : null}
    </div>
  );
}

function Action({
  label,
  onClick,
  children
}: {
  label: string;
  onClick: () => void;
  children: ReactNode;
}) {
  return (
    <Button
      variant="ghost"
      size="icon-sm"
      aria-label={label}
      title={label}
      onClick={onClick}
      className="text-muted-foreground"
    >
      {children}
    </Button>
  );
}

export function PeekPanel({ peek, ...p }: Shared & { peek: Peek }) {
  return (
    <div
      key={peek}
      id={panelId(p.passage.index)}
      role="group"
      aria-label={PEEKS.find((k) => k.id === peek)!.label}
      className="animate-surface min-w-0"
    >
      {peek === 'padas' ? (
        // In the text's order: the prose order stands above already.
        <PadaView {...p} order="text" small />
      ) : peek === 'outline' ? (
        <Outline {...p} />
      ) : (
        <WordTable {...p} />
      )}
    </div>
  );
}
