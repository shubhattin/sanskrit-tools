import { Suspense, lazy, useMemo, useState, type MouseEvent } from 'react';
import { useRouter } from '@tanstack/react-router';
import { cn } from '@/lib/utils';
import { sutraIdIn } from '@/lib/ashtadhyayi';
import type { MatchKind } from '@/lib/api/types';

// `quick-view` renders senses itself: loaded on the first click, so the two do not import each
// other statically.
const SutraQuickSheet = lazy(() =>
  import('./quick-view').then((m) => ({ default: m.SutraQuickSheet }))
);

const MATCH: Record<MatchKind, { label: string; title: string; dot: string }> = {
  exact: { label: 'exact', title: 'The headword itself', dot: 'bg-emerald-500' },
  form: { label: 'inflected', title: 'Found through an inflected form', dot: 'bg-sky-500' },
  prefix: { label: 'starts with', title: 'The headword starts with it', dot: 'bg-violet-500' },
  fuzzy: { label: 'similar', title: 'A headword spelled much like it', dot: 'bg-amber-500' },
  fulltext: { label: 'in the text', title: 'Found in the text of the entry', dot: 'bg-rose-500' }
};

/** How an entry matched the search, in small print. */
export function MatchBadge({ match }: { match: MatchKind }) {
  // A newer server may name a kind that this tab does not know yet.
  const { label, title, dot } = MATCH[match] ?? MATCH.fuzzy;
  return (
    <span
      className="inline-flex shrink-0 items-center gap-1.5 text-[11px] font-medium text-muted-foreground"
      title={title}
    >
      <span className={cn('size-1.5 rounded-full', dot)} aria-hidden />
      {label}
    </span>
  );
}

const ENTITIES: Record<string, string> = {
  '&amp;': '&',
  '&lt;': '<',
  '&gt;': '>',
  '&quot;': '"',
  '&#39;': "'"
};

/**
 * Word links come as `<a data-q="…">`, without a target. A real address makes them reachable by
 * keyboard and lets a middle click or the browser's own menu open them in a new tab.
 */
function withHrefs(html: string): string {
  return html.replace(/<a data-q="([^"]*)"/g, (tag, q: string) => {
    const word = q.replace(/&(?:amp|lt|gt|quot|#39);/g, (e) => ENTITIES[e] ?? e);
    return `<a href="/?q=${encodeURIComponent(word)}"${tag.slice(2)}`;
  });
}

/**
 * The sūtra a link cites: its text is the number (`6.1.101`), or the number follows it as a
 * reference (`संहितायाम् 6.1.72`). Null for an ordinary word.
 */
function citedSutra(anchor: Element): string | null {
  const next = anchor.nextElementSibling;
  const after = next?.classList.contains('ref') ? next.textContent : null;
  for (const text of [anchor.textContent, after]) {
    if (text && /^\s*\d\.\d\.\d{1,3}\s*$/.test(text)) return sutraIdIn(text);
  }
  return null;
}

/**
 * Renders a server-sanitized sense HTML fragment. A cited sūtra opens in a sheet. Other
 * cross-references (`a[data-q]`) search for the word: right here on the search page, in a new tab
 * from any other, so that the reader keeps their place.
 */
export function SenseHtml({ html, className }: { html: string; className?: string }) {
  const router = useRouter();
  const [sutra, setSutra] = useState<string | null>(null);
  const [open, setOpen] = useState(false);
  const linked = useMemo(() => withHrefs(html), [html]);

  const onClick = (e: MouseEvent<HTMLDivElement>) => {
    const anchor = (e.target as HTMLElement).closest('a[data-q]');
    const q = anchor?.getAttribute('data-q');
    // With a modifier key the browser opens the link itself.
    if (!anchor || !q || e.ctrlKey || e.metaKey || e.shiftKey || e.altKey) return;
    e.preventDefault();
    const cited = citedSutra(anchor);
    if (cited) {
      setSutra(cited);
      setOpen(true);
    } else if (router.state.location.pathname === '/') {
      void router.navigate({ to: '/', search: { q, mode: 'sa' } });
    } else {
      const { href } = router.buildLocation({ to: '/', search: { q, mode: 'sa' } });
      window.open(href, '_blank', 'noopener,noreferrer');
    }
  };

  return (
    <>
      <div
        className={cn(
          'sense-html text-[15px]',
          '[&_a]:rounded-sm [&_a]:decoration-1 [&_a]:transition-colors [&_a:focus-visible]:ring-2 [&_a:focus-visible]:ring-ring [&_a:focus-visible]:outline-none [&_a:hover]:bg-primary/10',
          className
        )}
        dangerouslySetInnerHTML={{ __html: linked }}
        onClick={onClick}
      />
      {sutra ? (
        <Suspense>
          <SutraQuickSheet sutraId={sutra} open={open} onOpenChange={setOpen} />
        </Suspense>
      ) : null}
    </>
  );
}
