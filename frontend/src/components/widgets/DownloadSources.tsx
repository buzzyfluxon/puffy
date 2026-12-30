import { useWidgetsStore } from '../../stores/widgetsStore';
import type { WidgetOptions } from '../../types/widgets';
import { Switch } from '../ui/Switch';
import { DOWNLOAD_SOURCES } from './catalog';

export function DownloadSources({ options }: { options: WidgetOptions }) {
  const apply = useWidgetsStore((s) => s.apply);
  const chosen = options.downloadSources;
  const toggle = (id: string) => apply({ downloadSources: chosen.includes(id) ? chosen.filter((other) => other !== id) : [...chosen, id] });
  return (
    <ul className="flex flex-col divide-y divide-[var(--border)]" aria-label="Where to look for downloads">
      {DOWNLOAD_SOURCES.map(({ id, label, hint }) => (
        <li key={id} className="flex items-center gap-3 py-2">
          <div className="min-w-0 flex-1">
            <p className="text-[13px] font-medium text-text">{label}</p>
            <p className="text-[11.5px] leading-snug text-muted">{hint}</p>
          </div>
          <Switch label={`Downloads of ${label}`} checked={chosen.includes(id)} onChange={() => toggle(id)} />
        </li>
      ))}
    </ul>
  );
}
