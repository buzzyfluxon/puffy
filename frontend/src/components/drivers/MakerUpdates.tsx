import { ArrowRight, ExternalLink, EyeOff } from 'lucide-react';
import { openLink } from '../../lib/links';
import type { MakerUpdate, SourceState } from '../../types/drivers';
import { Button, IconButton } from '../ui/Button';
import { GlassCard } from '../ui/GlassCard';
import { Tooltip } from '../ui/Tooltip';

export function Versions({ from, to }: { from: string | null; to: string | null }) {
  return (
    <span className="tabular inline-flex items-center gap-1.5 whitespace-nowrap text-[12px]">
      <span className="text-muted">{from || 'Version unknown'}</span>
      {to && (
        <>
          <ArrowRight size={12} className="text-faint" aria-label="to" />
          <span className="font-semibold text-text">{to}</span>
        </>
      )}
    </span>
  );
}

export function MakerUpdates({ updates, onIgnore }: { updates: MakerUpdate[]; onIgnore: (id: string) => void }) {
  if (updates.length === 0) return null;
  return (
    <GlassCard title="Newer at the maker" subtitle="These come with their own setup. Download them from the maker’s page and run them.">
      <ul className="flex flex-col gap-2">
        {updates.map((update) => (
          <li key={update.id} className="flex flex-wrap items-center gap-x-4 gap-y-2 rounded-[var(--r-md)] px-3.5 py-3" style={{ background: 'var(--surface-sunken)' }}>
            <div className="min-w-[220px] flex-1">
              <p className="text-[13px] font-semibold text-text">{update.name}</p>
              <p className="truncate text-[11.5px] text-muted">
                {update.device}
                {update.date && ` · ${update.date}`}
                {update.size && ` · ${update.size}`}
              </p>
            </div>
            <Versions from={update.installed} to={update.latest} />
            <span className="flex items-center gap-1.5">
              <Button size="sm" variant="primary" icon={ExternalLink} onClick={() => openLink(update.url)}>
                Get it from {update.maker}
              </Button>
              <IconButton icon={EyeOff} size={14} label={`Ignore ${update.name} ${update.latest}`} onClick={() => onIgnore(update.id)} />
            </span>
          </li>
        ))}
      </ul>
    </GlassCard>
  );
}

export function Sources({ sources }: { sources: SourceState[] }) {
  return (
    <span className="inline-flex flex-wrap items-center gap-x-3 gap-y-1">
      {sources.map(({ name, ok, error }) => (
        <Tooltip key={name} content={ok ? `${name} was checked` : (error ?? 'No answer')}>
          <span className="inline-flex items-center gap-1.5">
            <span className="h-1.5 w-1.5 rounded-full" style={{ background: ok ? 'var(--good)' : 'var(--warn)' }} aria-hidden />
            {name}
            {!ok && <span className="text-faint">(no answer)</span>}
          </span>
        </Tooltip>
      ))}
    </span>
  );
}
