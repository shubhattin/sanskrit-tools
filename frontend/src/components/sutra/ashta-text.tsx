import { useState, type ReactNode } from 'react';
import { SutraQuickSheet } from '@/components/dict/quick-view';
import { sutraIdIn } from '@/lib/ashtadhyayi';

const MARKUP = /<b>(.*?)<\/b>|<<(.+?)>>(?:\s*\[\[([\d.]+)\]\])?|\[\[([\d.]+)\]\]/gs;

const linkClass =
  'inline font-medium text-primary underline decoration-primary/40 decoration-dotted underline-offset-4 transition-colors hover:decoration-primary focus-visible:rounded-sm focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none';

function SutraRef({
  number,
  children,
  onOpen
}: {
  number: string;
  children?: string;
  onOpen: (id: string) => void;
}) {
  const id = sutraIdIn(number);
  const text = (
    <>
      {children}
      {children ? ' ' : null}
      <span className="font-sans text-[0.8em] tabular-nums opacity-80">{number}</span>
    </>
  );
  return id ? (
    <button type="button" onClick={() => onOpen(id)} className={linkClass}>
      {text}
    </button>
  ) : (
    <span>{text}</span>
  );
}

function render(text: string, onOpen: (id: string) => void): ReactNode[] {
  const out: ReactNode[] = [];
  let at = 0;
  for (const m of text.matchAll(MARKUP)) {
    if (m.index > at) out.push(text.slice(at, m.index));
    const [all, bold, cited, number, bare] = m;
    const key = m.index;
    if (bold !== undefined)
      out.push(
        <strong key={key} className="font-semibold text-foreground">
          {render(bold, onOpen)}
        </strong>
      );
    else if (cited !== undefined && number)
      out.push(
        <SutraRef key={key} number={number} onOpen={onOpen}>
          {cited}
        </SutraRef>
      );
    else if (cited !== undefined)
      out.push(
        <span key={key} className="font-medium text-foreground">
          {cited}
        </span>
      );
    else if (bare) out.push(<SutraRef key={key} number={bare} onOpen={onOpen} />);
    at = m.index + all.length;
  }
  if (at < text.length) out.push(text.slice(at));
  return out;
}

/**
 * ashtadhyayi.com's text markup as elements: `<b>…</b>`, and `<<sūtra>> [[6.1.77]]` opening the
 * sūtra sheet in place. Anything else stays plain text.
 */
export function AshtaText({ text }: { text: string }) {
  const [openSutraId, setOpenSutraId] = useState<string | null>(null);
  const paragraphs = text
    .split(/\n\s*\n/)
    .map((p) => p.trim())
    .filter(Boolean);
  return (
    <>
      <div className="flex flex-col gap-3 font-devanagari text-base leading-relaxed text-foreground/85">
        {paragraphs.map((p, i) => (
          <p key={i} className="whitespace-pre-line">
            {render(p, setOpenSutraId)}
          </p>
        ))}
      </div>
      <SutraQuickSheet
        sutraId={openSutraId}
        open={openSutraId !== null}
        onOpenChange={(open) => {
          if (!open) setOpenSutraId(null);
        }}
      />
    </>
  );
}
