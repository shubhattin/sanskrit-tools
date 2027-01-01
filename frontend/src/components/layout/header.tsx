import { useState } from 'react';
import { Link, useHydrated, useLocation, useRouterState } from '@tanstack/react-router';
import { useIsFetching } from '@tanstack/react-query';
import {
  BotIcon,
  LeafIcon,
  LibraryBigIcon,
  MenuIcon,
  MonitorIcon,
  MoonIcon,
  ScrollTextIcon,
  SearchIcon,
  SunIcon,
  ZapIcon
} from 'lucide-react';
import { Button } from '@/components/ui/button';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger
} from '@/components/ui/dropdown-menu';
import {
  Sheet,
  SheetContent,
  SheetDescription,
  SheetHeader,
  SheetTitle
} from '@/components/ui/sheet';
import { useTheme, type Theme } from '@/components/theme-provider';
import { AccountButton } from '@/components/auth/account-button';
import { SupportButton } from '@/components/support/support-dialog';
import { authClient } from '@/lib/auth-client';
import { cn } from '@/lib/utils';

const NAV = [
  {
    to: '/',
    label: 'Search',
    hint: 'Lexicons, thesauri & commentaries',
    icon: SearchIcon,
    exact: true
  },
  {
    to: '/dict',
    label: 'Kośas',
    hint: 'Browse & choose dictionaries',
    icon: LibraryBigIcon,
    exact: false
  },
  {
    to: '/sutra',
    label: 'Sūtras',
    hint: 'Aṣṭādhyāyī with commentaries',
    icon: ScrollTextIcon,
    exact: false
  },
  { to: '/dhatu', label: 'Dhātus', hint: 'Verbal roots by gaṇa', icon: LeafIcon, exact: false },
  {
    to: '/vidyut',
    label: 'Vidyut',
    hint: 'Word forms, meter, sandhi',
    icon: ZapIcon,
    exact: false
  },
  {
    to: '/agent',
    label: 'Agent',
    hint: 'Ask about words, roots, sūtras',
    icon: BotIcon,
    exact: false
  }
] as const;

const THEMES: { v: Theme; label: string; icon: typeof SunIcon }[] = [
  { v: 'light', label: 'Light', icon: SunIcon },
  { v: 'dark', label: 'Dark', icon: MoonIcon },
  { v: 'system', label: 'System', icon: MonitorIcon }
];

/** `exact`: only that very path (`/` is a prefix of every other one). The query never matters. */
const activeOptions = (exact: boolean) => ({ exact, includeSearch: false });

function useIsActive() {
  const { pathname } = useLocation();
  return (to: string, exact: boolean) =>
    exact ? pathname === to : pathname === to || pathname.startsWith(`${to}/`);
}

export function LogoMark({ className }: { className?: string }) {
  return (
    <span
      aria-hidden
      className={cn(
        'grid size-8 shrink-0 place-items-center rounded-xl bg-linear-to-br from-emerald-500 via-teal-600 to-indigo-600 font-devanagari text-lg leading-none font-bold text-white shadow-md ring-1 shadow-primary/25 ring-white/20 ring-inset',
        className
      )}
    >
      श
    </span>
  );
}

