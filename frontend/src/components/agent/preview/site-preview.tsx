// Everything the agent links to opens over the chat, never instead of it: a dictionary entry, a
// sūtra, a root or a declension in a popover beside the link (in a dialog on a small screen), an
// inflection table or a conjugation in a dialog, a text read word by word in the Cheda dialog.
// Ctrl / ⌘ / middle click still opens the page in a new tab; pages with no preview always do.
import {
  Suspense,
  createContext,
  lazy,
  useCallback,
  useContext,
  useState,
  type ComponentProps,
  type MouseEvent,
  type ReactNode
} from 'react';
import { useQuery } from '@tanstack/react-query';
import { ScanTextIcon, XIcon } from 'lucide-react';
import {
  useDeclensionView,
  useDhatuView,
  useEntryView,
  useLast,
  useSearchInNewTab,
  useSutraView,
  type QuickView
} from '@/components/dict/quick-view';
import { ParadigmDialog } from '@/components/dict/paradigm';
import { NewTabLinkIcon } from '@/components/grammar/term-info';
import { Button } from '@/components/ui/button';
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle
} from '@/components/ui/dialog';
import { Popover, PopoverContent, PopoverDescription, PopoverTitle } from '@/components/ui/popover';
import { LoadingBlock } from '@/components/vidyut/controls';
import { paradigmQuery } from '@/lib/api/client';
import { parseSiteHref, sanskritWords, siteHref, type SiteTarget } from '@/lib/site-links';
import { useMedia } from '@/lib/use-media';
import type { LingaId } from '@/lib/vidyut/api';
import { cn } from '@/lib/utils';

const ConjugationView = lazy(() => import('./conjugation-view'));
const ChedaEmbed = lazy(() => import('@/components/vidyut/cheda/cheda-embed'));

type Show = (target: SiteTarget, anchor: HTMLElement | null) => void;

const PreviewContext = createContext<Show | null>(null);

/** Opens a target over the page; null outside a `SitePreviewProvider`. */
export function useSitePreview(): Show | null {
  return useContext(PreviewContext);
}

interface Opened {
  target: SiteTarget;
  /** The link it opened from; a popover stands beside it. */
  anchor: HTMLElement | null;
  /** A new one each time, so a view starts afresh (its gender, its tab). */
  key: number;
}

const same = (a: SiteTarget, b: SiteTarget) => siteHref(a) === siteHref(b);

export function SitePreviewProvider({ children }: { children: ReactNode }) {
  const [opened, setOpened] = useState<Opened | null>(null);
  // The same link again closes its popover.
  const show = useCallback<Show>(
    (target, anchor) =>
      setOpened((o) =>
        o && anchor && o.anchor === anchor && same(o.target, target)
          ? null
          : { target, anchor, key: (o?.key ?? 0) + 1 }
      ),
    []
  );
  const close = useCallback(() => setOpened(null), []);
  return (
    <PreviewContext.Provider value={show}>
      {children}
      <PreviewHost opened={opened} onClose={close} />
    </PreviewContext.Provider>
  );
}

/* ───────────────────────────── Links ───────────────────────────── */

const plainClick = (e: MouseEvent) =>
  !e.defaultPrevented && e.button === 0 && !e.metaKey && !e.ctrlKey && !e.shiftKey && !e.altKey;

/**
 * A link to the site (`/entry/12`, a tool's `page`) or the web. What can be previewed opens over the
 * chat; other pages of the site and the web open in a new tab.
 */
export function SiteLink({
  to,
  onClick,
  children,
  ...props
}: Omit<ComponentProps<'a'>, 'href' | 'target'> & { to: string | SiteTarget }) {
  const show = useSitePreview();
  const target = typeof to === 'string' ? parseSiteHref(to) : to;
  if (!target || target.kind === 'page' || !show) {
    const href = target ? siteHref(target) : (to as string);
    return (
      <a {...props} href={href} target="_blank" rel="noopener noreferrer" onClick={onClick}>
        {children}
      </a>
    );
  }
  return (
    <a
      {...props}
      href={siteHref(target)}
      data-site-link=""
      aria-haspopup="dialog"
      onClick={(e) => {
        onClick?.(e);
        if (!plainClick(e)) return;
        e.preventDefault();
        e.stopPropagation();
        show(target, e.currentTarget);
      }}
    >
      {children}
    </a>
  );
}

/** An icon button that reads a Sanskrit text word by word (Cheda) in a dialog. */
export function ChedaButton({
  text,
  className,
  label = 'Read word by word (Cheda)'
}: {
  text: string;
  className?: string;
  label?: string;
}) {
  const show = useSitePreview();
  if (!show || sanskritWords(text) === 0) return null;
  return (
    <Button
      variant="ghost"
      size="icon-xs"
      type="button"
      aria-label={label}
      title={label}
      aria-haspopup="dialog"
      className={cn('text-muted-foreground hover:text-primary', className)}
      onClick={(e) => {
        e.stopPropagation();
        show({ kind: 'cheda', text: text.trim() }, null);
      }}
    >
      <ScanTextIcon />
    </Button>
  );
}

