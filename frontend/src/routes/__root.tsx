import type { QueryClient } from '@tanstack/react-query';
import { HeadContent, Scripts, createRootRouteWithContext } from '@tanstack/react-router';
import { Link } from '@tanstack/react-router';
import { Button } from '@/components/ui/button';
import { Empty, EmptyDescription, EmptyHeader, EmptyTitle } from '@/components/ui/empty';
import appCss from '../styles.css?url';
import '../fonts';
import {
  DEFAULT_THEME_STORAGE_KEY,
  ThemeProvider,
  createThemeInitScript,
  type Theme
} from '@/components/theme-provider';
import { LipiTypingProvider } from '@/components/lipi/typing';
import { Header } from '@/components/layout/header';
import { Toaster } from '@/components/ui/sonner';
import { TooltipProvider } from '@/components/ui/tooltip';
import { cn } from '@/lib/utils';

export const Route = createRootRouteWithContext<{ queryClient: QueryClient }>()({
  head: () => ({
    meta: [
      { charSet: 'utf-8' },
      { name: 'viewport', content: 'width=device-width, initial-scale=1' },
      { title: 'शब्दकोशः · Sanskrit Dictionary' },
      {
        name: 'description',
        content:
          'Search Sanskrit dictionaries in Sanskrit, English, Hindi, Kannada and Tamil, with sūtras, dhātus and grammar tools.'
      }
    ],
    links: [
      { rel: 'stylesheet', href: appCss },
      { rel: 'icon', href: '/favicon.svg', type: 'image/svg+xml' }
    ]
  }),
  shellComponent: RootDocument,
  notFoundComponent: RootNotFound
});

const DEFAULT_THEME: Theme = 'system';

function RootNotFound() {
  return (
    <Empty>
      <EmptyHeader>
        <EmptyTitle>Page not found</EmptyTitle>
        <EmptyDescription>The page you are looking for does not exist.</EmptyDescription>
      </EmptyHeader>
      <Link to="/" search={{}}>
        <Button variant="outline" size="sm">
          Back to search
        </Button>
      </Link>
    </Empty>
  );
}

function RootDocument({ children }: { children: React.ReactNode }) {
  return (
    <html lang="sa" suppressHydrationWarning className={cn('font-sans')}>
      <head>
        <script
          dangerouslySetInnerHTML={{
            __html: createThemeInitScript(DEFAULT_THEME_STORAGE_KEY, DEFAULT_THEME)
          }}
        />
        <HeadContent />
      </head>
      <body className={cn('font-sans antialiased')}>
        <RootProviders>{children}</RootProviders>
        <Scripts />
      </body>
    </html>
  );
}

function RootProviders({ children }: { children: React.ReactNode }) {
  return (
    <ThemeProvider defaultTheme={DEFAULT_THEME} storageKey={DEFAULT_THEME_STORAGE_KEY}>
      <TooltipProvider delay={250}>
        <LipiTypingProvider>
          <div className="relative isolate flex min-h-dvh flex-col">
            <div
              aria-hidden
              className="app-backdrop pointer-events-none absolute inset-x-0 top-0 -z-10 h-[36rem]"
            />
            <Header />
            <main className="mx-auto flex w-full max-w-7xl flex-1 flex-col px-3 py-5 sm:px-6 sm:py-8">
              {children}
            </main>
            <Footer />
          </div>
          <Toaster richColors={true} />
        </LipiTypingProvider>
      </TooltipProvider>
    </ThemeProvider>
  );
}

const SOURCES = [
  { label: 'Cologne CDSL', href: 'https://www.sanskrit-lexicon.uni-koeln.de/' },
  { label: 'ashtadhyayi.com', href: 'https://ashtadhyayi.com/' },
  { label: 'indic-dict', href: 'https://github.com/indic-dict' },
  { label: 'IndoWordNet', href: 'https://www.cfilt.iitb.ac.in/indowordnet/' },
  { label: 'Sanskrit Heritage', href: 'https://sanskrit.inria.fr/' }
] as const;

function Footer() {
  return (
    <footer className="mt-6">
      <div
        aria-hidden
        className="mx-auto h-px max-w-7xl bg-linear-to-r from-transparent via-border to-transparent"
      />
      <div className="mx-auto flex max-w-7xl flex-wrap items-center justify-center gap-x-4 gap-y-1.5 px-3 py-6 text-xs text-muted-foreground sm:px-6">
        <span>Data from</span>
        {SOURCES.map(({ label, href }) => (
          <a
            key={href}
            href={href}
            target="_blank"
            rel="noopener noreferrer"
            className="underline-offset-4 transition-colors hover:text-foreground hover:underline"
          >
            {label}
          </a>
        ))}
      </div>
    </footer>
  );
}
