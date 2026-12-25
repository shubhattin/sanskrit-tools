// The Cheda reader in a dialog over another page (the agent's chat): the text as it was handed over,
// choices kept while the dialog is open, nothing saved to the library. Loaded when first opened.
import { useState } from 'react';
import { setChedaPrefs, type Choices } from '@/lib/vidyut/cheda-store';
import type { View } from './passage';
import { Reader, useReaderAccount } from './reader';

export default function ChedaEmbed({ text }: { text: string }) {
  const account = useReaderAccount();
  const [choices, setChoices] = useState<Choices>({});
  const [view, setView] = useState<View>('text');
  return (
    <Reader
      text={text}
      choices={choices}
      onChoices={setChoices}
      onLang={(lang) => setChedaPrefs({ lang })}
      account={account}
      view={view}
      onView={setView}
      embedded
    />
  );
}
