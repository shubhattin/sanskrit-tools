// The ranking of the searched dictionaries: drag a row (its grip on touch screens), or use its
// arrows. Every change is saved at once and applies wherever results are shown.
import { useEffect, useRef, useState, type PointerEvent as ReactPointerEvent } from 'react';
import { ArrowDownIcon, ArrowUpIcon, GripVerticalIcon, RotateCcwIcon } from 'lucide-react';
import { Button } from '@/components/ui/button';
import type { Dictionary } from '@/lib/api/types';
import { moveDictOrder, resetDictOrder, type SearchPrefs } from '@/lib/search-prefs';
import { cn } from '@/lib/utils';

/** Distance from the top or bottom edge (px) at which a drag scrolls the list, and its speed. */
const EDGE = 36;
const SPEED = 9;

interface Drag {
  slug: string;
  /** Where the row lands if let go now: its index in the new list. */
  to: number;
  /** How far the row is from its place. */
  dy: number;
  /** Its place in the list as it stands, and the height a row takes up there (gap included). */
  from: number;
  pitch: number;
  /** The first row's offset in the list, and a row's height. */
  top: number;
  height: number;
}

/** Where row `i` stands while another is dragged: the rows it has passed make room for it. */
function placeOf(i: number, { from, to }: Drag): number {
  if (i === from) return to;
  if (i > from && i <= to) return i - 1;
  if (i < from && i >= to) return i + 1;
  return i;
}

/** Back to library order; shown only when there is a ranking to undo. */
export function ResetOrderButton({ prefs }: { prefs: SearchPrefs }) {
  if (prefs.order.length === 0) return null;
  return (
    <Button
      variant="ghost"
      size="xs"
      type="button"
      className="shrink-0 text-primary"
      onClick={resetDictOrder}
    >
      <RotateCcwIcon aria-hidden /> Reset order
    </Button>
  );
}

export function DictionaryOrder({
  dictionaries,
  selected,
  className
}: {
  dictionaries: Dictionary[];
  /** Resolved selection (`resolveSelectedSlugs`), so already in the reader's ranking. */
  selected: string[];
  /** The list scrolls itself: give it a `max-h-*`. */
  className?: string;
}) {
  const bySlug = new Map(dictionaries.map((d) => [d.slug, d]));
  const works = selected.map((slug) => bySlug.get(slug)).filter((d) => d !== undefined);
  const slugs = works.map((d) => d.slug);
  const [said, setSaid] = useState('');
  const move = (slug: string, to: number) => {
    moveDictOrder(slug, to, slugs);
    setSaid(`${bySlug.get(slug)?.name}: ${to + 1} of ${slugs.length}`);
  };
  const { listRef, drag, start } = useRowDrag(move);

  return (
    <>
      <ol
        ref={listRef}
        aria-label="Order of the dictionaries"
        className={cn(
          'relative flex flex-col gap-0.5 overflow-y-auto',
          drag && 'cursor-grabbing select-none',
          className
        )}
      >
        {works.map((d, i) => {
          const dragged = drag?.slug === d.slug;
          const place = drag ? placeOf(i, drag) : i;
          const shift = !drag ? 0 : dragged ? drag.dy : (place - i) * drag.pitch;
          return (
            <li
              key={d.slug}
              data-slug={d.slug}
              onPointerDown={(e) => start(e, d.slug)}
              style={shift ? { transform: `translateY(${shift}px)` } : undefined}
              className={cn(
                'flex shrink-0 items-center gap-2 rounded-lg pr-1',
                dragged
                  ? 'relative z-10 bg-popover shadow-lg ring-1 ring-primary/40'
                  : // Only during a drag: on dropping, the rows are already in place.
                    drag
                    ? 'transition-transform duration-150 motion-reduce:transition-none'
                    : 'cursor-grab hover:bg-muted'
              )}
            >
              <span
                data-grip
                aria-hidden
                className="grid h-10 w-8 shrink-0 touch-none place-items-center text-muted-foreground"
              >
                <GripVerticalIcon className="size-4" />
              </span>
              <span className="grid h-5 min-w-5 shrink-0 place-items-center rounded-full bg-primary/12 px-1 text-[11px] font-bold text-primary tabular-nums">
                {place + 1}
              </span>
              <span className="flex min-w-0 flex-1 items-baseline gap-2">
                <span className="shrink-0 font-devanagari text-sm font-semibold">
                  {d.short_name}
                </span>
                <span className="truncate text-xs text-muted-foreground">{d.name}</span>
              </span>
              <span className="flex shrink-0">
                <MoveButton
                  label={`Move ${d.name} up`}
                  icon={ArrowUpIcon}
                  off={i === 0}
                  onClick={() => move(d.slug, i - 1)}
                />
                <MoveButton
                  label={`Move ${d.name} down`}
                  icon={ArrowDownIcon}
                  off={i === works.length - 1}
                  onClick={() => move(d.slug, i + 1)}
                />
              </span>
            </li>
          );
        })}
        {drag ? (
          <li
            role="presentation"
            // The slot it drops into.
            className="pointer-events-none absolute inset-x-2 rounded-lg border-2 border-dashed border-primary/50 bg-primary/8"
            style={{ top: drag.top + drag.to * drag.pitch, height: drag.height }}
          />
        ) : null}
      </ol>
      <p className="sr-only" role="status">
        {said}
      </p>
    </>
  );
}

