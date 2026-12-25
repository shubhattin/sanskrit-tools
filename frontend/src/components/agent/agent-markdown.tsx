import { createContext, useContext, type ComponentProps, type ReactNode } from 'react';
import { code } from '@streamdown/code';
import { Streamdown, defaultComponents, type Components, type ExtraProps } from 'streamdown';
import { sanskritOf, sanskritWords } from '@/lib/site-links';
import { cn } from '@/lib/utils';
import { ChedaButton, SiteLink } from './preview/site-preview';

const plugins = { code };

type HastNode = NonNullable<ExtraProps['node']>;

/** The text of a markdown element, with its line breaks (`<br>`, paragraphs). */
function textOf(node: HastNode | undefined): string {
  if (!node) return '';
  const walk = (n: {
    type: string;
    value?: string;
    tagName?: string;
    children?: unknown[];
  }): string => {
    if (n.type === 'text') return n.value ?? '';
    if (n.type === 'element' && n.tagName === 'br') return '\n';
    const inner = ((n.children ?? []) as (typeof n)[]).map(walk).join('');
    return n.type === 'element' && n.tagName === 'p' ? `${inner}\n` : inner;
  };
  return walk(node as Parameters<typeof walk>[0]).trim();
}

/** A verse or a sentence of Sanskrit: Devanagari, mostly, ending in a daṇḍa. */
function isVerse(text: string): boolean {
  if (!/[।॥]/u.test(text)) return false;
  const letters = text.match(/\p{L}/gu)?.length ?? 0;
  const deva = text.match(/[\u0900-\u097F]/gu)?.length ?? 0;
  return letters > 0 && deva / letters > 0.6 && sanskritWords(text) >= 3;
}

/** Links to the site open over the chat; the web, in a new tab. */
function MarkdownLink({ href, children, node: _node, ...props }: ComponentProps<'a'> & ExtraProps) {
  if (!href || href === 'streamdown:incomplete-link') return <span>{children}</span>;
  return (
    <SiteLink {...props} to={href} className="wrap-anywhere">
      {children}
    </SiteLink>
  );
}

/** The Cheda button at the end of a verse; shown on hover where there is a pointer. */
function VerseCheda({ text }: { text: string }) {
  return (
    <ChedaButton
      text={text}
      className="ml-1 align-[-0.2em] [@media(hover:hover)]:opacity-0 [@media(hover:hover)]:group-focus-within/verse:opacity-100 [@media(hover:hover)]:group-hover/verse:opacity-100"
    />
  );
}

const DefaultParagraph = defaultComponents.p as (
  props: ComponentProps<'p'> & ExtraProps
) => ReactNode;

/** Inside a quote, which has one button for all its lines. */
const InQuote = createContext(false);

function Paragraph(props: ComponentProps<'p'> & ExtraProps) {
  const quoted = useContext(InQuote);
  const text = quoted ? '' : textOf(props.node);
  if (!isVerse(text)) return <DefaultParagraph {...props} />;
  const { node: _node, className, children, ...rest } = props;
  return (
    <p {...rest} className={cn('group/verse', className)}>
      {children}
      <VerseCheda text={sanskritOf(text)} />
    </p>
  );
}

function Quote({ node, className, children, ...props }: ComponentProps<'blockquote'> & ExtraProps) {
  const text = sanskritOf(textOf(node));
  return (
    <blockquote {...props} className={cn('group/verse relative', className)}>
      <InQuote.Provider value>{children}</InQuote.Provider>
      {sanskritWords(text) >= 2 ? (
        <span className="absolute top-0 right-0">
          <VerseCheda text={text} />
        </span>
      ) : null}
    </blockquote>
  );
}

const components: Components = { a: MarkdownLink, p: Paragraph, blockquote: Quote };

/**
 * Agent replies. Streamdown repairs half-streamed markdown (unclosed bold, tables, fences) and
 * highlights code; the classes here only set readable spacing — tables and code blocks keep
 * Streamdown's own styling. Links to the site open over the chat (`SiteLink`), and verses carry
 * a button that reads them word by word.
 */
export function AgentMarkdown({
  children,
  streaming = false,
  className
}: {
  children: string;
  streaming?: boolean;
  className?: string;
}) {
  return (
    <Streamdown
      plugins={plugins}
      components={components}
      isAnimating={streaming}
      mode={streaming ? 'streaming' : 'static'}
      shikiTheme={['github-light', 'github-dark']}
      controls={{ table: true, code: true, mermaid: false }}
      className={cn(
        'min-w-0 text-sm leading-relaxed text-foreground',
        '[&_h1]:mt-4 [&_h1]:mb-2 [&_h1]:text-lg [&_h1]:font-bold',
        '[&_h2]:mt-4 [&_h2]:mb-2 [&_h2]:text-base [&_h2]:font-bold',
        '[&_h3]:mt-3 [&_h3]:mb-1.5 [&_h3]:text-sm [&_h3]:font-semibold',
        '[&_p]:my-2',
        '[&_ul]:my-2 [&_ul]:list-disc [&_ul]:space-y-1 [&_ul]:pl-6',
        '[&_ol]:my-2 [&_ol]:list-decimal [&_ol]:space-y-1 [&_ol]:pl-6',
        '[&_li]:pl-1 [&_li_>_ol]:my-1 [&_li_>_ul]:my-1',
        '[&_em]:italic [&_strong]:font-semibold',
        '[&_a]:font-medium [&_a]:text-primary [&_a]:underline-offset-2 hover:[&_a]:underline',
        '[&_:not(pre)>code]:rounded [&_:not(pre)>code]:bg-muted [&_:not(pre)>code]:px-1 [&_:not(pre)>code]:py-0.5 [&_:not(pre)>code]:font-mono [&_:not(pre)>code]:text-[0.8em]',
        '[&_blockquote]:my-3 [&_blockquote]:border-l-2 [&_blockquote]:border-border [&_blockquote]:pr-7 [&_blockquote]:pl-3 [&_blockquote]:text-muted-foreground',
        '[&_hr]:my-4 [&_hr]:border-border',
        '[&>*:first-child]:mt-0 [&>*:last-child]:mb-0',
        className
      )}
    >
      {children}
    </Streamdown>
  );
}
