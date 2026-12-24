// Data read straight from ashtadhyayi.com's repository (jsDelivr, pinned commit): sūtra chant
// recordings, the Śivasūtras and the pratyāhāras. Files are JSON served as .txt.
import { queryOptions } from '@tanstack/react-query';
import { fetchJson } from '@/lib/api/client';

const ASHTA_CDN =
  'https://cdn.jsdelivr.net/gh/ashtadhyayi-com/data@1ad4bfdf66bf73763e4be689d37382e46288bfe4';

/** A recording: its pāda's file and its key there. The Śivasūtras are adhyāya 0, pāda 0. */
export interface ChantClip {
  adhyaya: number;
  pada: number;
  /** 0 is the whole set (all 14 Śivasūtras). */
  num: number;
}

/** `11001`, `61077`; `00000` is all the Śivasūtras. */
export function chantKey({ adhyaya, pada, num }: ChantClip): string {
  return `${adhyaya}${pada}${String(num).padStart(3, '0')}`;
}

/**
 * Every recording of a pāda as data URLs. Up to 19 MB: fetch it only when the reader asks to
 * listen, never on mount or on hover.
 */
export function sutraPadaAudioQuery(adhyaya: number, pada: number) {
  return queryOptions({
    queryKey: ['ashtadhyayi', 'audio', adhyaya, pada],
    queryFn: ({ signal }) =>
      fetchJson<Record<string, string>>(`${ASHTA_CDN}/audio/sutraani/${adhyaya}-${pada}.txt`, {
        signal
      }),
    staleTime: Infinity,
    gcTime: 1000 * 60 * 30
  });
}

export interface Shivasutra {
  id: string;
  sutra: string;
  kashika: string;
  vyakhya: string;
}

export function shivasutrasQuery() {
  return queryOptions({
    queryKey: ['ashtadhyayi', 'shivasutras'],
    queryFn: async () =>
      (await fetchJson<{ data: Shivasutra[] }>(`${ASHTA_CDN}/shivasutra/data.txt`)).data,
    staleTime: Infinity
  });
}

export interface Pratyahara {
  name: string;
  /** Its sounds (or affixes), comma-separated. */
  list: string;
  /** `<<अकः सवर्णे दीर्घः>>` */
  sutra: string;
  /** `[[6.1.101]]`, or words around / instead of it (`(वार्त्तिकम् - [[8.4.48]])`). */
  sutranum: string;
}

export function pratyaharasQuery() {
  return queryOptions({
    queryKey: ['ashtadhyayi', 'pratyaharas'],
    queryFn: async () =>
      (await fetchJson<{ data: Pratyahara[] }>(`${ASHTA_CDN}/pratyahara/data.txt`)).data,
    staleTime: Infinity
  });
}

/** The site's sūtra id: `6.1.77` → `6.1.077`. Null when there is no sūtra number in the text. */
export function sutraIdIn(text: string): string | null {
  const m = /([1-8])\.([1-4])\.(\d{1,3})/.exec(text);
  return m ? `${m[1]}.${m[2]}.${m[3]!.padStart(3, '0')}` : null;
}
