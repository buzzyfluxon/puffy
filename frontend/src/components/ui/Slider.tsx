import { useState, type CSSProperties } from 'react';

export function Slider({ label, value, min, max, suffix = '', onSlide, onCommit }: {
  label: string; value: number; min: number; max: number; suffix?: string;
  onSlide: (value: number) => void;
  onCommit: () => void;
}) {
  const [typed, setTyped] = useState<string | null>(null);
  const take = () => {
    const number = Number(typed?.replace('%', ''));
    if (typed !== null && typed.trim() !== '' && Number.isFinite(number)) {
      onSlide(Math.min(max, Math.max(min, Math.round(number))));
      onCommit();
    }
    setTyped(null);
  };
  const at = `${((value - min) / (max - min)) * 100}%`;
  return (
    <div className="flex items-center gap-3 text-[12.5px] text-muted">
      <span className="w-[88px] shrink-0">{label}</span>
      <input
        type="range" min={min} max={max} step={1} value={value} aria-label={label} aria-valuetext={`${value}${suffix}`}
        className="grade-range min-w-0 flex-1" style={{ '--from': '0%', '--to': at } as CSSProperties}
        onChange={(event) => onSlide(Number(event.target.value))}
        onPointerUp={onCommit} onKeyUp={onCommit} onBlur={onCommit}
      />
      <input
        className="field tabular !h-7 w-[58px] !px-2 text-right font-semibold" aria-label={`${label} value`} inputMode="numeric"
        value={typed ?? `${value}${suffix}`}
        onFocus={(event) => event.target.select()}
        onChange={(event) => setTyped(event.target.value)}
        onBlur={take}
        onKeyDown={(event) => {
          if (event.key === 'Enter') take();
          if (event.key === 'Escape') setTyped(null);
        }}
      />
    </div>
  );
}
