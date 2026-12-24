/** Word class → the accent of its tool (dhātu emerald, nāma sky, avyaya amber). */
export const KIND = {
  tinanta: {
    label: 'क्रियापदम्',
    hint: 'verb',
    dot: 'bg-emerald-500',
    text: 'text-emerald-700 dark:text-emerald-300',
    tile: 'bg-emerald-500/10 ring-emerald-500/25'
  },
  subanta: {
    label: 'सुबन्तम्',
    hint: 'noun / adjective',
    dot: 'bg-sky-500',
    text: 'text-sky-700 dark:text-sky-300',
    tile: 'bg-sky-500/10 ring-sky-500/25'
  },
  avyaya: {
    label: 'अव्ययम्',
    hint: 'indeclinable',
    dot: 'bg-amber-500',
    text: 'text-amber-700 dark:text-amber-300',
    tile: 'bg-amber-500/10 ring-amber-500/25'
  }
} as const;
