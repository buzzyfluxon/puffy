import type { ComponentType, ReactNode } from 'react';
import { cn } from '../../lib/cn';
import { useGlide, useShown } from '../../lib/motionless';
import { TONE_COLOR, toneForPercent } from './tone';
import type { Tone } from './tone';

export function ProgressBar({ value, tone, label, className }: { value: number | null; tone?: Tone; label: string; className?: string }) {
  const clamped = value === null ? null : Math.min(100, Math.max(0, value));
  const color = TONE_COLOR[tone ?? toneForPercent(clamped ?? 0)];
  const glide = useGlide(clamped ?? 0);
  const shown = useShown();
  return (
    <div
      role="progressbar"
      aria-label={label}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={clamped === null ? undefined : Math.round(clamped)}
      className={cn('relative h-1.5 w-full overflow-hidden rounded-full', className)}
      style={{ background: 'var(--track)' }}
    >
      {clamped === null ? (
        <span className="animate-shimmer absolute inset-y-0 left-0 w-1/3 rounded-full" style={{ background: color }} />
      ) : (
        <span
          className={cn('absolute inset-0 rounded-full', (glide || !shown) && 'glide')}
          style={{ background: color, transform: `translateX(${(shown ? clamped : 0) - 100}%)` }}
        />
      )}
    </div>
  );
}

export function StatusDot({ tone = 'good', children, pulse = false }: { tone?: Tone; children?: ReactNode; pulse?: boolean }) {
  const color = TONE_COLOR[tone];
  return (
    <span className="inline-flex items-center gap-1.5 text-[12px] font-medium text-text">
      <span className="relative inline-flex h-2 w-2">
        {pulse && <span className="absolute inset-0 animate-ping rounded-full opacity-60" style={{ background: color }} />}
        <span className="relative h-2 w-2 rounded-full" style={{ background: color, boxShadow: `0 0 8px ${color}` }} />
      </span>
      {children}
    </span>
  );
}

export function Badge({ children, tone = 'accent', className }: { children: ReactNode; tone?: Tone | 'neutral'; className?: string }) {
  const style =
    tone === 'neutral'
      ? { background: 'var(--surface-sunken)', color: 'var(--muted)' }
      : { background: `color-mix(in srgb, ${TONE_COLOR[tone]} 16%, transparent)`, color: TONE_COLOR[tone] };
  return (
    <span className={cn('inline-flex h-5 min-w-5 items-center justify-center rounded-full px-1.5 text-[10.5px] font-semibold tabular', className)} style={style}>
      {children}
    </span>
  );
}

export function EmptyState({
  icon: Icon,
  title,
  description,
  action,
}: {
  icon: ComponentType<{ size?: number; 'aria-hidden'?: boolean }>;
  title: string;
  description?: ReactNode;
  action?: ReactNode;
}) {
  return (
    <div className="flex flex-col items-center justify-center gap-2 px-6 py-10 text-center">
      <span className="mb-1 grid h-11 w-11 place-items-center rounded-2xl text-accent" style={{ background: 'rgb(var(--accent-rgb) / 0.12)' }}>
        <Icon size={20} aria-hidden />
      </span>
      <p className="text-[14px] font-semibold text-text">{title}</p>
      {description !== undefined && <p className="max-w-sm text-[12.5px] text-muted">{description}</p>}
      {action !== undefined && <div className="mt-2">{action}</div>}
    </div>
  );
}

export function Skeleton({ className }: { className?: string }) {
  return (
    <span aria-hidden className={cn('relative block overflow-hidden rounded-[var(--r-xs)]', className)} style={{ background: 'var(--surface-sunken)' }}>
      <span className="animate-shimmer absolute inset-0" style={{ background: 'linear-gradient(90deg, transparent, var(--hover), transparent)' }} />
    </span>
  );
}