function ThemeToggle() {
  const { theme, setTheme } = useTheme();
  const Icon = theme === 'dark' ? MoonIcon : theme === 'light' ? SunIcon : MonitorIcon;
  return (
    <DropdownMenu>
      <DropdownMenuTrigger
        render={<Button variant="ghost" size="icon" aria-label="Theme" title="Theme" />}
      >
        <Icon className="size-4" aria-hidden />
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end">
        {THEMES.map(({ v, label, icon: I }) => (
          <DropdownMenuItem key={v} onClick={() => setTheme(v)}>
            <I className="size-4" aria-hidden /> {label}
          </DropdownMenuItem>
        ))}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

function MobileNav({ showAgent }: { showAgent: boolean }) {
  const [open, setOpen] = useState(false);
  const isActive = useIsActive();
  const { theme, setTheme } = useTheme();
  const nav = showAgent ? NAV : NAV.filter((item) => item.to !== '/agent');
  return (
    <>
      <Button
        variant="ghost"
        size="icon-sm"
        className="md:hidden"
        aria-label="Open menu"
        onClick={() => setOpen(true)}
      >
        <MenuIcon className="size-5" aria-hidden />
      </Button>
      <Sheet open={open} onOpenChange={setOpen}>
        <SheetContent side="left" className="w-[82%] max-w-xs gap-0 p-0">
          <SheetHeader className="flex-row items-center gap-3 border-b bg-linear-to-br from-primary/12 via-transparent to-saffron/12 p-4">
            <LogoMark className="size-10 text-xl" />
            <div>
              <SheetTitle className="font-devanagari text-lg font-bold">शब्दकोशः</SheetTitle>
              <SheetDescription className="text-xs">Sanskrit dictionary portal</SheetDescription>
            </div>
          </SheetHeader>
          <nav aria-label="Primary" className="flex flex-col gap-1 p-3">
            {nav.map(({ to, label, hint, icon: Icon, exact }) => {
              const active = isActive(to, exact);
              return (
                <Link
                  key={to}
                  to={to}
                  activeOptions={activeOptions(exact)}
                  onClick={() => setOpen(false)}
                  aria-current={active ? 'page' : undefined}
                  className={cn(
                    'group flex items-center gap-3 rounded-xl px-3 py-2.5 transition-colors',
                    active
                      ? 'bg-primary/10 text-foreground ring-1 ring-primary/20 ring-inset'
                      : 'text-muted-foreground hover:bg-muted'
                  )}
                >
                  <span
                    className={cn(
                      'grid size-9 shrink-0 place-items-center rounded-lg transition-colors',
                      active
                        ? 'bg-primary text-primary-foreground shadow-sm shadow-primary/30'
                        : 'bg-muted group-hover:text-primary'
                    )}
                  >
                    <Icon className="size-4" aria-hidden />
                  </span>
                  <span className="flex flex-col">
                    <span className="text-sm font-semibold text-foreground">{label}</span>
                    <span className="text-xs">{hint}</span>
                  </span>
                </Link>
              );
            })}
          </nav>
          <div className="mt-auto border-t p-4">
            <SupportButton wide className="mb-3 w-full justify-center" />
            <p className="mb-2 text-[11px] font-semibold tracking-wider text-muted-foreground uppercase">
              Theme
            </p>
            <div className="grid grid-cols-3 gap-1 rounded-xl bg-muted p-1">
              {THEMES.map(({ v, label, icon: I }) => (
                <button
                  key={v}
                  type="button"
                  onClick={() => setTheme(v)}
                  aria-pressed={theme === v}
                  className={cn(
                    'flex items-center justify-center gap-1.5 rounded-lg py-1.5 text-xs font-medium transition-colors',
                    theme === v
                      ? 'bg-background text-foreground shadow-sm'
                      : 'text-muted-foreground hover:text-foreground'
                  )}
                >
                  <I className="size-3.5" aria-hidden /> {label}
                </button>
              ))}
            </div>
            <p className="mt-4 text-[11px] leading-relaxed text-muted-foreground">
              Data: Cologne CDSL · ashtadhyayi.com · indic-dict · IndoWordNet · Sanskrit Heritage
            </p>
          </div>
        </SheetContent>
      </Sheet>
    </>
  );
}

/** Thin bar under the header while a route chunk or any query is loading. */
function LoadingBar() {
  const routeLoading = useRouterState({ select: (s) => s.status === 'pending' });
  const fetching = useIsFetching() > 0;
  const on = routeLoading || fetching;
  return (
    <div
      aria-hidden
      className={cn(
        'pointer-events-none absolute inset-x-0 -bottom-px h-0.5 overflow-hidden transition-opacity duration-300',
        on ? 'opacity-100 delay-150' : 'opacity-0'
      )}
    >
      {on ? (
        <div className="progress-indeterminate h-full w-1/2 rounded-full bg-linear-to-r from-primary via-saffron to-iris" />
      ) : null}
    </div>
  );
}

export function Header() {
  const isActive = useIsActive();
  // The static shell is prerendered at `/`, and hydration never repairs attributes: on any other
  // page "Search" would keep its highlight and aria-current. Mark nothing until hydrated, then
  // mount the nav afresh (its key).
  const hydrated = useHydrated();
  // The agent is admin-gated: hide its link until a session resolves to a user.
  const { data } = authClient.useSession();
  const showAgent = (data?.user ?? null) !== null;
  const nav = showAgent ? NAV : NAV.filter((item) => item.to !== '/agent');
  return (
    <header className="glass-surface sticky top-0 z-40 border-b border-border/70 [--popover:var(--background)]">
      <div className="mx-auto flex h-14 max-w-7xl items-center gap-2 px-3 sm:px-6">
        <MobileNav showAgent={showAgent} />
        <Link
          to="/"
          search={{}}
          activeOptions={activeOptions(true)}
          className="group flex min-w-0 items-center gap-2.5"
          aria-label="Home"
        >
          <LogoMark className="transition-transform duration-300 group-hover:scale-105 group-hover:-rotate-6" />
          <span className="flex min-w-0 flex-col leading-tight">
            <span className="truncate font-devanagari text-base font-bold">शब्दकोशः</span>
            <span className="truncate text-[11px] text-muted-foreground max-sm:hidden">
              Sanskrit Dictionary
            </span>
          </span>
        </Link>
        <nav
          key={hydrated ? 'live' : 'shell'}
          aria-label="Primary"
          className="ml-2 hidden items-center gap-1 md:flex lg:ml-4"
        >
          {nav.map(({ to, label, icon: Icon, exact }) => {
            const active = hydrated && isActive(to, exact);
            return (
              <Link
                key={to}
                to={to}
                activeOptions={activeOptions(exact)}
                aria-current={active ? 'page' : undefined}
                className={cn(
                  'flex h-8 items-center gap-1.5 rounded-full px-2.5 text-sm font-medium ring-1 transition-[color,background-color,box-shadow] duration-200 ring-inset lg:px-3',
                  active
                    ? 'bg-primary/12 text-primary shadow-sm shadow-primary/10 ring-primary/25'
                    : 'text-muted-foreground ring-transparent hover:bg-foreground/5 hover:text-foreground'
                )}
              >
                <Icon className="size-4 max-lg:hidden" aria-hidden />
                {label}
              </Link>
            );
          })}
        </nav>
        <div className="ml-auto flex items-center gap-1">
          <SupportButton className="max-md:hidden" />
          <ThemeToggle />
          <AccountButton />
        </div>
      </div>
      <LoadingBar />
    </header>
  );
}
