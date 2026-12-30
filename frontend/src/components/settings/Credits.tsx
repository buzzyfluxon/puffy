import { ExternalLink } from 'lucide-react';
import { CREDITS } from '../../lib/credits';
import { openLink } from '../../lib/links';
import { Button } from '../ui/Button';

export function Credits() {
  return (
    <ul className="flex flex-col divide-y divide-[var(--border)]">
      {CREDITS.map((credit) => (
        <li key={credit.url} className="grid grid-cols-[minmax(0,1fr)_auto] items-center gap-x-4 gap-y-1 px-2 py-3 sm:grid-cols-[130px_minmax(0,1fr)_auto]">
          <p className="text-[13px] text-muted max-sm:col-span-2 sm:text-right">{credit.project}</p>
          <div className="min-w-0">
            <p className="text-[15px] font-semibold text-text">{credit.by}</p>
            <p className="text-[12px] leading-snug text-muted">
              {credit.note}
              {credit.license && ` ${credit.license} license.`}
            </p>
          </div>
          <Button size="sm" variant="ghost" icon={ExternalLink} aria-label={`Open ${credit.project} by ${credit.by} on GitHub`} onClick={() => openLink(credit.url)}>
            GitHub
          </Button>
        </li>
      ))}
    </ul>
  );
}
