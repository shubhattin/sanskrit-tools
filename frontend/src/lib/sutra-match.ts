// Matching typed text (any script) against Devanagari sūtra text, on the device.
import { useMemo } from 'react';
import { useQuery } from '@tanstack/react-query';
import { devanagariCandidates } from '@/lib/translit';

/**
 * Comparison key: no spaces / danda / accents / ZWJ, and no virāma at word
 * ends (इको यण् matches इको यणचि across sandhi).
 */
export function matchKey(text: string, query = false): string {
  let t = text
    .normalize('NFC')
    .replace(/\u200c|\u200d/g, '')
    .replace(/[\u0951-\u0954\u093d\u0964\u0965'’.,;:-]/g, '');
  if (query) t = t.replace(/्(?=\s|$)/g, '');
  return t.replace(/\s+/g, '');
}

/** The keys a query can stand for (Latin text is read as Devanagari). */
export function useTextCandidates(text: string): { keys: string[]; pending: boolean } {
  const t = text.trim();
  const q = useQuery({
    queryKey: ['translit-candidates', t],
    queryFn: () => devanagariCandidates(t),
    enabled: t.length > 0,
    staleTime: Infinity,
    // Keep the previous match while the next transliteration resolves (no flash of all rows).
    placeholderData: (prev) => prev
  });
  const keys = useMemo(
    () => [...new Set((q.data ?? []).map((c) => matchKey(c, true)).filter(Boolean))],
    [q.data]
  );
  return {
    keys: t.length > 0 ? keys : [],
    pending: t.length > 0 && (q.isPending || q.isPlaceholderData)
  };
}
