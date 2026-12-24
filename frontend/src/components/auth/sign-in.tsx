import { useState } from 'react';
import { toast } from 'sonner';
import { signInWith } from '@/lib/auth-client';
import { Button } from '@/components/ui/button';
import { DropdownMenuItem } from '@/components/ui/dropdown-menu';
import { BrandIcon } from './brand-icon';

type Provider = 'google' | 'github';

const PROVIDERS = [
  { id: 'google', label: 'Google' },
  { id: 'github', label: 'GitHub' }
] as const;

function useSignIn() {
  const [pending, setPending] = useState<Provider | null>(null);
  const signIn = async (provider: Provider) => {
    setPending(provider);
    try {
      // Navigates away to the provider on success.
      await signInWith(provider);
    } catch (e) {
      setPending(null);
      toast.error('Could not start sign-in', {
        description: e instanceof Error ? e.message : undefined
      });
    }
  };
  return { pending, signIn: (provider: Provider) => void signIn(provider) };
}

function ProviderIcon({ provider, pending }: { provider: Provider; pending: boolean }) {
  return pending ? (
    <span
      className="size-4 animate-spin rounded-full border-2 border-muted-foreground border-t-transparent"
      aria-hidden
    />
  ) : (
    <BrandIcon brand={provider} className="size-4" />
  );
}

/** "Continue with …" items for a dropdown menu. */
export function SignInMenuItems() {
  const { pending, signIn } = useSignIn();
  return PROVIDERS.map((p) => (
    <DropdownMenuItem
      key={p.id}
      // Stays open while the provider loads, so its spinner shows.
      closeOnClick={false}
      disabled={pending !== null}
      onClick={() => signIn(p.id)}
    >
      <ProviderIcon provider={p.id} pending={pending === p.id} /> Continue with {p.label}
    </DropdownMenuItem>
  ));
}

/** The same choices as buttons, for a page. */
export function SignInButtons() {
  const { pending, signIn } = useSignIn();
  return (
    <div className="flex flex-wrap gap-2">
      {PROVIDERS.map((p) => (
        <Button
          key={p.id}
          type="button"
          variant="outline"
          disabled={pending !== null}
          onClick={() => signIn(p.id)}
        >
          <ProviderIcon provider={p.id} pending={pending === p.id} /> Continue with {p.label}
        </Button>
      ))}
    </div>
  );
}
