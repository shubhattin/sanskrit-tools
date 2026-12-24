// An admin's own texts: everything they have read, pinned ones first, to open again, rename, pin or
// delete.
import { useDeferredValue, useState } from 'react';
import { Link } from '@tanstack/react-router';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import {
  BookMarkedIcon,
  EllipsisIcon,
  PencilIcon,
  PinIcon,
  PinOffIcon,
  SearchIcon,
  Trash2Icon
} from 'lucide-react';
import { toast } from 'sonner';
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle
} from '@/components/ui/alert-dialog';
import { Button } from '@/components/ui/button';
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle
} from '@/components/ui/dialog';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger
} from '@/components/ui/dropdown-menu';
import {
  Empty,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle
} from '@/components/ui/empty';
import { Input } from '@/components/ui/input';
import { Skeleton } from '@/components/ui/skeleton';
import {
  GLOSS_LANGS,
  changeChedaText,
  chedaTextQuery,
  chedaTextsQuery,
  removeChedaText,
  type ChangeChedaText,
  type ChedaText,
  type ChedaTextSummary
} from '@/lib/vidyut/cheda';
import { cn } from '@/lib/utils';
import { ErrorNote } from '../controls';

/** `2 hours ago`, `yesterday`, then the date. */
function when(iso: string): string {
  const then = new Date(iso);
  const minutes = Math.round((then.getTime() - Date.now()) / 60_000);
  const relative = new Intl.RelativeTimeFormat('en', { numeric: 'auto' });
  if (minutes > -1) return 'just now';
  if (minutes > -60) return relative.format(minutes, 'minute');
  if (minutes > -60 * 24) return relative.format(Math.round(minutes / 60), 'hour');
  if (minutes > -60 * 24 * 7) return relative.format(Math.round(minutes / 60 / 24), 'day');
  return then.toLocaleDateString('en-IN', { day: 'numeric', month: 'short', year: 'numeric' });
}

/** Changes a saved text. The page shows the change at once; a refused one is taken back. */
export function useChangeText() {
  const qc = useQueryClient();
  const keyOf = (id: string) => chedaTextQuery(id).queryKey;
  return useMutation({
    // One after another: each sends all the choices, so the last must arrive last.
    scope: { id: 'cheda-text' },
    mutationFn: ({ id, change }: { id: string; change: Partial<ChangeChedaText> }) =>
      changeChedaText(id, change),
    onMutate: ({ id, change }) => {
      const before = qc.getQueryData(keyOf(id));
      if (before) qc.setQueryData(keyOf(id), { ...before, ...(change as Partial<ChedaText>) });
      return { before };
    },
    onSuccess: () => qc.invalidateQueries({ queryKey: chedaTextsQuery().queryKey }),
    onSettled: (text, error, { id, change }, context) => {
      if (error) {
        const before = context?.before;
        // Only what nobody changed again since.
        if (before)
          qc.setQueryData(keyOf(id), (now) => {
            if (!now) return now;
            const back = { ...now } as Record<string, unknown>;
            for (const k of Object.keys(change) as (keyof ChangeChedaText & keyof ChedaText)[])
              if (now[k] === change[k]) back[k] = before[k];
            return back as unknown as ChedaText;
          });
        toast.error('Could not save the change', { description: error.message });
      } else if (text) {
        // Only what the server decides: another change may already be on its way.
        const { title, words, preview, updated_at } = text;
        qc.setQueryData(keyOf(id), (now) => now && { ...now, title, words, preview, updated_at });
      }
    }
  });
}

type Dialogs = { rename: ChedaTextSummary } | { remove: ChedaTextSummary } | null;