/** `aria-disabled`, not `disabled`: the button keeps the focus when its row reaches an end. */
function MoveButton({
  label,
  icon: Icon,
  off,
  onClick
}: {
  label: string;
  icon: typeof ArrowUpIcon;
  off: boolean;
  onClick: () => void;
}) {
  return (
    <Button
      variant="ghost"
      size="icon-sm"
      type="button"
      aria-label={label}
      aria-disabled={off}
      className="text-muted-foreground hover:text-primary aria-disabled:cursor-default aria-disabled:opacity-30"
      onClick={off ? undefined : onClick}
    >
      <Icon className="size-4" aria-hidden />
    </Button>
  );
}

/**
 * Pointer dragging of the rows (`li[data-slug]`) of a list that scrolls itself. A mouse takes the
 * row anywhere but on a button; a finger only by the grip, so that the rest still scrolls.
 */
function useRowDrag(onDrop: (slug: string, to: number) => void) {
  const listRef = useRef<HTMLOListElement>(null);
  const [drag, setDrag] = useState<Drag | null>(null);
  /** Ends a drag in progress without dropping. */
  const cancel = useRef<(() => void) | null>(null);
  useEffect(() => () => cancel.current?.(), []);

  const start = (e: ReactPointerEvent<HTMLLIElement>, slug: string) => {
    const list = listRef.current;
    const target = e.target as HTMLElement;
    if (!list || cancel.current || e.button !== 0 || !e.isPrimary) return;
    if (target.closest('button')) return;
    if (e.pointerType !== 'mouse' && !target.closest('[data-grip]')) return;
    // No text selection, and the focus stays where it is.
    e.preventDefault();

    const row = e.currentTarget;
    const rows = [...list.querySelectorAll<HTMLElement>('li[data-slug]')];
    const from = rows.indexOf(row);
    const others = rows.filter((r) => r !== row);
    const first = rows[0]!.offsetTop;
    const last = rows.at(-1)!;
    const bottom = last.offsetTop + last.offsetHeight;
    const pitch = rows.length > 1 ? rows[1]!.offsetTop - first : row.offsetHeight;
    const pointerId = e.pointerId;
    let clientY = e.clientY;
    const inList = () => clientY - list.getBoundingClientRect().top + list.scrollTop;
    const y0 = inList();
    let to = from;
    let moved = false;
    let frame = 0;

    const update = () => {
      const y = inList();
      // A press that hardly moves is no drag.
      if (!moved && Math.abs(y - y0) < 4) return;
      moved = true;
      const dy = Math.max(
        first - row.offsetTop,
        Math.min(y - y0, bottom - row.offsetTop - row.offsetHeight)
      );
      const middle = row.offsetTop + dy + row.offsetHeight / 2;
      to = others.filter((r) =>
        // Passed once the dragged row covers half of it.
        r.offsetTop < row.offsetTop ? r.offsetTop + r.offsetHeight < middle : r.offsetTop < middle
      ).length;
      setDrag({ slug, from, to, dy, pitch, top: first, height: row.offsetHeight });
    };
    const tick = () => {
      const box = list.getBoundingClientRect();
      const before = list.scrollTop;
      if (moved && clientY < box.top + EDGE) list.scrollTop -= SPEED;
      else if (moved && clientY > box.bottom - EDGE) list.scrollTop += SPEED;
      if (list.scrollTop !== before) update();
      frame = requestAnimationFrame(tick);
    };
    const onMove = (ev: PointerEvent) => {
      if (ev.pointerId !== pointerId) return;
      clientY = ev.clientY;
      update();
    };
    const finish = (drop: boolean) => {
      cancelAnimationFrame(frame);
      window.removeEventListener('pointermove', onMove);
      window.removeEventListener('pointerup', onUp);
      window.removeEventListener('pointercancel', onCancel);
      window.removeEventListener('keydown', onKey, true);
      cancel.current = null;
      setDrag(null);
      if (drop && moved && to !== from) onDrop(slug, to);
    };
    const onUp = (ev: PointerEvent) => ev.pointerId === pointerId && finish(true);
    const onCancel = (ev: PointerEvent) => ev.pointerId === pointerId && finish(false);
    const onKey = (ev: KeyboardEvent) => {
      if (ev.key !== 'Escape') return;
      // Ends the drag, not the popover around it.
      ev.preventDefault();
      ev.stopPropagation();
      finish(false);
    };
    // Captured, so that letting go outside a popover is no click outside it.
    row.setPointerCapture(pointerId);
    window.addEventListener('pointermove', onMove);
    window.addEventListener('pointerup', onUp);
    window.addEventListener('pointercancel', onCancel);
    window.addEventListener('keydown', onKey, true);
    cancel.current = () => finish(false);
    frame = requestAnimationFrame(tick);
  };

  return { listRef, drag, start };
}