/* ───────────────────────────── Host ───────────────────────────── */

/** No room for a popover beside the link: a phone, or a short window. */
const COMPACT = '(max-width: 639.98px), (max-height: 559.98px)';

type Surface = 'popover' | 'dialog' | 'paradigm' | 'conjugation' | 'cheda';

function surfaceOf(target: SiteTarget, roomy: boolean): Surface | null {
  switch (target.kind) {
    case 'entry':
    case 'sutra':
    case 'dhatu':
    case 'nama':
      return roomy ? 'popover' : 'dialog';
    case 'paradigm':
      return 'paradigm';
    case 'conjugation':
      return 'conjugation';
    case 'cheda':
      return 'cheda';
    case 'page':
      return null;
  }
}

function PreviewHost({ opened, onClose }: { opened: Opened | null; onClose: () => void }) {
  const compact = useMedia(COMPACT);
  const surface = opened ? surfaceOf(opened.target, !compact && !!opened.anchor) : null;
  const on = (s: Surface) => (surface === s ? opened : null);
  return (
    <>
      <PeekPopover opened={on('popover')} onClose={onClose} />
      <PeekDialog opened={on('dialog')} onClose={onClose} />
      <ParadigmPeek opened={on('paradigm')} onClose={onClose} />
      <ConjugationDialog opened={on('conjugation')} onClose={onClose} />
      <ChedaDialog opened={on('cheda')} onClose={onClose} />
    </>
  );
}

/** The view of an entry, sūtra, root or declension, laid out by `frame`. */
function SmallView({
  target,
  enabled,
  frame
}: {
  target: SiteTarget;
  enabled: boolean;
  frame: (view: QuickView) => ReactNode;
}) {
  switch (target.kind) {
    case 'entry':
      return <EntryView id={target.id} enabled={enabled} frame={frame} />;
    case 'sutra':
      return <SutraView id={target.id} enabled={enabled} frame={frame} />;
    case 'dhatu':
      return <DhatuView id={target.id} enabled={enabled} frame={frame} />;
    case 'nama':
      return (
        <DeclensionView stem={target.stem} linga={target.linga} enabled={enabled} frame={frame} />
      );
    default:
      return null;
  }
}

type Framed = { enabled: boolean; frame: (view: QuickView) => ReactNode };

function EntryView({ id, enabled, frame }: Framed & { id: number }) {
  return frame(useEntryView(id, enabled));
}
function SutraView({ id, enabled, frame }: Framed & { id: string }) {
  return frame(useSutraView(id, enabled));
}
function DhatuView({ id, enabled, frame }: Framed & { id: number }) {
  return frame(useDhatuView(id, enabled));
}
function DeclensionView({
  stem,
  linga,
  enabled,
  frame
}: Framed & { stem: string; linga?: LingaId }) {
  return frame(useDeclensionView({ stem: { kind: 'basic', stem }, defaultLinga: linga }, enabled));
}

/** Badges and the line above the title, when there are any. */
function TopLine({
  view,
  Description
}: {
  view: QuickView;
  Description: typeof PopoverDescription;
}) {
  if (!view.badges && !view.description) return null;
  return (
    <div className="flex min-h-5 flex-wrap items-center gap-1.5">
      {view.badges}
      {view.description ? (
        <Description className="text-xs" render={<div />}>
          {view.description}
        </Description>
      ) : null}
    </div>
  );
}

/** Beside the link, as far as the window allows; it scrolls when the text is long. */
function PeekPopover({ opened, onClose }: { opened: Opened | null; onClose: () => void }) {
  const last = useLast(opened);
  const onClickCapture = useSearchInNewTab();
  return (
    <Popover
      open={!!opened}
      onOpenChange={(open, details) => {
        if (open) return;
        // A click on another link moves the popover there; it does not close it first.
        const { reason, event: e } = details;
        const to = 'relatedTarget' in e ? (e.relatedTarget as Element | null) : null;
        if (reason === 'outside-press' && isSiteLink(e.target)) return;
        if (reason === 'focus-out' && isSiteLink(to)) return;
        onClose();
      }}
    >
      <PopoverContent
        anchor={last?.anchor}
        side="bottom"
        align="start"
        sideOffset={6}
        collisionPadding={12}
        finalFocus={(type) => (type === 'keyboard' ? (last?.anchor ?? true) : false)}
        className="surface-raised max-h-[min(var(--available-height),34rem)] w-[min(32rem,calc(100vw-1.5rem))] gap-0 overflow-hidden rounded-2xl p-0"
      >
        {last ? (
          <SmallView
            key={last.key}
            target={last.target}
            enabled={!!opened}
            frame={(view) => (
              <>
                <div className="flex shrink-0 items-start gap-2 border-b bg-linear-to-br from-primary/10 via-transparent to-saffron/10 px-3.5 py-2.5">
                  <div className="flex min-w-0 flex-1 flex-col gap-1.5">
                    <TopLine view={view} Description={PopoverDescription} />
                    <PopoverTitle className="font-devanagari text-xl leading-snug font-bold">
                      {view.title}
                    </PopoverTitle>
                    {view.below}
                  </div>
                  <div className="-mt-1 -mr-1.5 flex shrink-0 items-center gap-0.5">
                    {view.page}
                    <Button
                      variant="ghost"
                      size="icon-sm"
                      aria-label="Close"
                      className="text-muted-foreground"
                      onClick={onClose}
                    >
                      <XIcon />
                    </Button>
                  </div>
                </div>
                <div
                  onClickCapture={onClickCapture}
                  className="min-h-0 flex-1 overflow-y-auto overscroll-contain px-3.5 py-3"
                >
                  {view.body}
                </div>
              </>
            )}
          />
        ) : null}
      </PopoverContent>
    </Popover>
  );
}

