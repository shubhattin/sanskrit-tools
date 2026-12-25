import type { ReactNode } from 'react';
import { LightbulbIcon } from 'lucide-react';
import { Button } from '@/components/ui/button';
import {
  Popover,
  PopoverContent,
  PopoverDescription,
  PopoverHeader,
  PopoverTitle,
  PopoverTrigger
} from '@/components/ui/popover';
import { Pattern } from './pattern';

function Code({ children }: { children: ReactNode }) {
  return (
    <code className="rounded-md bg-muted px-1.5 py-0.5 font-devanagari text-[11px] font-semibold whitespace-nowrap text-foreground">
      {children}
    </code>
  );
}

function Tip({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="flex flex-col gap-1">
      <h3 className="text-xs font-semibold text-foreground">{title}</h3>
      <div className="text-xs leading-relaxed text-muted-foreground">{children}</div>
    </section>
  );
}

/** What can be asked in a Poetry chat, and how patterns are written. */
export function PoetryInfoPopover({ iconOnly = false }: { iconOnly?: boolean }) {
  return (
    <Popover>
      <PopoverTrigger
        render={
          <Button
            variant="ghost"
            size={iconOnly ? 'icon-sm' : 'sm'}
            type="button"
            aria-label="Poetry tips"
            title="Poetry tips"
            className="shrink-0 text-muted-foreground"
          />
        }
      >
        <LightbulbIcon className="text-saffron" aria-hidden />
        {iconOnly ? null : <span className="max-sm:hidden">Tips</span>}
      </PopoverTrigger>
      <PopoverContent
        align="start"
        collisionPadding={12}
        className="max-h-(--available-height) w-[min(24rem,calc(100vw-1.5rem))] gap-3 overflow-y-auto rounded-xl p-4"
      >
        <PopoverHeader>
          <PopoverTitle className="font-semibold">Poetry tips</PopoverTitle>
          <PopoverDescription className="text-xs leading-relaxed">
            Every word and line is verified by vidyut-chandas before it is shown.
          </PopoverDescription>
        </PopoverHeader>

        <Tip title="Writing a pattern">
          <ul className="flex flex-col gap-1.5">
            <li className="flex flex-wrap items-center gap-1.5">
              <Code>_ _ . _ _ .</Code>
              <Code>G G L G G L</Code>
              <Code>
                <Pattern text="— — ⏑ — — ⏑" />
              </Code>
            </li>
            <li>
              gaṇas <Code>त त</Code>, and <Code>?</Code> where either weight will do
            </li>
          </ul>
        </Tip>

        <Tip title="What to ask for">
          <ul className="flex flex-col gap-1">
            <li>
              <b className="font-semibold text-foreground">Single words</b>: “Viṣṇu epithet matching{' '}
              <Code>_ _ . _ _ .</Code>”
            </li>
            <li>
              <b className="font-semibold text-foreground">Word swaps</b> in a pāda, keeping its
              meter
            </li>
            <li>
              <b className="font-semibold text-foreground">Full ślokas</b>: polish, rephrase or fix
              the meter
            </li>
            <li>
              <b className="font-semibold text-foreground">Several requests</b> in one message
            </li>
          </ul>
        </Tip>

        <Tip title="Forms and style">
          Words come as bare stems (<i>prātipadika</i> / <i>sambodhana</i>) unless you name a{' '}
          <i>vibhakti</i> or <i>vacana</i>, or give the verse they go in. Just say so in the chat:
          “in dvitīyā ekavacana”, “avoid conjunct starts”, “more Vaiṣṇava tone”.
        </Tip>
      </PopoverContent>
    </Popover>
  );
}
