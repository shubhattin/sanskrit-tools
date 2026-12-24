import type { ReactNode } from 'react';
import { Link } from '@tanstack/react-router';
import { sutraIdIn } from '@/lib/ashtadhyayi';

const MARKUP = /<b>(.*?)<\/b>|<<(.+?)>>(?:\s*\[\[([\d.]+)\]\])?|\[\[([\d.]+)\]\]/gs;

const linkClass = 'font-medium text-primary underline-offset-4 hover:underline';

function SutraRef({ number, children }: { number: string; children?: string }) {
  const id = sutraIdIn(number);
  const text = (
    <>
      {children}
      {children ? ' ' : null}
      <span className="font-sans text-[0.8em] tabular-nums opacity-80">{number}</span>
    </>
  );
  return id ? (
    <Link to="/sutra/$id" params={{ id }} className={linkClass}>
      {text}
    </Link>
  ) : (
    <span>{text}</span>
  );
}

function render(text: string): ReactNode[] {
  const out: ReactNode[] = [];
  let at = 0;
  for (const m of text.matchAll(MARKUP)) {
    if (m.index > at) out.push(text.slice(at, m.index));
    const [all, bold, cited, number, bare] = m;
    const key = m.index;
    if (bold !== undefined)
      out.push(
        <strong key={key} className="font-semibold text-foreground">
          {render(bold)}
        </strong>
      );
    else if (cited !== undefined && number)
      out.push(
        <SutraRef key={key} number={number}>
          {cited}
        </SutraRef>
      );
    else if (cited !== undefined)
      out.push(
        <span key={key} className="font-medium text-foreground">
          {cited}
        </span>
      );
    else if (bare) out.push(<SutraRef key={key} number={bare} />);
    at = m.index + all.length;
  }
  if (at < text.length) out.push(text.slice(at));
  return out;
}

/**
 * ashtadhyayi.com's text markup as elements: `<b>…</b>`, and `<<sūtra>> [[6.1.77]]` as a link to
 * the sūtra. Anything else stays plain text.
 */
export function AshtaText({ text }: { text: string }) {
  const paragraphs = text
    .split(/\n\s*\n/)
    .map((p) => p.trim())
    .filter(Boolean);
  return (
    <div className="flex flex-col gap-3 font-devanagari text-base leading-relaxed text-foreground/85">
      {paragraphs.map((p, i) => (
        <p key={i} className="whitespace-pre-line">
          {render(p)}
        </p>
      ))}
    </div>
  );
}
