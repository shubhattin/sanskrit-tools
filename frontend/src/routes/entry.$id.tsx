import { Link, createFileRoute } from '@tanstack/react-router';
import { useQuery } from '@tanstack/react-query';
import { ArrowLeftIcon, ArrowRightIcon, type LucideIcon } from 'lucide-react';
import { browseQuery, entryQuery } from '@/lib/api/client';
import { Button, buttonVariants } from '@/components/ui/button';
import { Skeleton } from '@/components/ui/skeleton';
import {
  Empty,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle
} from '@/components/ui/empty';
import { EntrySenses, SutraDhatuLinks } from '@/components/dict/entry';
import { DataList } from '@/components/dict/entry-data';
import { DirectionTag } from '@/components/dict/filter';
import { KIND_ACCENT } from '@/components/dict/kind';
import { InflectionSection } from '@/components/dict/paradigm';
import type { BrowseItem, Dictionary } from '@/lib/api/types';
import { cn } from '@/lib/utils';

export const Route = createFileRoute('/entry/$id')({
  component: EntryPage
});

function EntryPage() {
  const { id } = Route.useParams();
  const entryId = Number(id);
  const valid = Number.isInteger(entryId) && entryId > 0;
  const query = useQuery({ ...entryQuery(entryId), enabled: valid });

  if (!valid) {
    return (
      <Empty>
        <EmptyHeader>
          <EmptyTitle>Invalid entry</EmptyTitle>
          <EmptyDescription>“{id}” is not a valid entry id.</EmptyDescription>
        </EmptyHeader>
        <Link to="/" search={{}} className={buttonVariants({ variant: 'outline', size: 'sm' })}>
          Back to search
        </Link>
      </Empty>
    );
  }

  if (query.isPending) {
    return (
      <div className="flex flex-col gap-4" role="status" aria-label="Loading entry">
        <Skeleton className="h-5 w-40" />
        <Skeleton className="h-72 rounded-3xl" />
      </div>
    );
  }

  if (query.isError) {
    return (
      <Empty>
        <EmptyHeader>
          <EmptyMedia variant="icon">
            <ArrowLeftIcon aria-hidden />
          </EmptyMedia>
          <EmptyTitle>Entry not found</EmptyTitle>
          <EmptyDescription>{query.error.message}</EmptyDescription>
        </EmptyHeader>
        <Link to="/" search={{}} className={buttonVariants({ variant: 'outline', size: 'sm' })}>
          Back to search
        </Link>
      </Empty>
    );
  }

  const { entry, dictionary } = query.data;
  return (
    <div className="flex flex-col gap-4">
      <nav aria-label="Breadcrumb" className="text-sm text-muted-foreground">
        <Link to="/dict" className="underline-offset-4 hover:text-foreground hover:underline">
          Library
        </Link>
        <span aria-hidden> / </span>
        <Link
          to="/dict/$slug"
          params={{ slug: dictionary.slug }}
          search={{ seq: entry.seq }}
          className="font-devanagari underline-offset-4 hover:text-foreground hover:underline"
        >
          {dictionary.short_name}
        </Link>
      </nav>
      <div className="grid gap-5 lg:grid-cols-[minmax(0,1fr)_16rem] lg:items-start lg:gap-6">
        <div className="flex min-w-0 flex-col gap-5">
          <article className="hero-card animate-surface flex flex-col rounded-3xl p-5 sm:p-8">
            <div className="flex flex-wrap items-center gap-2">
              <span
                className={cn(
                  'rounded-md px-1.5 py-0.5 font-devanagari text-xs font-bold ring-1',
                  KIND_ACCENT[dictionary.kind].badge
                )}
              >
                {dictionary.short_name}
              </span>
              <span className="text-sm text-muted-foreground">{dictionary.name}</span>
              <DirectionTag dictionary={dictionary} />
            </div>
            <h1 className="deva-display mt-2 text-4xl sm:text-5xl">{entry.headword}</h1>
            <div className="mt-4 flex flex-col gap-3 border-t border-border/70 pt-4">
              <EntrySenses senses={entry.senses} />
              <DataList slug={dictionary.slug} data={entry.data} />
              <SutraDhatuLinks entry={entry} />
            </div>
          </article>
          {/* English headwords do not inflect. */}
          {dictionary.src_lang === 'en' ? null : <InflectionSection query={entry.headword} />}
        </div>
        <BrowseNearby dictionary={dictionary} seq={entry.seq} currentId={entry.id} />
      </div>
    </div>
  );
}

/** The entries around this one in the book. */
function BrowseNearby({
  dictionary,
  seq,
  currentId
}: {
  dictionary: Dictionary;
  seq: number;
  currentId: number;
}) {
  const browse = useQuery(browseQuery({ slug: dictionary.slug, seq, before: 4, after: 5 }));
  const items = browse.data?.items ?? [];
  const idx = items.findIndex((i) => i.id === currentId);
  if (browse.isError) return null;
  return (
    <nav
      aria-label={`Nearby in ${dictionary.short_name}`}
      className="rounded-2xl border bg-card p-3 shadow-(--elevation-1) lg:sticky lg:top-20"
    >
      <div className="flex items-center gap-1 pb-2 pl-2">
        <h2 className="mr-auto text-sm font-medium text-muted-foreground">Nearby in the book</h2>
        <StepLink item={items[idx - 1]} label="Previous entry" icon={ArrowLeftIcon} />
        <StepLink
          item={idx >= 0 ? items[idx + 1] : undefined}
          label="Next entry"
          icon={ArrowRightIcon}
        />
      </div>
      {browse.isPending ? (
        <div className="flex flex-col gap-1.5" role="status" aria-label="Loading nearby entries">
          {Array.from({ length: 10 }).map((_, i) => (
            <Skeleton key={i} className="h-7 rounded-lg" />
          ))}
        </div>
      ) : (
        <ul className="flex flex-col">
          {items.map((item) => {
            const current = item.id === currentId;
            return (
              <li key={item.id}>
                <Link
                  to="/entry/$id"
                  params={{ id: String(item.id) }}
                  aria-current={current ? 'page' : undefined}
                  className={cn(
                    'block truncate rounded-lg px-2 py-1 font-devanagari text-[15px] transition-colors focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none',
                    current
                      ? 'bg-primary/10 font-semibold text-primary'
                      : 'text-foreground/85 hover:bg-muted hover:text-foreground'
                  )}
                >
                  {item.headword}
                </Link>
              </li>
            );
          })}
        </ul>
      )}
    </nav>
  );
}

function StepLink({
  item,
  label,
  icon: Icon
}: {
  item: BrowseItem | undefined;
  label: string;
  icon: LucideIcon;
}) {
  if (!item)
    return (
      <Button variant="ghost" size="icon-sm" disabled aria-label={label}>
        <Icon aria-hidden />
      </Button>
    );
  return (
    <Link
      to="/entry/$id"
      params={{ id: String(item.id) }}
      aria-label={`${label}: ${item.headword}`}
      title={item.headword}
      className={buttonVariants({ variant: 'ghost', size: 'icon-sm' })}
    >
      <Icon aria-hidden />
    </Link>
  );
}
