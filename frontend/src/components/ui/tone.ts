export type Tone = 'accent' | 'good' | 'warn' | 'bad' | 'neutral';

export const TONE_COLOR: Record<Tone, string> = {
  accent: 'var(--accent)',
  neutral: 'var(--faint)',
  good: 'var(--good)',
  warn: 'var(--warn)',
  bad: 'var(--bad)',
};

export function toneForPercent(percent: number): Tone {
  if (percent >= 90) return 'bad';
  if (percent >= 75) return 'warn';
  return 'accent';
}
