// The Cheda page: a field for the text, the reader under it, and (for admins) their library. The
// text is never in the address: an admin's is saved and opens by its id, anyone else's is kept on
// their device until they read another.
import { useEffect, useState } from 'react';
import { Link, useNavigate, useParams } from '@tanstack/react-router';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { ArrowLeftIcon, PencilLineIcon, PlusIcon, ScanTextIcon, XIcon } from 'lucide-react';
import { toast } from 'sonner';
import { Button } from '@/components/ui/button';
import { authClient, isAdmin } from '@/lib/auth-client';
import {
  chedaTextQuery,
  chedaTextsQuery,
  saveChedaText,
  type ChangeChedaText,
  type ChedaText,
  type GlossLang
} from '@/lib/vidyut/cheda';
import {
  chedaPrefs,
  MAX_TEXT,
  openTextStore,
  setChedaPrefs,
  useOpenText,
  type Choices
} from '@/lib/vidyut/cheda-store';
import { countWords } from '@/lib/vidyut/passages';
import { DevaTextarea, ErrorNote, LoadingBlock } from '../controls';
import { CHEDA_SAMPLES } from '../reading';
import { Library, useChangeText } from './library';
import type { View } from './passage';
import { Reader, type Account } from './reader';

function useAccount(): Account {
  const { data, isPending } = authClient.useSession();
  return { signedIn: !!data?.user, pending: isPending && !data, admin: isAdmin(data?.user) };
}

export function ChedaPage({ view, onView }: { view: View; onView: (v: View) => void }) {
  const account = useAccount();
  const { state, error, title, text, choices, ...on } = useChedaText(account);
  const [editing, setEditing] = useState(false);
  const startNew = () => {
    setEditing(false);
    on.close();
  };

  if (state === 'opening') return <LoadingBlock rows={4} label="Opening the text" />;
  if (state === 'closed')
    return (
      <div className="flex flex-col items-start gap-3">
        <ErrorNote error={error} />
        <Button variant="outline" size="sm" onClick={startNew}>
          <PlusIcon aria-hidden /> Read a new text
        </Button>
      </div>
    );
  return (
    <div className="flex flex-col gap-5">
      {text && !editing ? (
        <TextBar
          title={title}
          words={countWords(text)}
          library={account.admin}
          onEdit={() => setEditing(true)}
          onNew={startNew}
        />
      ) : (
        <Composer
          key={`edit ${text ?? ''}`}
          initial={text ?? ''}
          onRead={(t) => {
            setEditing(false);
            on.read(t);
          }}
          onCancel={text ? () => setEditing(false) : undefined}
        />
      )}
      {text ? (
        <Reader
          // A new text starts afresh; saving the same one does not.
          key={text}
          text={text}
          choices={choices}
          onChoices={on.changeChoices}
          onLang={on.changeLang}
          account={account}
          view={view}
          onView={onView}
        />
      ) : (
        <Nothing account={account} />
      )}
    </div>
  );
}

/** Before a text is open: an admin's library, or what the page does. */
function Nothing({ account }: { account: Account }) {
  return account.admin ? <Library /> : <Intro signedIn={account.signedIn} />;
}

/** The open text, wherever it is kept, and what can be done with it. */
function useChedaText(account: Account) {
  const { id } = useParams({ strict: false });
  const local = useOpenText();
  const navigate = useNavigate();
  const save = useSaveText();
  const saved = useSavedText(id, account);

  // An admin's text gets its place in the library (also one handed over from another page).
  const unsaved = !id && account.admin && local ? local.text : null;
  const { mutate } = save;
  useEffect(() => {
    if (unsaved) mutate(unsaved);
  }, [unsaved, mutate]);

  const close = () => {
    openTextStore.set(null);
    if (id) void navigate({ to: '/vidyut/cheda', search: { view: undefined } });
  };
  const changeLang = (lang: GlossLang) => {
    setChedaPrefs({ lang });
    if (id) saved.change({ lang });
  };
  if (id)
    return {
      ...saved,
      close,
      changeLang,
      read: (text: string) => {
        if (text !== saved.text) saved.change({ text });
      },
      changeChoices: (choices: Choices) => saved.change({ choices })
    };
  return {
    state: 'open' as const,
    error: NOT_YOURS,
    title: undefined,
    text: local?.text,
    choices: local?.choices ?? NONE,
    close,
    changeLang,
    read: (text: string) => openTextStore.set({ text, choices: {} }),
    changeChoices: (choices: Choices) => {
      if (local) openTextStore.set({ ...local, choices });
    }
  };
}

const NOT_YOURS = new Error('Saved texts open for the admin who saved them. Please sign in.');

/** A text of the library. */
function useSavedText(id: string | undefined, account: Account) {
  const saved = useQuery({ ...chedaTextQuery(id ?? ''), enabled: !!id && account.admin });
  const { mutate } = useChangeText();
  // It is read in the language it was last read in.
  const lang = id ? saved.data?.lang : undefined;
  useEffect(() => {
    if (lang) setChedaPrefs({ lang });
  }, [id, lang]);

  const opening = account.pending || (account.admin && saved.isPending);
  const closed = !account.admin || saved.isError;
  return {
    state: opening ? ('opening' as const) : closed ? ('closed' as const) : ('open' as const),
    error: saved.error ?? NOT_YOURS,
    title: saved.data?.title,
    text: saved.data?.text,
    choices: saved.data?.choices ?? NONE,
    change: (change: Partial<ChangeChedaText>) => {
      if (id) mutate({ id, change });
    }
  };
}

