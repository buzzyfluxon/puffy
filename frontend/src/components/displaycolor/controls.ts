import type { Grade } from '../../types/displayColor';

export type SliderKey = Exclude<keyof Grade, 'gammaRed' | 'gammaGreen' | 'gammaBlue'>;

export interface SliderSpec {
  key: SliderKey;
  title: string;
  group: 'Light' | 'Colour' | 'Colour balance' | 'Shadows, midtones, highlights';
  min: number;
  max: number;
  shown?: 'gamma' | 'signed' | 'degrees';
  words: string;
}

export const SLIDERS: SliderSpec[] = [
  { key: 'brightness', title: 'Brightness', group: 'Light', min: 50, max: 150, words: 'lighter darker screen monitor' },
  { key: 'contrast', title: 'Contrast', group: 'Light', min: 50, max: 150, words: 'punch flat' },
  { key: 'blackLevel', title: 'Black level', group: 'Light', min: -100, max: 100, shown: 'signed', words: 'washed out grey blacks crush lift' },
  { key: 'vibrance', title: 'Digital vibrance', group: 'Colour', min: 0, max: 100, words: 'saturation vivid nvidia amd colourful' },
  { key: 'hue', title: 'Hue', group: 'Colour', min: -180, max: 180, shown: 'degrees', words: 'tone shift nvidia amd' },
  { key: 'temperature', title: 'Temperature', group: 'Colour', min: -100, max: 100, shown: 'signed', words: 'warm cool blue light night kelvin eyes' },
  { key: 'tint', title: 'Tint', group: 'Colour', min: -100, max: 100, shown: 'signed', words: 'green magenta cast' },
  { key: 'gamma', title: 'Gamma', group: 'Colour balance', min: 50, max: 200, shown: 'gamma', words: 'red green blue channel midtones' },
  { key: 'shadows', title: 'Shadows', group: 'Shadows, midtones, highlights', min: -100, max: 100, shown: 'signed', words: 'lift dark areas see in the dark game' },
  { key: 'midtones', title: 'Midtones', group: 'Shadows, midtones, highlights', min: -100, max: 100, shown: 'signed', words: 'gamma middle' },
  { key: 'highlights', title: 'Highlights', group: 'Shadows, midtones, highlights', min: -100, max: 100, shown: 'signed', words: 'gain bright areas white' },
];

export function written(value: number, shown: SliderSpec['shown']): string {
  if (shown === 'gamma') return (value / 100).toFixed(2);
  if (shown === 'degrees') return `${value > 0 ? '+' : ''}${value}°`;
  return shown === 'signed' && value > 0 ? `+${value}` : String(value);
}
