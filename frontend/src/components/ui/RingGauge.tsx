import type { ReactNode } from 'react';
import { cn } from '../../lib/cn';
import { useGlide, useShown } from '../../lib/motionless';
import { TONE_COLOR, toneForPercent } from './tone';
import type { Tone } from './tone';

const SWEEP = 0.78;

export function RingGauge({
  value,
  size = 92,
  stroke = 8,
  tone,
  label,
  children,
}: {
  value: number | null;
  size?: number;
  stroke?: number;
  tone?: Tone;
  label: string;
  children?: ReactNode;
}) {
  const radius = (size - stroke) / 2;
  const circumference = 2 * Math.PI * radius;
  const arc = circumference * SWEEP;
  const clamped = value === null ? 0 : Math.min(100, Math.max(0, value));
  const glide = useGlide(clamped);
  const shown = useShown();
  const color = TONE_COLOR[tone ?? toneForPercent(clamped)];
  const rotation = 90 + ((1 - SWEEP) / 2) * 360;
  return (
    <div
      className="relative grid shrink-0 place-items-center"
      style={{ width: size, height: size }}
      role="meter"
      aria-label={label}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={value === null ? undefined : Math.round(clamped)}
    >
      <svg width={size} height={size} viewBox={`0 0 ${size} ${size}`} style={{ transform: `rotate(${rotation}deg)`, overflow: 'visible' }} aria-hidden>
        <circle
          cx={size / 2}
          cy={size / 2}
          r={radius}
          fill="none"
          stroke="var(--track)"
          strokeWidth={stroke}
          strokeLinecap="round"
          strokeDasharray={`${arc} ${circumference}`}
        />
        <circle
          className={cn((glide || !shown) && 'glide')}
          cx={size / 2}
          cy={size / 2}
          r={radius}
          fill="none"
          stroke={color}
          strokeWidth={stroke}
          strokeLinecap="round"
          strokeDasharray={`${arc} ${circumference}`}
          style={{ strokeDashoffset: shown ? arc * (1 - clamped / 100) : arc, filter: `drop-shadow(0 0 5px color-mix(in srgb, ${color} 55%, transparent))` }}
        />
      </svg>
      <div className="absolute inset-0 grid place-items-center text-center">
        {children ?? (
          <span className="tabular font-display text-[20px] font-semibold tracking-tight text-text">
            {value === null ? '–' : `${Math.round(clamped)}%`}
          </span>
        )}
      </div>
    </div>
  );
}
