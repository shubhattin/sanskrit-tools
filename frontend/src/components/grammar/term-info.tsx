import type { ComponentProps, KeyboardEvent, MouseEvent, ReactNode } from 'react';
import { createLink } from '@tanstack/react-router';
import { ExternalLinkIcon, InfoIcon } from 'lucide-react';
import { buttonVariants } from '@/components/ui/button';
import {
  Popover,
  PopoverContent,
  PopoverDescription,
  PopoverTitle,
  PopoverTrigger
} from '@/components/ui/popover';
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip';
import { lookupGrammarTerm, type GrammarTermInfo } from '@/lib/grammar-terms';
import { cn } from '@/lib/utils';

type Side = 'top' | 'bottom' | 'left' | 'right';

/** Keeps a click for the popover: no parent row handler, no navigation of a link around it. */
const keepClick = (e: MouseEvent) => {
  e.stopPropagation();
  e.preventDefault();
};
const keepKeys = (e: KeyboardEvent) => {
  if (e.key === 'Enter' || e.key === ' ') e.stopPropagation();
};

function TermCard({ info, side }: { info: GrammarTermInfo; side: Side }) {
  return (
    <PopoverContent
      side={side}
      sideOffset={6}
      // React events bubble through the portal: a click in here is not a click on the row either.
      onClick={(e) => e.stopPropagation()}
      className="glass-surface w-[min(20rem,calc(100vw-1.5rem))] gap-0 overflow-hidden rounded-xl p-0 text-left font-sans font-normal tracking-normal whitespace-normal normal-case"
    >
      <div className="flex flex-wrap items-baseline gap-x-2 gap-y-1 border-b bg-linear-to-br from-primary/10 via-transparent to-saffron/10 px-3.5 py-2.5">
        <PopoverTitle className="font-devanagari text-lg leading-snug font-bold">
          {info.sa}
        </PopoverTitle>
        {info.iast ? (
          <span lang="sa-Latn" className="text-xs text-muted-foreground italic">
            {info.iast}
          </span>
        ) : null}
        <span className="ml-auto self-center rounded-full bg-primary/10 px-2 py-0.5 text-[11px] font-medium whitespace-nowrap text-primary">
          {info.category}
        </span>
      </div>
      <PopoverDescription
        render={<dl />}
        className="grid grid-cols-[auto_1fr] items-baseline gap-x-3 gap-y-1.5 px-3.5 py-3 text-foreground"
      >
        <LangRow tag="EN" lang="en">
          {info.en}
        </LangRow>
        <LangRow tag="हिन्दी" lang="hi" className="font-devanagari">
          {info.hi}
        </LangRow>
      </PopoverDescription>
      {info.note ? (
        <p
          lang="en"
          className="border-t bg-muted/40 px-3.5 py-2 text-xs leading-relaxed text-muted-foreground"
        >
          {info.note}
        </p>
      ) : null}
    </PopoverContent>
  );
}

function LangRow({
  tag,
  lang,
  className,
  children
}: {
  tag: string;
  lang: string;
  className?: string;
  children: ReactNode;
}) {
  return (
    <>
      <dt
        className={cn(
          'rounded-md bg-muted px-1.5 py-0.5 text-center text-[11px] leading-snug font-semibold text-muted-foreground',
          className
        )}
      >
        {tag}
      </dt>
      <dd lang={lang} className={cn('min-w-0 text-sm leading-snug', className)}>
        {children}
      </dd>
    </>
  );
}

/**
 * A Sanskrit grammatical term that opens its English + Hindi meaning on click. Terms missing from
 * the glossary come out as plain text, so it is safe around any label. It is a button: never put
 * it inside another button or a tab (use `TermInfoIcon` beside those).
 */
export function GrammarTerm({
  term,
  label,
  showIcon = false,
  className,
  side = 'top'
}: {
  /** What to look up (`प्रथमा`, `प्रथम॰`, `P`, `गणः १`, `Adhyāya`). */
  term: string;
  /** What to show; the term itself by default. */
  label?: ReactNode;
  showIcon?: boolean;
  className?: string;
  side?: Side;
}) {
  const info = lookupGrammarTerm(term);
  if (!info) return <span className={className}>{label ?? term}</span>;
  return (
    <Popover>
      <PopoverTrigger
        render={
          <button
            type="button"
            onClick={keepClick}
            onKeyDown={keepKeys}
            className={cn('term-trigger [text-align:inherit]', className)}
          />
        }
      >
        {label ?? term}
        {showIcon ? (
          <InfoIcon className="ml-1 inline size-3 align-[-0.05em] opacity-60" aria-hidden />
        ) : null}
      </PopoverTrigger>
      <TermCard info={info} side={side} />
    </Popover>
  );
}

/**
 * The same popover behind a small ⓘ, for a term already shown by a tab, a heading or a badge.
 * Place it beside that element, not inside. Renders nothing for an unknown term.
 */
export function TermInfoIcon({
  term,
  className,
  side = 'top'
}: {
  term: string;
  className?: string;
  side?: Side;
}) {
  const info = lookupGrammarTerm(term);
  if (!info) return null;
  return (
    <Popover>
      <PopoverTrigger
        render={
          <button
            type="button"
            onClick={keepClick}
            onKeyDown={keepKeys}
            aria-label={`What ${info.iast ?? info.sa} means`}
            className={cn(
              'inline-grid size-6 shrink-0 cursor-help place-items-center rounded-full align-middle text-muted-foreground/75 transition-colors hover:bg-primary/10 hover:text-primary focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none data-popup-open:bg-primary/10 data-popup-open:text-primary',
              className
            )}
          />
        }
      >
        <InfoIcon className="size-3.5" aria-hidden />
      </PopoverTrigger>
      <TermCard info={info} side={side} />
    </Popover>
  );
}

type NewTabAnchorProps = Omit<ComponentProps<'a'>, 'children' | 'target' | 'rel'> & {
  /** Tooltip and accessible name. */
  label?: string;
};

function NewTabAnchor({
  label = 'Open in new tab',
  className,
  onClick,
  // `createLink` always passes `children` (undefined here), which would replace the icon.
  children: _children,
  ...props
}: NewTabAnchorProps & { children?: ReactNode }) {
  return (
    <Tooltip>
      <TooltipTrigger
        render={
          <a
            {...props}
            target="_blank"
            rel="noopener noreferrer"
            aria-label={label}
            onClick={(e) => {
              e.stopPropagation();
              onClick?.(e);
            }}
            className={cn(
              buttonVariants({ variant: 'ghost', size: 'icon-sm' }),
              'text-muted-foreground hover:text-primary',
              className
            )}
          />
        }
      >
        <ExternalLinkIcon className="size-3.5" aria-hidden />
      </TooltipTrigger>
      <TooltipContent>{label}</TooltipContent>
    </Tooltip>
  );
}

/** Ghost icon link that opens a URL in a new tab. For the site's own pages: `NewTabRouteIcon`. */
export function NewTabLinkIcon({
  href,
  label,
  className
}: {
  href: string;
  label?: string;
  className?: string;
}) {
  return <NewTabAnchor href={href} label={label} className={className} />;
}

/**
 * `NewTabLinkIcon` for a route, typed like `<Link>`:
 * `<NewTabRouteIcon to="/sutra/$id" params={{ id }} label="Open sūtra page in new tab" />`.
 */
export const NewTabRouteIcon = createLink(NewTabAnchor);
