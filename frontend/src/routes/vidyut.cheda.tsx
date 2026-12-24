import { useEffect } from 'react';
import { createFileRoute, useNavigate } from '@tanstack/react-router';
import { ChedaPage } from '@/components/vidyut/cheda/cheda-page';
import type { View } from '@/components/vidyut/cheda/passage';
import { searchString } from '@/lib/search-params';
import { openTextStore } from '@/lib/vidyut/cheda-store';

interface ChedaSearch {
  view?: Exclude<View, 'text'>;
  /** Only in old links: the text moves out of the address at once. */
  q?: string;
}

// The page itself: `/vidyut/cheda` and `/vidyut/cheda/$id` (a saved text) are both this component,
// so a text being read stays on the page when it is saved and gets its address.
const VIEWS: ChedaSearch['view'][] = ['padas', 'outline', 'table'];

export const Route = createFileRoute('/vidyut/cheda')({
  validateSearch: (s: Record<string, unknown>): ChedaSearch => ({
    view: VIEWS.find((v) => v === s.view),
    q: searchString(s.q)?.trim() || undefined
  }),
  component: ChedaRoute
});

function ChedaRoute() {
  const { view, q } = Route.useSearch();
  const navigate = useNavigate();
  useEffect(() => {
    if (!q) return;
    openTextStore.set({ text: q, choices: {} });
    void navigate({ to: '/vidyut/cheda', search: { view }, replace: true });
  }, [q, view, navigate]);
  if (q) return null;
  return (
    <ChedaPage
      view={view ?? 'text'}
      onView={(v) =>
        void navigate({
          to: '.',
          search: { view: v === 'text' ? undefined : v },
          replace: true,
          resetScroll: false
        })
      }
    />
  );
}