function isSiteLink(el: unknown): boolean {
  return el instanceof Element && !!el.closest('[data-site-link]');
}

/** The same views on a small screen. */
function PeekDialog({ opened, onClose }: { opened: Opened | null; onClose: () => void }) {
  const last = useLast(opened);
  const onClickCapture = useSearchInNewTab();
  return (
    <Dialog open={!!opened} onOpenChange={(open) => !open && onClose()}>
      {last ? (
        <SmallView
          key={last.key}
          target={last.target}
          enabled={!!opened}
          frame={(view) => (
            <DialogContent
              headerActions={view.page}
              className="gap-0 overflow-hidden p-0 sm:max-w-xl"
            >
              <DialogHeader className="gap-1.5 border-b bg-linear-to-br from-primary/10 via-transparent to-saffron/10 p-4">
                <TopLine view={view} Description={DialogDescription} />
                <DialogTitle className="font-devanagari text-2xl leading-snug font-bold">
                  {view.title}
                </DialogTitle>
                {view.below}
              </DialogHeader>
              <div onClickCapture={onClickCapture} className="min-w-0 p-4">
                {view.body}
              </div>
            </DialogContent>
          )}
        />
      ) : null}
    </Dialog>
  );
}

/** An inflection table of the site, wide when it is a conjugation. */
function ParadigmPeek({ opened, onClose }: { opened: Opened | null; onClose: () => void }) {
  const last = useLast(opened);
  const target = last?.target.kind === 'paradigm' ? last.target : null;
  const q = useQuery({ ...paradigmQuery(target?.id ?? 0), enabled: target !== null });
  if (!target) return null;
  return (
    <ParadigmDialog
      paradigmId={target.id}
      highlight={target.cell !== undefined ? [target.cell] : []}
      wide={q.data?.source === 'heritage_conj'}
      open={!!opened}
      onOpenChange={(open) => !open && onClose()}
    />
  );
}

/** A root's conjugation or kṛdantas (the Dhātu tool's tables). */
function ConjugationDialog({ opened, onClose }: { opened: Opened | null; onClose: () => void }) {
  const last = useLast(opened);
  const target = last?.target.kind === 'conjugation' ? last.target : null;
  return (
    <Dialog open={!!opened} onOpenChange={(open) => !open && onClose()}>
      {target ? (
        <DialogContent
          headerActions={
            <NewTabLinkIcon href={siteHref(target)} label="Open in the Dhātu tool, in a new tab" />
          }
          className="gap-4 sm:max-w-4xl"
        >
          <Suspense fallback={<LoadingBlock rows={4} label="Loading root" />}>
            <ConjugationView key={last!.key} target={target} />
          </Suspense>
        </DialogContent>
      ) : null}
    </Dialog>
  );
}

/** A text read word by word: the Cheda reader in a dialog of its own. */
function ChedaDialog({ opened, onClose }: { opened: Opened | null; onClose: () => void }) {
  const last = useLast(opened);
  const target = last?.target.kind === 'cheda' ? last.target : null;
  return (
    <Dialog open={!!opened} onOpenChange={(open) => !open && onClose()}>
      {target ? (
        <DialogContent
          headerActions={
            <NewTabLinkIcon
              href={siteHref(target)}
              label="Open in Cheda, in a new tab"
              className="max-sm:hidden"
            />
          }
          className="h-[calc(100dvh-2rem)] grid-rows-[auto_minmax(0,1fr)] gap-0 overflow-hidden p-0 sm:max-w-5xl"
        >
          <DialogHeader className="gap-0.5 border-b px-4 py-3">
            <DialogTitle className="flex items-center gap-2">
              <ScanTextIcon className="size-4 text-primary" aria-hidden />
              <span>
                Cheda <span className="font-devanagari font-normal">· पदच्छेदः</span>
              </span>
            </DialogTitle>
            <DialogDescription className="text-xs">
              Sandhi undone; every word with its base form, grammar and meaning. Click a word.
            </DialogDescription>
          </DialogHeader>
          <div className="min-h-0 overflow-y-auto overscroll-contain px-3 pt-3 pb-5 sm:px-5">
            <Suspense fallback={<LoadingBlock rows={5} label="Opening the reader" />}>
              <ChedaEmbed key={last!.key} text={target.text} />
            </Suspense>
          </div>
        </DialogContent>
      ) : null}
    </Dialog>
  );
}
