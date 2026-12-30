import type { KeyboardSettings } from './types';

export type Part = 'both' | 'keys' | 'mouse';

export function parts(settings: KeyboardSettings): { part: Part; x: number; y: number }[] {
  const keys = { x: settings.x, y: settings.y };
  if (!settings.separate || !settings.mouse) return [{ part: 'both', ...keys }];
  return [
    { part: 'keys', ...keys },
    { part: 'mouse', x: settings.mouseX, y: settings.mouseY },
  ];
}
