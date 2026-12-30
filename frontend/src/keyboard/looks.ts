import type { PressedColor } from './types';

export const PRESSED: Record<PressedColor, { fill: string; ink: string }> = {
  accent: { fill: 'var(--a-light)', ink: 'var(--hud-white)' },
  white: { fill: 'var(--hud-white)', ink: 'var(--kb-ink-dark)' },
  green: { fill: 'var(--hud-green)', ink: 'var(--kb-ink-dark)' },
  cyan: { fill: 'var(--hud-cyan)', ink: 'var(--kb-ink-dark)' },
  yellow: { fill: 'var(--hud-yellow)', ink: 'var(--kb-ink-dark)' },
};