const NONE: Choices = {};

/** Saves a text just read and moves to its address, without anything on the page moving. */
function useSaveText() {
  const qc = useQueryClient();
  const navigate = useNavigate();
  const { mutate: change } = useChangeText();
  return useMutation({
    // Strict mode and a quick second Read ask twice; the server keeps one row per text.
    mutationFn: (text: string) => saveChedaText(text, chedaPrefs.get().lang),
    onSuccess: async (saved: ChedaText, text) => {
      // Another text was opened meanwhile, or this one was put away.
      if (openTextStore.get()?.text !== text) return;
      const withChoices = () => ({ ...saved.choices, ...openTextStore.get()?.choices });
      qc.setQueryData(chedaTextQuery(saved.id).queryKey, { ...saved, choices: withChoices() });
      void qc.invalidateQueries({ queryKey: chedaTextsQuery().queryKey });
      await navigate({
        to: '/vidyut/cheda/$id',
        params: { id: saved.id },
        search: (prev) => prev,
        replace: true
      });
      // Choices made on this device before the text had its place go with it.
      const local = openTextStore.get();
      if (local?.text !== text) return;
      if (Object.keys(local.choices).length)
        change({ id: saved.id, change: { choices: withChoices() } });
      openTextStore.set(null);
    },
    onError: (e) => toast.error('The text could not be saved', { description: e.message })
  });
}

/* ───────────────────────────── The text ───────────────────────────── */

function Composer({
  initial,
  onRead,
  onCancel
}: {
  initial: string;
  onRead: (text: string) => void;
  onCancel?: () => void;
}) {
  const [text, setText] = useState(initial);
  const words = countWords(text);
  // Counted as the server does; what is far under the limit need not be.
  const tooLong = text.length > MAX_TEXT && [...text].length > MAX_TEXT;
  return (
    <form
      className="flex max-w-4xl flex-col gap-2"
      onSubmit={(e) => {
        e.preventDefault();
        if (text.trim() && !tooLong) onRead(text.trim());
      }}
    >
      <DevaTextarea
        value={text}
        onChange={setText}
        label="Text to read"
        rows={5}
        className="max-h-[55dvh]"
        placeholder={'A verse, a chapter or a whole text, as written\nधर्मक्षेत्रे कुरुक्षेत्रे समवेता युयुत्सवः।'}
      />
      <div className="flex flex-wrap items-center gap-2">
        <Button type="submit" size="sm" disabled={!text.trim() || tooLong}>
          <ScanTextIcon aria-hidden /> Read
        </Button>
        {onCancel ? (
          <Button type="button" variant="ghost" size="sm" onClick={onCancel}>
            <XIcon aria-hidden /> Cancel
          </Button>
        ) : null}
        {tooLong ? (
          <span role="alert" className="ml-1 text-xs text-destructive">
            Too long: at most {MAX_TEXT.toLocaleString('en-IN')} characters at a time
          </span>
        ) : words > 0 ? (
          <span className="ml-1 text-xs text-muted-foreground tabular-nums">
            {words.toLocaleString('en-IN')} {words === 1 ? 'word' : 'words'}
          </span>
        ) : (
          <>
            <span className="ml-1 text-xs text-muted-foreground">Try</span>
            {CHEDA_SAMPLES.map((s) => (
              <button
                key={s.label}
                type="button"
                onClick={() => onRead(s.text)}
                className="rounded-full border px-2.5 py-0.5 font-devanagari text-xs text-foreground/80 transition-colors hover:border-primary/50 hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none"
              >
                {s.label}
              </button>
            ))}
          </>
        )}
      </div>
    </form>
  );
}

function TextBar({
  title,
  words,
  library,
  onEdit,
  onNew
}: {
  title?: string;
  words: number;
  library: boolean;
  onEdit: () => void;
  onNew: () => void;
}) {
  return (
    <div className="flex flex-wrap items-center gap-x-3 gap-y-2">
      {library ? (
        <Link
          to="/vidyut/cheda"
          search={{ view: undefined }}
          onClick={() => openTextStore.set(null)}
          className="inline-flex items-center gap-1 rounded-md text-sm text-muted-foreground transition-colors hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none"
        >
          <ArrowLeftIcon className="size-4" aria-hidden /> Your texts
        </Link>
      ) : null}
      {title ? (
        <h2 className="min-w-0 truncate font-devanagari text-base font-semibold">{title}</h2>
      ) : null}
      <span className="text-xs text-muted-foreground tabular-nums">
        {words.toLocaleString('en-IN')} {words === 1 ? 'word' : 'words'}
      </span>
      <span className="ml-auto flex items-center gap-1">
        <Button variant="ghost" size="sm" onClick={onEdit}>
          <PencilLineIcon aria-hidden /> Edit text
        </Button>
        <Button variant="outline" size="sm" onClick={onNew}>
          <PlusIcon aria-hidden /> New text
        </Button>
      </span>
    </div>
  );
}

function Intro({ signedIn }: { signedIn: boolean }) {
  return (
    <p className="max-w-2xl text-sm leading-relaxed text-muted-foreground">
      The text is split into words, sandhi undone, and each word says what it is: its base form, and
      its case and number or its tense and person, in plain words, with the dictionaries one click
      away.{' '}
      {signedIn
        ? 'AI then reads it as a whole: it picks the split and the case meant and says what each word means there.'
        : 'When you are signed in, AI also reads it as a whole: it picks the split and the case meant and says what each word means there.'}
    </p>
  );
}
