import { cn } from '@/lib/utils';

/**
 * Fields of `entry.data` that the work's senses already print (`src/import/`): showing them
 * again would only repeat the entry.
 */
const IN_SENSES: Record<string, readonly string[]> = {
  amarakosha: ['synonyms', 'refs'],
  abhidhanachintamani: ['synonyms', 'section'],
  abhidhanaratnamala: ['verses'],
  akhyatachandrika: ['synonyms', 'ref'],
  indowordnet: ['pos', 'en', 'sa', 'hi', 'link_type'],
  'rv-padapatha': ['locations'],
  'sutrartha-en': [
    'padaccheda',
    'anuvrtti',
    'adhikara',
    'type',
    'full_sutra',
    'sk',
    'lsk',
    'artha_en'
  ],
  dhatupatha: [
    'number',
    'gana',
    'pada',
    'it',
    'artha',
    'artha_en',
    'artha_hi',
    'karma',
    'sk',
    'lsk',
    'upasargas'
  ]
};

const LABELS: Record<string, string> = {
  antarganas: 'Sub-gaṇa',
  members: 'Members',
  page: 'Printed page',
  tags: 'Root type'
};

/** `sutra_id` → `Sutra id`, unless the field has a label of its own. */
function fieldLabel(key: string): string {
  const words = key.replaceAll('_', ' ');
  return LABELS[key] ?? words.charAt(0).toUpperCase() + words.slice(1);
}

/** Plain text of a value, never JSON; '' when there is nothing to show. */
function formatValue(v: unknown): string {
  if (v === null || v === undefined) return '';
  if (typeof v === 'boolean') return v ? 'Yes' : 'No';
  if (Array.isArray(v)) {
    // Lists of lists / records need a stronger separator than the one inside them.
    const nested = v.some((x) => typeof x === 'object' && x !== null);
    return v
      .map(formatValue)
      .filter(Boolean)
      .join(nested ? ' · ' : ', ');
  }
  if (typeof v === 'object') {
    return Object.entries(v)
      .map(([k, x]) => [fieldLabel(k), formatValue(x)])
      .filter(([, text]) => text)
      .map(([label, text]) => `${label} ${text}`)
      .join(', ');
  }
  return String(v).trim();
}

/** The Dhātupāṭha's tags also hold site-internal markers in Latin letters (`common`). */
function visibleValue(slug: string, key: string, value: unknown): unknown {
  if (slug === 'dhatupatha' && key === 'tags' && Array.isArray(value)) {
    return value.filter((t) => typeof t === 'string' && /\p{Script=Devanagari}/u.test(t));
  }
  return value;
}

/** Structured extras of an entry that its senses do not show; nothing when there are none. */
export function DataList({
  slug,
  data,
  className
}: {
  /** The entry's dictionary. */
  slug: string;
  data: Record<string, unknown> | null;
  className?: string;
}) {
  const shown = IN_SENSES[slug] ?? [];
  const rows = Object.entries(data ?? {})
    .filter(([key]) => !shown.includes(key))
    .map(([key, value]) => ({ key, text: formatValue(visibleValue(slug, key, value)) }))
    .filter((row) => row.text);
  if (rows.length === 0) return null;
  return (
    <dl className={cn('flex flex-wrap gap-x-5 gap-y-1 text-sm', className)}>
      {rows.map(({ key, text }) => (
        <div key={key} className="flex min-w-0 items-baseline gap-1.5">
          <dt className="shrink-0 text-xs text-muted-foreground">{fieldLabel(key)}</dt>
          <dd className="min-w-0 font-devanagari break-words">{text}</dd>
        </div>
      ))}
    </dl>
  );
}
