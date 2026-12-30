import { ExternalLink } from 'lucide-react';
import { cn } from '../../lib/cn';
import { openPath } from '../../lib/links';
import { useWidgetsStore } from '../../stores/widgetsStore';
import type { WidgetOptions, WidgetScreen } from '../../types/widgets';
import { Button } from '../ui/Button';
import { toggleScreen, withoutBar } from './screens';
import { Note } from './WidgetsFrame';

function Tile({ screen, on, last, top, onToggle }: { screen: WidgetScreen; on: boolean; last: boolean; top: boolean; onToggle: () => void }) {
  const name = screen.name || 'Built-in screen';
  return (
    <button
      type="button"
      role="switch"
      aria-checked={on}
      aria-label={`Bar on display ${screen.number}: ${name}`}
      aria-disabled={last}
      title={last ? 'At least one screen needs the bar.' : undefined}
      onClick={() => !last && onToggle()}
      className={cn('flex min-w-[168px] flex-1 flex-col gap-2.5 rounded-[var(--r-md)] border p-3 text-left transition-colors', on ? 'border-[var(--accent)]' : 'border-border hover:bg-[var(--hover)]', last && 'cursor-default')}
      style={{ background: on ? 'rgb(var(--accent-rgb) / 0.08)' : undefined }}
    >
      <span
        className="relative mx-auto block h-[92px] max-w-full overflow-hidden rounded-[8px] border border-border"
        style={{ aspectRatio: `${screen.width} / ${screen.height}`, background: 'var(--surface-sunken)' }}
        aria-hidden
      >
        <span className="absolute inset-0 grid place-items-center font-display text-[26px] font-semibold text-faint">{screen.number}</span>
        {on ? (
          <span className={cn('absolute inset-x-0 flex justify-center gap-1', top ? 'top-1.5' : 'bottom-1.5')}>
            {[18, 34, 18].map((width, index) => (
              <span key={index} className="block h-[7px] rounded-full bg-accent" style={{ width }} />
            ))}
          </span>
        ) : (
          <span className="absolute inset-x-0 bottom-0 flex h-[9px] items-center justify-center gap-1" style={{ background: 'rgb(var(--widget-taskbar-rgb) / 0.9)' }}>
            {[0, 1, 2, 3].map((index) => (
              <span key={index} className="block h-[5px] w-[5px] rounded-[1px]" style={{ background: 'var(--widget-taskbar-icon)' }} />
            ))}
          </span>
        )}
      </span>
      <span className="min-w-0">
        <span className="block truncate text-[13px] font-semibold text-text">
          Display {screen.number}: {name}
        </span>
        <span className="block text-[11.5px] text-muted">
          {screen.width} × {screen.height}
          {screen.primary && ', main screen'}
        </span>
        <span className={cn('mt-1 block text-[11.5px] font-medium', on ? 'text-accent' : 'text-muted')}>{on ? 'Shows the widgets' : 'Shows the Windows taskbar'}</span>
      </span>
    </button>
  );
}

export function ScreenPicker({ options }: { options: WidgetOptions }) {
  const screens = useWidgetsStore((s) => s.status?.screens);
  const apply = useWidgetsStore((s) => s.apply);
  if (!screens || screens.length === 0) return <p className="text-[12.5px] text-muted">No screen was found.</p>;
  if (screens.length === 1) {
    const [only] = screens;
    return <p className="text-[12.5px] text-muted">Only {only?.name || 'one screen'} is connected. Connect another one to choose where the bar appears.</p>;
  }
  const off = withoutBar(options, screens);
  const bare = screens.filter((screen) => off.includes(screen.key) && !screen.taskbar);
  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-wrap gap-2.5">
        {screens.map((screen) => {
          const on = !off.includes(screen.key);
          return (
            <Tile
              key={screen.key} screen={screen} on={on} top={options.edge === 'top'}
              last={on && off.length === screens.length - 1}
              onToggle={() => apply(toggleScreen(options, screens, screen.key))}
            />
          );
        })}
      </div>
      {bare.length > 0 && (
        <Note tone="warn">
          <div className="flex flex-wrap items-center justify-between gap-x-4 gap-y-2">
            <span className="min-w-[200px] flex-1">
              Windows is set to show its taskbar on the main screen only, so {bare.map((screen) => `display ${screen.number}`).join(' and ')} would have none. Turn on “Show my taskbar on all displays” in Windows.
            </span>
            <Button size="sm" variant="secondary" icon={ExternalLink} onClick={() => openPath('ms-settings:taskbar')}>
              Taskbar settings
            </Button>
          </div>
        </Note>
      )}
    </div>
  );
}