export function Library() {
  const texts = useQuery(chedaTextsQuery());
  const [filter, setFilter] = useState('');
  const [dialog, setDialog] = useState<Dialogs>(null);
  const f = useDeferredValue(filter.trim().toLowerCase());
  const list = texts.data ?? [];
  const shown = f ? list.filter((t) => `${t.title}\n${t.preview}`.toLowerCase().includes(f)) : list;

  return (
    <section aria-labelledby="library-title" className="flex flex-col gap-3">
      <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
        <h2 id="library-title" className="flex items-baseline gap-2 text-lg font-semibold">
          Your texts
          {list.length ? (
            <span className="text-sm font-normal text-muted-foreground tabular-nums">
              {list.length}
            </span>
          ) : null}
        </h2>
        {list.length > 5 ? (
          <label className="ml-auto flex h-8 w-full items-center gap-2 rounded-lg border bg-card/60 px-2.5 focus-within:ring-2 focus-within:ring-ring/50 sm:w-64">
            <SearchIcon className="size-3.5 text-muted-foreground" aria-hidden />
            <input
              value={filter}
              onChange={(e) => setFilter(e.target.value)}
              placeholder="Find a text…"
              aria-label="Find a text"
              className="w-full bg-transparent font-devanagari text-sm outline-none placeholder:font-sans placeholder:text-muted-foreground"
            />
          </label>
        ) : null}
      </div>
      {texts.isPending ? (
        <div className={GRID} role="status" aria-label="Loading your texts">
          {Array.from({ length: 3 }).map((_, i) => (
            <Skeleton key={i} className="h-36 rounded-2xl" />
          ))}
        </div>
      ) : texts.isError ? (
        <ErrorNote error={texts.error} />
      ) : !list.length ? (
        <Empty className="rounded-2xl border border-dashed py-10">
          <EmptyHeader>
            <EmptyMedia variant="icon">
              <BookMarkedIcon aria-hidden />
            </EmptyMedia>
            <EmptyTitle>Nothing here yet</EmptyTitle>
            <EmptyDescription>
              Every text you read is kept here, with the choices you make in it.
            </EmptyDescription>
          </EmptyHeader>
        </Empty>
      ) : !shown.length ? (
        <p className="py-6 text-center text-sm text-muted-foreground">No text matches.</p>
      ) : (
        <ul className={GRID}>
          {shown.map((t) => (
            <TextCard key={t.id} text={t} onDialog={setDialog} />
          ))}
        </ul>
      )}
      <RenameDialog
        text={dialog && 'rename' in dialog ? dialog.rename : null}
        onClose={() => setDialog(null)}
      />
      <RemoveDialog
        text={dialog && 'remove' in dialog ? dialog.remove : null}
        onClose={() => setDialog(null)}
      />
    </section>
  );
}

const GRID = 'grid grid-cols-1 gap-3 sm:grid-cols-2 xl:grid-cols-3';

function TextCard({
  text: t,
  onDialog
}: {
  text: ChedaTextSummary;
  onDialog: (d: Dialogs) => void;
}) {
  const change = useChangeText();
  const lang = GLOSS_LANGS.find((l) => l.id === t.lang);
  return (
    <li
      className={cn(
        'card-interactive group/card relative flex min-h-36 flex-col gap-1.5 overflow-hidden rounded-2xl border bg-card p-4',
        t.pinned && 'border-saffron/40'
      )}
    >
      <span
        aria-hidden
        className={cn(
          'absolute inset-x-0 top-0 h-1 bg-linear-to-r opacity-70',
          t.pinned
            ? 'from-saffron via-saffron/50 to-transparent'
            : 'from-primary via-iris to-transparent'
        )}
      />
      <div className="flex items-start gap-2">
        <h3 className="min-w-0 flex-1">
          <Link
            to="/vidyut/cheda/$id"
            params={{ id: t.id }}
            // The whole card opens it.
            className="line-clamp-2 font-devanagari text-base leading-relaxed font-semibold outline-none after:absolute after:inset-0 after:rounded-2xl focus-visible:after:ring-2 focus-visible:after:ring-ring"
          >
            {t.title}
          </Link>
        </h3>
        <DropdownMenu>
          <DropdownMenuTrigger
            render={
              <Button
                variant="ghost"
                size="icon-sm"
                aria-label={`More for ${t.title}`}
                className="relative z-10 -mt-0.5 -mr-1.5 text-muted-foreground"
              />
            }
          >
            <EllipsisIcon aria-hidden />
          </DropdownMenuTrigger>
          <DropdownMenuContent align="end" className="w-40">
            <DropdownMenuItem
              onClick={() => change.mutate({ id: t.id, change: { pinned: !t.pinned } })}
            >
              {t.pinned ? <PinOffIcon aria-hidden /> : <PinIcon aria-hidden />}
              {t.pinned ? 'Unpin' : 'Pin to the top'}
            </DropdownMenuItem>
            <DropdownMenuItem onClick={() => onDialog({ rename: t })}>
              <PencilIcon aria-hidden /> Rename
            </DropdownMenuItem>
            <DropdownMenuSeparator />
            <DropdownMenuItem variant="destructive" onClick={() => onDialog({ remove: t })}>
              <Trash2Icon aria-hidden /> Delete
            </DropdownMenuItem>
          </DropdownMenuContent>
        </DropdownMenu>
      </div>
      <p className="line-clamp-2 font-devanagari text-sm leading-relaxed text-muted-foreground">
        {t.preview}
      </p>
      <p className="mt-auto flex items-center gap-2 pt-1 text-xs text-muted-foreground tabular-nums">
        {t.pinned ? <PinIcon className="size-3 text-saffron" aria-label="Pinned" /> : null}
        <span>
          {t.words.toLocaleString('en-IN')} {t.words === 1 ? 'word' : 'words'}
        </span>
        <span aria-hidden>·</span>
        <span>{lang?.label}</span>
        <time dateTime={t.updated_at} className="ml-auto">
          {when(t.updated_at)}
        </time>
      </p>
    </li>
  );
}

