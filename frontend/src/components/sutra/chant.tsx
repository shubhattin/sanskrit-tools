// Chant recordings (ashtadhyayi.com): one audio element per `useChant`, so starting a clip stops
// the one before. A pāda's recordings come in one large file, fetched on the first click only.
import { useEffect, useRef, useState } from 'react';
import { useQueryClient } from '@tanstack/react-query';
import { PauseIcon, PlayIcon } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Spinner } from '@/components/ui/spinner';
import { chantKey, sutraPadaAudioQuery, type ChantClip } from '@/lib/ashtadhyayi';
import { cn } from '@/lib/utils';

type Status = 'idle' | 'loading' | 'playing' | 'paused';

interface ChantState {
  /** The clip the status is about. */
  key: string | null;
  status: Status;
  error: string | null;
}

const IDLE: ChantState = { key: null, status: 'idle', error: null };

function playError(e: unknown): string {
  // The download outlived the click, and the browser wants a new one before it plays sound.
  if (e instanceof DOMException && e.name === 'NotAllowedError')
    return 'Ready. Press Listen again to play.';
  return e instanceof Error && e.message === 'missing'
    ? 'No recording of this one.'
    : 'The recording could not be loaded.';
}

export type Chant = ReturnType<typeof useChant>;

export function useChant() {
  const queryClient = useQueryClient();
  const [state, setState] = useState<ChantState>(IDLE);
  const audioRef = useRef<HTMLAudioElement | null>(null);
  /** Bumped by every new request and on unmount, so a late download never starts playing. */
  const requestRef = useRef(0);

  useEffect(
    () => () => {
      requestRef.current += 1;
      const audio = audioRef.current;
      audioRef.current = null;
      if (!audio) return;
      audio.pause();
      audio.removeAttribute('src');
      audio.load();
    },
    []
  );

  const element = () => {
    if (audioRef.current) return audioRef.current;
    const audio = new Audio();
    // The media keys and the browser can pause too, so the status follows the element.
    audio.addEventListener('playing', () => setState((s) => ({ ...s, status: 'playing' })));
    audio.addEventListener('pause', () =>
      setState((s) => (s.status === 'playing' ? { ...s, status: 'paused' } : s))
    );
    audio.addEventListener('ended', () => setState(IDLE));
    audioRef.current = audio;
    return audio;
  };

  const start = async (clip: ChantClip) => {
    const key = chantKey(clip);
    const audio = element();
    const request = ++requestRef.current;
    audio.pause();
    setState({ key, status: 'loading', error: null });
    try {
      const clips = await queryClient.fetchQuery(sutraPadaAudioQuery(clip.adhyaya, clip.pada));
      if (request !== requestRef.current) return;
      const src = clips[key];
      if (!src?.startsWith('data:audio/')) throw new Error('missing');
      audio.src = src;
      await audio.play();
    } catch (e) {
      if (request === requestRef.current) setState({ key, status: 'idle', error: playError(e) });
    }
  };

  const statusOf = (clip: ChantClip): Status =>
    state.key === chantKey(clip) ? state.status : 'idle';

  return {
    statusOf,
    errorOf: (clip: ChantClip) => (state.key === chantKey(clip) ? state.error : null),
    /** Play, pause or resume; while it loads, a click gives it up. */
    toggle: (clip: ChantClip) => {
      const status = statusOf(clip);
      const audio = audioRef.current;
      if (status === 'playing') audio?.pause();
      else if (status === 'paused' && audio) void audio.play().catch(() => setState(IDLE));
      else if (status === 'loading') {
        requestRef.current += 1;
        void queryClient.cancelQueries({
          queryKey: ['ashtadhyayi', 'audio', clip.adhyaya, clip.pada]
        });
        audio?.pause();
        setState(IDLE);
      } else void start(clip);
    }
  };
}

/** Play / pause for one recording. Without `children` it is a round icon button. */
export function ChantButton({
  chant,
  clip,
  name,
  children,
  className
}: {
  chant: Chant;
  clip: ChantClip;
  /** What is chanted, for screen readers. */
  name: string;
  /** The label at rest ("Listen", "Chant all 14"). */
  children?: string;
  className?: string;
}) {
  const status = chant.statusOf(clip);
  const label =
    status === 'loading' ? 'Loading…' : status === 'playing' ? 'Pause' : (children ?? 'Listen');
  return (
    <Button
      type="button"
      variant="outline"
      size={children ? 'default' : 'icon'}
      aria-label={`${label}: ${name}`}
      title={
        status === 'loading'
          ? 'Downloading the recordings. Click to cancel.'
          : status === 'idle' && clip.adhyaya > 0
            ? 'The first play downloads the recordings of the whole pāda (6 to 19 MB)'
            : undefined
      }
      onClick={() => chant.toggle(clip)}
      className={cn(
        'shrink-0 rounded-full',
        children && 'px-3.5',
        (status === 'playing' || status === 'paused') &&
          'border-primary/40 bg-primary/10 text-primary hover:bg-primary/15 hover:text-primary dark:bg-primary/15',
        className
      )}
    >
      {status === 'loading' ? (
        <Spinner label="Loading" />
      ) : status === 'playing' ? (
        <PauseIcon fill="currentColor" aria-hidden />
      ) : (
        <PlayIcon fill="currentColor" aria-hidden />
      )}
      {children ? label : null}
    </Button>
  );
}

/** Why a clip is not playing, in small print. */
export function ChantError({ chant, clip }: { chant: Chant; clip: ChantClip }) {
  const error = chant.errorOf(clip);
  return error ? (
    <p role="status" className="text-xs text-muted-foreground">
      {error}
    </p>
  ) : null;
}
