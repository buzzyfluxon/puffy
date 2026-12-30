import { cn } from '../../lib/cn';
import type { Monitor } from '../../types/displayColor';
import { onRadioKeys } from '../ui/radioKeys';
import { ALL, monitorName } from './monitors';

export function MonitorPicker({ monitors, selected, onSelect }: { monitors: Monitor[]; selected: string; onSelect: (key: string) => void }) {
  const left = Math.min(...monitors.map((m) => m.x));
  const top = Math.min(...monitors.map((m) => m.y));
  const width = Math.max(...monitors.map((m) => m.x + m.width)) - left;
  const height = Math.max(...monitors.map((m) => m.y + m.height)) - top;
  const choice = (key: string) => ({ role: 'radio', 'aria-checked': selected === key, tabIndex: selected === key ? 0 : -1, onClick: () => onSelect(key) }) as const;
  const look = (key: string) => (selected === key ? 'border-[var(--accent)] bg-[rgb(var(--accent-rgb)/0.1)]' : 'border-border hover:bg-[var(--hover)]');
  return (
    <div role="radiogroup" aria-label="Monitor to change" onKeyDown={onRadioKeys} className="flex flex-wrap items-center justify-center gap-x-6 gap-y-3">
      <div className="relative w-full" style={{ aspectRatio: `${width} / ${height}`, maxWidth: Math.min(560, (150 * width) / height) }}>
        {monitors.map((monitor) => (
          <button
            key={monitor.key} type="button" {...choice(monitor.key)}
            aria-label={`Display ${monitor.number}: ${monitorName(monitor)}, ${monitor.width} by ${monitor.height}${monitor.on ? ', colours on' : ''}`}
            className="absolute p-[2px]"
            style={{ left: `${((monitor.x - left) / width) * 100}%`, top: `${((monitor.y - top) / height) * 100}%`, width: `${(monitor.width / width) * 100}%`, height: `${(monitor.height / height) * 100}%` }}
          >
            <span className={cn('flex h-full w-full flex-col items-center justify-center overflow-hidden rounded-[10px] border px-1 transition-colors', look(selected === ALL ? ALL : monitor.key))}>
              <span className="font-display text-[22px] font-semibold leading-tight text-text">{monitor.number}</span>
              <span className="max-w-full truncate text-[11.5px] font-medium text-text">{monitorName(monitor)}</span>
              <span className="max-w-full truncate text-[11px] text-muted">
                {monitor.width} × {monitor.height}
                {monitor.on && <span className="font-medium text-accent"> · On</span>}
              </span>
            </span>
          </button>
        ))}
      </div>
      {monitors.length > 1 && (
        <button type="button" {...choice(ALL)} aria-label="All monitors" className={cn('rounded-full border px-4 py-2 text-[12.5px] font-medium text-text transition-colors', look(ALL))}>
          All monitors
        </button>
      )}
    </div>
  );
}
