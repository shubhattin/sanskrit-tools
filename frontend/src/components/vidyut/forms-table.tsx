import type { ReactNode } from 'react';
import type { WordSpec } from '@/lib/vidyut/api';
import { GrammarTerm } from '@/components/grammar/term-info';
import { FormButton } from './derivation';
import { cn } from '@/lib/utils';

/** Tighter cells, for many tables side by side. */
const DENSE = '[&_td]:text-[15px] [&_:is(th,td)]:px-2.5 [&_:is(th,td)]:py-1.5';

/**
 * A paradigm grid (rows × eka / dvi / bahu). Each form opens its derivation: `specFor` builds the
 * request for a cell, `contextFor` its caption in the derivation sheet.
 * Row and column labels explain themselves on click.
 */
export function FormsTable({
  caption,
  rows,
  cols,
  cells,
  specFor,
  contextFor,
  className,
  dense,
  marked
}: {
  caption?: ReactNode;
  rows: string[];
  cols: string[];
  cells: string[][][];
  specFor: (row: number, col: number) => WordSpec;
  contextFor: (row: number, col: number) => string;
  className?: string;
  dense?: boolean;
  /** The cell the reader came from: its forms stand out. */
  marked?: { row: number; col: number };
}) {
  return (
    <figure className={cn('flex min-w-0 flex-col gap-1.5', className)}>
      {caption ? <figcaption className="text-sm font-semibold">{caption}</figcaption> : null}
      <div className="overflow-x-auto rounded-xl border bg-card">
        <table className={cn('table-grammar', dense && DENSE)}>
          <thead>
            <tr>
              <th scope="col" aria-label="Form" />
              {cols.map((c) => (
                <th key={c} scope="col">
                  <GrammarTerm term={c} />
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {cells.map((row, ri) => (
              <tr key={ri}>
                <th scope="row">
                  <GrammarTerm term={rows[ri]!} />
                </th>
                {row.map((forms, ci) => {
                  const here = marked?.row === ri && marked.col === ci;
                  return (
                    <td
                      key={ci}
                      aria-current={here || undefined}
                      className={cn(
                        here &&
                          'bg-primary/12 font-semibold text-primary shadow-[inset_0_0_0_1.5px_var(--primary)]'
                      )}
                    >
                      {forms.length === 0 ? (
                        <span className="text-muted-foreground/60">—</span>
                      ) : (
                        <span className="flex flex-col items-start gap-0.5">
                          {forms.map((f) => (
                            <FormButton
                              key={f}
                              form={f}
                              spec={specFor(ri, ci)}
                              context={contextFor(ri, ci)}
                            />
                          ))}
                        </span>
                      )}
                    </td>
                  );
                })}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </figure>
  );
}
