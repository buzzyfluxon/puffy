import { AppWindow, Image, Pipette } from 'lucide-react';
import { cn } from '../../lib/cn';
import { useWidgetsStore } from '../../stores/widgetsStore';
import { onRadioKeys } from '../ui/radioKeys';
import { useWallpaper } from './useWallpaper';

const FIRST_COLOUR = '#1f1f23';

const CHOICES = [
  { value: 'app', label: 'Like the app', icon: AppWindow },
  { value: '', label: 'Wallpaper', icon: Image },
] as const;

export function BarColourPicker({ value }: { value: string }) {
  const set = useWidgetsStore((s) => s.set);
  const { accent } = useWallpaper();
  const own = value.startsWith('#');
  const chip = (on: boolean) => cn('inline-flex h-8 items-center gap-1.5 rounded-full border px-3 text-[12px] font-medium transition-colors', on ? 'border-accent text-text' : 'border-[var(--border)] text-muted hover:text-text');
  return (
    <div className="flex flex-wrap items-center gap-2">
      <div role="radiogroup" aria-label="Colour of the bar" onKeyDown={onRadioKeys} className="contents">
        {CHOICES.map(({ value: choice, label, icon: Icon }, index) => (
          <button key={choice} type="button" role="radio" aria-checked={value === choice} tabIndex={value === choice || (own && index === 0) ? 0 : -1} className={chip(value === choice)} onClick={() => set('barColour', choice)}>
            <Icon size={13} aria-hidden /> {label}
          </button>
        ))}
      </div>
      <label className={cn(chip(own), 'relative cursor-pointer focus-within:border-accent focus-within:text-text')} title="Any colour you like">
        {own ? <span className="h-3 w-3 rounded-full border border-[var(--border-strong)]" style={{ background: value }} aria-hidden /> : <Pipette size={13} aria-hidden />} Your own
        <input type="color" aria-label="Choose a colour for the bar" value={own ? value : (accent ?? FIRST_COLOUR)} onChange={(event) => set('barColour', event.target.value)} className="absolute inset-0 cursor-pointer opacity-0" />
      </label>
    </div>
  );
}
