import { cn } from '@/lib/utils';

/** A laghu–guru pattern such as "— — ⏑"; the breve is tiny in the text fonts, so it is enlarged. */
export function Pattern({ text, className }: { text: string; className?: string }) {
  return (
    <span className={cn('font-sans', className)}>
      {text.split(/(⏑+)/).map((piece, i) =>
        piece.startsWith('⏑') ? (
          <span key={i} className="text-[1.5em] leading-none font-bold">
            {piece}
          </span>
        ) : (
          piece
        )
      )}
    </span>
  );
}
