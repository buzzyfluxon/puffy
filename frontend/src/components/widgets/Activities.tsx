import { Download, MessageSquare, Music, PhoneIncoming } from 'lucide-react';
import type { LucideIcon } from 'lucide-react';
import { useState } from 'react';
import { invoke } from '../../lib/bridge';
import { useWidgetsStore } from '../../stores/widgetsStore';
import type { WidgetOptions } from '../../types/widgets';
import { Button } from '../ui/Button';
import { Switch } from '../ui/Switch';
import { ACTIVITIES } from './catalog';

export function Activities({ options }: { options: WidgetOptions }) {
  const apply = useWidgetsStore((s) => s.apply);
  const shown = options.notchShow;
  const toggle = (id: string) => apply({ notchShow: ACTIVITIES.map((item) => item.id).filter((other) => (other === id ? !shown.includes(id) : shown.includes(other))) });
  return (
    <ul className="grid gap-x-8 sm:grid-cols-2" aria-label="What the motion island shows">
      {ACTIVITIES.map(({ id, label, hint, icon: Icon }) => (
        <li key={id} className="flex items-center gap-3 border-t border-border py-2">
          <Icon size={16} className={shown.includes(id) ? 'shrink-0 text-accent' : 'shrink-0 text-faint'} aria-hidden />
          <div className="min-w-0 flex-1">
            <p className="text-[13px] font-medium text-text">{label}</p>
            <p className="text-[11.5px] leading-snug text-muted">{hint}</p>
          </div>
          <Switch label={`Show in the motion island: ${label}`} checked={shown.includes(id)} onChange={() => toggle(id)} />
        </li>
      ))}
    </ul>
  );
}

const SAMPLES: { id: string; label: string; icon: LucideIcon }[] = [
  { id: 'call', label: 'Show a call', icon: PhoneIncoming },
  { id: 'music', label: 'Show music', icon: Music },
  { id: 'download', label: 'Show a download', icon: Download },
  { id: 'message', label: 'Show a message', icon: MessageSquare },
];

export function TryNotch() {
  const running = useWidgetsStore((s) => s.status?.running ?? false);
  const [error, setError] = useState<string | null>(null);
  const show = async (what: string) => {
    setError(null);
    try {
      await invoke('widgets_try_island', { what });
    } catch (reason) {
      setError(String(reason));
    }
  };
  return (
    <div className="flex flex-col gap-2">
      <div className="flex flex-wrap gap-2">
        {SAMPLES.map(({ id, label, icon }) => <Button key={id} size="sm" variant="secondary" icon={icon} disabled={!running} onClick={() => void show(id)}>{label}</Button>)}
      </div>
      {!running && <p className="text-[11.5px] text-muted">Turn the widgets on first.</p>}
      {error && <p role="alert" className="text-[11.5px] text-bad">{error}</p>}
    </div>
  );
}
