import { LanguagesIcon, SearchIcon, XIcon } from 'lucide-react';
import { useLipiInput } from '@/components/lipi/typing';
import { InputGroup, InputGroupAddon, InputGroupInput } from '@/components/ui/input-group';
import { Kbd } from '@/components/ui/kbd';
import { Label } from '@/components/ui/label';
import { Spinner } from '@/components/ui/spinner';
import { Switch } from '@/components/ui/switch';

/** Filter field of the sūtra pages: any script, with optional Lipi Lekhika typing. */
export function SutraFilterInput({
  value,
  onChange,
  label,
  placeholder,
  typingPlaceholder,
  pending
}: {
  value: string;
  onChange: (next: string) => void;
  label: string;
  placeholder: string;
  /** Shown instead while Lipi Lekhika typing is on. */
  typingPlaceholder: string;
  pending: boolean;
}) {
  const { props: lipiProps, enabled, setEnabled } = useLipiInput(value, onChange, false);
  return (
    <div className="flex flex-wrap items-center gap-3">
      <form role="search" className="w-full max-w-xl" onSubmit={(e) => e.preventDefault()}>
        <InputGroup className="h-11 rounded-xl">
          <InputGroupAddon>
            <SearchIcon aria-hidden />
          </InputGroupAddon>
          <InputGroupInput
            {...lipiProps}
            placeholder={enabled ? typingPlaceholder : placeholder}
            aria-label={label}
            autoComplete="off"
            autoCapitalize="off"
            spellCheck={false}
            className="font-devanagari text-base"
          />
          {pending ? (
            <InputGroupAddon align="inline-end">
              <Spinner label="Transliterating" />
            </InputGroupAddon>
          ) : null}
          {value ? (
            <InputGroupAddon align="inline-end">
              <button
                type="button"
                aria-label="Clear"
                className="grid size-7 place-items-center rounded-full text-muted-foreground hover:bg-muted hover:text-foreground"
                onClick={() => onChange('')}
              >
                <XIcon className="size-4" aria-hidden />
              </button>
            </InputGroupAddon>
          ) : null}
          <InputGroupAddon align="inline-end">
            <Label
              className="flex cursor-pointer items-center gap-1.5 rounded-md px-1.5 py-1 hover:bg-muted"
              title="Lipi Lekhika typing: Latin → Devanagari as you type (Alt+X)"
            >
              <LanguagesIcon className={enabled ? 'size-4 text-primary' : 'size-4'} aria-hidden />
              <Switch
                size="sm"
                checked={enabled}
                onCheckedChange={setEnabled}
                aria-label="Lipi Lekhika typing"
              />
            </Label>
          </InputGroupAddon>
        </InputGroup>
      </form>
      <p className="text-xs text-muted-foreground">
        Latin text is matched as Devanagari too · <Kbd>Alt</Kbd>+<Kbd>X</Kbd> typing
      </p>
    </div>
  );
}
