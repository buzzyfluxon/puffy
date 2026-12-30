import { Download, ExternalLink, Gamepad2 } from 'lucide-react';
import { openLink } from '../../lib/links';
import type { GearItem, GearStatus } from '../../types/drivers';
import { Button } from '../ui/Button';
import { Badge } from '../ui/Display';
import { GlassCard } from '../ui/GlassCard';
import type { Tone } from '../ui/tone';
import { Versions } from './MakerUpdates';
import { gearText } from './programs';

const STATUS: Record<GearStatus, { label: string; tone: Tone | 'neutral' }> = {
  outdated: { label: 'Update available', tone: 'warn' },
  upToDate: { label: 'Up to date', tone: 'good' },
  notInstalled: { label: 'Not installed', tone: 'neutral' },
  noList: { label: 'Check by hand', tone: 'neutral' },
};

export function GearCard({ gear, unnamed, busy, onUpdate }: { gear: GearItem[]; unnamed: boolean; busy: string[] | null; onUpdate: (id: string) => void }) {
  return (
    <GlassCard title="Mouse, keyboard and controller" subtitle="Recognised by their USB number. Your devices are not changed, only their software is looked up.">
      {gear.length === 0 && (
        <p className="flex items-center gap-2.5 text-[12.5px] text-muted">
          <Gamepad2 size={16} className="shrink-0 text-faint" aria-hidden /> No device of a known maker is connected, and none of their programs is installed.
        </p>
      )}
      <ul className="grid gap-2.5 md:grid-cols-2">
        {gear.map((item) => {
          const { label, tone } = STATUS[item.status];
          const { wingetId } = item;
          return (
            <li key={item.maker} className="flex min-w-0 flex-col gap-2 rounded-[var(--r-md)] p-3.5" style={{ background: 'var(--surface-sunken)' }}>
              <div className="flex items-start justify-between gap-3">
                <div className="min-w-0">
                  <p className="truncate text-[13.5px] font-semibold text-text">{item.maker}</p>
                  <p className="truncate text-[11.5px] text-muted">{item.program ?? (item.connected ? 'Connected' : '')}</p>
                </div>
                <Badge tone={tone}>{label}</Badge>
              </div>
              <p className="text-[12px] leading-snug text-muted">{gearText(item)}</p>
              <div className="mt-auto flex flex-wrap items-center justify-between gap-2">
                {item.program ? <Versions from={item.installed} to={item.status === 'outdated' ? item.latest : null} /> : <span />}
                {wingetId ? (
                  <Button size="sm" variant="primary" icon={Download} loading={busy?.includes(wingetId) ?? false} disabled={busy !== null} onClick={() => onUpdate(wingetId)}>
                    Update
                  </Button>
                ) : (
                  <Button size="sm" variant={item.status === 'outdated' ? 'primary' : 'secondary'} icon={ExternalLink} onClick={() => openLink(item.page)}>
                    {item.maker} page
                  </Button>
                )}
              </div>
            </li>
          );
        })}
      </ul>
      {unnamed && (
        <p className="mt-3 text-[12px] text-muted">
          One of your devices uses a chip that many brands share (Redragon among them), so its maker can’t be told. Look for its software on the page of the brand printed on it, such as{' '}
          <button type="button" className="font-medium text-accent underline-offset-2 hover:underline" onClick={() => openLink('https://redragon.com/pages/software-download')}>
            Redragon’s downloads
          </button>
          .
        </p>
      )}
    </GlassCard>
  );
}
