import { Check, Image, Monitor, Pipette } from 'lucide-react';
import { useEffect, useState } from 'react';
import { cn } from '../../lib/cn';
import { useWidgetsStore } from '../../stores/widgetsStore';
import { onRadioKeys } from '../ui/radioKeys';
import { useWallpaper } from './useWallpaper';

const SWATCHES = { midnight: 'Sapphire', cyan: 'Cyan', blue: 'Blue', violet: 'Violet', ember: 'Red', amber: 'Amber', lime: 'Lime' };

const FIRST_COLOUR = '#0a84ff';

interface Swatch {
  label: string;
  colour: string;
}

function useSwatches(): Swatch[] {
  const [swatches, setSwatches] = useState<Swatch[]>([]);
  useEffect(() => {
    const style = getComputedStyle(document.documentElement);
    setSwatches(
      Object.entries(SWATCHES)
        .map(([name, label]) => ({ label, colour: style.getPropertyValue(`--swatch-${name}`).trim() }))
        .filter(({ colour }) => /^#[0-9a-f]{6}$/i.test(colour)),
    );
  }, []);
  return swatches;
}

export function AccentPicker({ value }: { value: string }) {
  const { accent: ofWallpaper } = useWallpaper();
  const set = useWidgetsStore((s) => s.set);
  const swatches = useSwatches();
  const own = value.startsWith('#') && !swatches.some(({ colour }) => colour.toLowerCase() === value.toLowerCase());
  const chip = 'inline-flex h-8 items-center gap-1.5 rounded-full border px-3 text-[12px] font-medium transition-colors';
  const chosen = 'border-accent text-text';
  const other = 'border-[var(--border)] text-muted hover:text-text';
  const all = [...swatches, ...(own ? [{ label: 'Your colour', colour: value }] : [])];
  const stop = (chosenNow: boolean) => (chosenNow ? 0 : -1);
  return (
    <div className="flex flex-wrap items-center gap-2">
      <div role="radiogroup" aria-label="Accent colour" onKeyDown={onRadioKeys} className="contents">
        <button type="button" role="radio" aria-checked={value === ''} tabIndex={stop(value === '')} className={cn(chip, value === '' ? chosen : other)} onClick={() => set('accent', '')}>
          {ofWallpaper ? <span className="h-3 w-3 rounded-full" style={{ background: ofWallpaper }} aria-hidden /> : <Image size={13} aria-hidden />} Wallpaper
        </button>
        <button type="button" role="radio" aria-checked={value === 'windows'} tabIndex={stop(value === 'windows')} className={cn(chip, value === 'windows' ? chosen : other)} onClick={() => set('accent', 'windows')}>
          <Monitor size={13} aria-hidden /> Windows
        </button>
        {all.map(({ label, colour }) => {
          const selected = colour.toLowerCase() === value.toLowerCase();
          return (
            <button
              key={colour} type="button" role="radio" aria-checked={selected} tabIndex={stop(selected)} aria-label={label} title={label} onClick={() => set('accent', colour)}
              className="grid h-8 w-8 place-items-center rounded-full" style={{ background: colour, outline: selected ? '2px solid var(--text)' : undefined, outlineOffset: 2 }}
            >
              {selected && <Check size={14} style={{ color: 'var(--on-bad)' }} aria-hidden />}
            </button>
          );
        })}
      </div>
      <label className={cn(chip, other, 'relative cursor-pointer focus-within:border-accent focus-within:text-text')} title="Any other colour">
        <Pipette size={13} aria-hidden /> Your own
        <input type="color" aria-label="Choose your own colour" value={value.startsWith('#') ? value : (ofWallpaper ?? FIRST_COLOUR)} onChange={(event) => set('accent', event.target.value)} className="absolute inset-0 cursor-pointer opacity-0" />
      </label>
    </div>
  );
}