function RenameDialog({ text, onClose }: { text: ChedaTextSummary | null; onClose: () => void }) {
  return (
    <Dialog open={!!text} onOpenChange={(o) => !o && onClose()}>
      <DialogContent>{text ? <RenameForm text={text} onClose={onClose} /> : null}</DialogContent>
    </Dialog>
  );
}

function RenameForm({ text, onClose }: { text: ChedaTextSummary; onClose: () => void }) {
  const change = useChangeText();
  const [title, setTitle] = useState(text.title);
  const ready = title.trim().length > 0 && title.trim() !== text.title;
  return (
    <form
      className="contents"
      onSubmit={(e) => {
        e.preventDefault();
        if (ready)
          change.mutate({ id: text.id, change: { title: title.trim() } }, { onSuccess: onClose });
      }}
    >
      <DialogHeader>
        <DialogTitle>Rename</DialogTitle>
        <DialogDescription>Only the name in your list changes, not the text.</DialogDescription>
      </DialogHeader>
      <Input
        value={title}
        onChange={(e) => setTitle(e.target.value)}
        maxLength={120}
        aria-label="Name"
        autoFocus
        className="h-10 font-devanagari"
      />
      <DialogFooter>
        <Button type="button" variant="outline" onClick={onClose}>
          Cancel
        </Button>
        <Button type="submit" disabled={!ready || change.isPending}>
          Save
        </Button>
      </DialogFooter>
    </form>
  );
}

function RemoveDialog({ text, onClose }: { text: ChedaTextSummary | null; onClose: () => void }) {
  const qc = useQueryClient();
  const remove = useMutation({
    mutationFn: removeChedaText,
    onSuccess: (_, id) => {
      qc.removeQueries({ queryKey: chedaTextQuery(id).queryKey });
      void qc.invalidateQueries({ queryKey: chedaTextsQuery().queryKey });
      onClose();
    },
    onError: (e) => toast.error('Could not delete the text', { description: e.message })
  });
  return (
    <AlertDialog open={!!text} onOpenChange={(o) => !o && onClose()}>
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>Delete this text?</AlertDialogTitle>
          <AlertDialogDescription>
            <span className="font-devanagari text-foreground">{text?.title}</span> and your choices
            in it are removed for good.
          </AlertDialogDescription>
        </AlertDialogHeader>
        <AlertDialogFooter>
          <AlertDialogCancel>Keep it</AlertDialogCancel>
          <AlertDialogAction
            variant="destructive"
            disabled={remove.isPending}
            onClick={() => text && remove.mutate(text.id)}
          >
            Delete
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}
