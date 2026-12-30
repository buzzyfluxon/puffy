import { RotateCcw } from 'lucide-react';
import { useState } from 'react';
import type { CSSProperties } from 'react';
import { IconButton } from '../ui/Button';
import { written } from './controls';
import type { SliderSpec } from './controls';

export function GradeSlider({ title, value, min, max, neutral, shown, reset, disabled = false, note, tone, onSlide, onCommit, onReset }: {
  title: string; value: number; min: number; max: number; shown?: SliderSpec['shown'];
  neutral: number;
  reset: boolean;
  disabled?: boolean;
  note?: string | undefined;
  tone?: string | undefined;
  onSlide: (value: number) => void;
  onCommit: () => void;
  onReset: () => void;
}) {
  const scale = shown === 'gamma' ? 100 : 1;
  const at = (v: number) => `${((v - min) / (max - min)) * 100}%`;
  const [typed, setTyped] = useState<string | null>(null);
  const take = () => {
    const number = Number(typed?.replace(',', '.').replace('°', ''));
    if (typed !== null && typed.trim() !== '' && Number.isFinite(number)) {
      onSlide(Math.min(max, Math.max(min, Math.round(number * scale))));
      onCommit();
    }
    setTyped(null);
  };
  return (
    <div className="flex flex-col gap-0.5">
      <div className="flex items-center justify-between gap-2">
        <span className="min-w-0 text-[12.5px] font-medium text-text">{title}</span>
        <span className="flex items-center gap-1">
          <input
            className="field tabular !h-7 w-[64px] !px-2 text-right font-semibold disabled:opacity-40" aria-label={`${title} value`} inputMode="decimal" disabled={disabled}
            value={typed ?? written(value, shown)}
            onFocus={(event) => event.target.select()}
            onChange={(event) => setTyped(event.target.value)}
            onBlur={take}
            onKeyDown={(event) => {
              if (event.key === 'Enter') take();
              if (event.key === 'Escape') setTyped(null);
            }}
          />
          <IconButton icon={RotateCcw} size={13} label={`Back to default: ${title}`} disabled={disabled || !reset} onClick={onReset} className="disabled:opacity-25" />
        </span>
      </div>
      <input
        type="range" min={min} max={max} step={1} value={value} disabled={disabled} aria-label={title} aria-valuetext={written(value, shown)}
        className="grade-range" style={{ '--from': at(Math.min(neutral, value)), '--to': at(Math.max(neutral, value)), ...(tone ? { '--tone': tone } : {}) } as CSSProperties}
        onChange={(event) => onSlide(Number(event.target.value))}
        onPointerUp={onCommit} onKeyUp={onCommit} onBlur={onCommit} onDoubleClick={onReset}
      />
      {note && <span className="text-[11.5px] text-muted">{note}</span>}
    </div>
  );
}
