// The marks of an AI reading, and the way in for readers who are signed out (it needs an account).
import { useEffect, useState } from 'react';
import { SparklesIcon } from 'lucide-react';
import { SignInButtons, SignInMenuItems } from '@/components/auth/sign-in';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger
} from '@/components/ui/dropdown-menu';
import { cn } from '@/lib/utils';

/** "✦ AI" pill marking what the AI chose. */
export function AiBadge({
  label = 'AI',
  title = 'AI read the whole text and picked this among the options the grammar leaves open',
  className
}: {
  label?: string;
  title?: string;
  className?: string;
}) {
  return (
    <span
      title={title}
      className={cn(
        'inline-flex shrink-0 items-center gap-1 rounded-full bg-violet-500/12 px-2 py-0.5 font-sans text-[11px] font-semibold text-violet-700 ring-1 ring-violet-500/30 dark:text-violet-300',
        className
      )}
    >
      <SparklesIcon className="size-3" aria-hidden />
      {label}
    </span>
  );
}

/** The quiet mark of an AI choice: a small star, explained on hover. */
export function AiDot({ title, className }: { title: string; className?: string }) {
  return (
    <span role="img" aria-label={title} title={title} className={cn('inline-flex', className)}>
      <SparklesIcon className="size-3 text-iris/70" aria-hidden />
    </span>
  );
}

/** "✦ AI is reading the verse…" */
export function AiPending({ what }: { what: string }) {
  return (
    <span
      role="status"
      className="inline-flex animate-pulse items-center gap-1 text-xs text-violet-700 dark:text-violet-300"
    >
      <SparklesIcon className="size-3" aria-hidden /> AI is reading {what}…
    </span>
  );
}

/** Shown to signed-out readers where the AI would help. `feature` completes "Sign in for …". */
export function AiSignInPrompt({ feature, compact }: { feature: string; compact?: boolean }) {
  if (compact)
    return (
      <p className="flex flex-wrap items-center gap-x-1.5 text-xs text-muted-foreground">
        <SparklesIcon className="size-3 text-violet-600 dark:text-violet-300" aria-hidden />
        <span>
          <DropdownMenu>
            <DropdownMenuTrigger className="cursor-pointer rounded-sm font-medium text-violet-700 underline-offset-4 hover:underline focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none dark:text-violet-300">
              Sign in
            </DropdownMenuTrigger>
            <DropdownMenuContent align="start" className="w-56">
              <SignInMenuItems />
            </DropdownMenuContent>
          </DropdownMenu>{' '}
          for {feature}
        </span>
      </p>
    );
  return (
    <section
      aria-label="Sign in for AI readings"
      className="flex flex-wrap items-center justify-between gap-x-6 gap-y-3 rounded-2xl bg-violet-500/5 px-5 py-4 ring-1 ring-violet-500/25"
    >
      <p className="flex min-w-0 flex-1 basis-64 items-start gap-2.5 text-sm">
        <SparklesIcon
          className="mt-0.5 size-4 shrink-0 text-violet-600 dark:text-violet-300"
          aria-hidden
        />
        <span>Sign in for {feature}.</span>
      </p>
      <SignInButtons />
    </section>
  );
}

/**
 * True once `value` has stayed the same for `ms` (at once for the first value). Fields that read
 * as you type wait for it before a paid AI call.
 */
export function useSettled(value: string, ms = 1200): boolean {
  const [settled, setSettled] = useState(value);
  useEffect(() => {
    const t = setTimeout(() => setSettled(value), ms);
    return () => clearTimeout(t);
  }, [value, ms]);
  return settled === value;
}
