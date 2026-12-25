// How the open tab looks: a small panel on the toolbar with the choices of that tab alone, kept on this
// device.
import type { ReactNode } from 'react';
import { SlidersHorizontalIcon } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Popover, PopoverContent, PopoverTitle, PopoverTrigger } from '@/components/ui/popover';
import { Switch } from '@/components/ui/switch';
import { setChedaPrefs, useChedaPrefs, type DisplayPrefs } from '@/lib/vidyut/cheda-store';
import { Segmented } from '../controls';
import type { View } from './passage';

export function ViewOptions({ view }: { view: View }) {
  return (
    <Popover>
      <PopoverTrigger
        render={
          <Button
            variant="ghost"
            size="icon-sm"
            aria-label="View options"
            title="View options: how this tab looks"
          />
        }
      >
        <SlidersHorizontalIcon aria-hidden />
      </PopoverTrigger>
      <PopoverContent align="end" sideOffset={8} className="w-72 gap-1 rounded-xl p-3">
        <PopoverTitle className="pb-1 text-xs font-semibold text-muted-foreground">
          View options · {NAMES[view]}
        </PopoverTitle>
        <Options view={view} />
      </PopoverContent>
    </Popover>
  );
}

const deva = (text: string) => <span className="font-devanagari">{text}</span>;

const NAMES: Record<View, ReactNode> = {
  text: 'Text',
  padas: deva('पदच्छेदः'),
  outline: deva('खण्डान्वयः'),
  table: 'Table'
};

function Options({ view }: { view: View }) {
  const { underline, padaStyle, outlineBoxed } = useChedaPrefs();
  switch (view) {
    case 'text':
      return (
        <>
          <Row label="Underlines">
            <Segmented
              size="sm"
              label="Underlines"
              value={underline}
              onChange={(v) => setChedaPrefs({ underline: v })}
              options={[
                { id: 'color', label: 'Color', hint: 'Each word in the colour of its class' },
                { id: 'subtle', label: 'Subtle', hint: 'One thin, quiet line' },
                { id: 'off', label: 'Off' }
              ]}
            />
          </Row>
          <Toggle pref="showAnvaya" label={<>Show {deva('अन्वयः')}</>} />
          <Toggle pref="hoverAgree" label="Light up agreeing words" />
        </>
      );
    case 'padas':
      return (
        <>
          <Row label="Layout">
            <Segmented
              size="sm"
              label="Layout"
              value={padaStyle}
              onChange={(v) => setChedaPrefs({ padaStyle: v })}
              options={[
                { id: 'inline', label: 'Inline', hint: 'Running words' },
                { id: 'cards', label: 'Cards', hint: 'A card for each word, with its grammar' }
              ]}
            />
          </Row>
          {padaStyle === 'inline' ? (
            <Toggle pref="padaGlosses" label="Meanings under the words" />
          ) : null}
        </>
      );
    case 'outline':
      return (
        <>
          <Row label="Layout">
            <Segmented
              size="sm"
              label="Layout"
              value={outlineBoxed ? 'boxed' : 'plain'}
              onChange={(v) => setChedaPrefs({ outlineBoxed: v === 'boxed' })}
              options={[
                { id: 'plain', label: 'Plain' },
                { id: 'boxed', label: 'Boxed' }
              ]}
            />
          </Row>
          <Toggle pref="outlineVerse" label="Show the verse above" />
          <Toggle pref="outlineGlosses" label="Show meanings" />
        </>
      );
    case 'table':
      return <Toggle pref="hoverAgree" label="Light up agreeing words" />;
  }
}

const ROW = 'flex min-h-8 items-center justify-between gap-3 text-sm';

function Row({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className={ROW}>
      <span>{label}</span>
      {children}
    </div>
  );
}

type Flag = {
  [K in keyof DisplayPrefs]: DisplayPrefs[K] extends boolean ? K : never;
}[keyof DisplayPrefs];

function Toggle({ pref, label }: { pref: Flag; label: ReactNode }) {
  const prefs = useChedaPrefs();
  return (
    <label className={`${ROW} cursor-pointer`}>
      <span>{label}</span>
      <Switch
        size="sm"
        checked={prefs[pref]}
        onCheckedChange={(on) => setChedaPrefs({ [pref]: on })}
      />
    </label>
  );
}
