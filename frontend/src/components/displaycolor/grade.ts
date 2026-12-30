import type { Grade } from '../../types/displayColor';

export const NEUTRAL: Grade = {
  brightness: 100, contrast: 100, gamma: 100, gammaRed: 100, gammaGreen: 100, gammaBlue: 100,
  temperature: 0, tint: 0, shadows: 0, midtones: 0, highlights: 0, blackLevel: 0, vibrance: null, hue: null,
};

const MARGIN = 0.3;
const unit = (v: number) => Math.min(1, Math.max(0, v));

function gains(grade: Grade): [number, number, number] {
  const warm = Math.max(0, grade.temperature) / 100;
  const cool = Math.max(0, -grade.temperature) / 100;
  const magenta = Math.max(0, grade.tint) / 100;
  const green = Math.max(0, -grade.tint) / 100;
  return [
    (1 - 0.25 * cool) * (1 - 0.15 * green),
    (1 - 0.08 * warm) * (1 - 0.06 * cool) * (1 - 0.2 * magenta),
    (1 - 0.3 * warm) * (1 - 0.15 * green),
  ];
}

function curve(grade: Grade, channelGamma: number, gain: number, x: number): number {
  const gamma = Math.min(4, Math.max(0.25, ((grade.gamma / 100) * channelGamma) / 100));
  let v = x ** (1 / gamma);
  v = unit(v + (grade.shadows / 100) * 0.2 * (1 - v) * (1 - v));
  v = unit(v + (grade.midtones / 100) * 0.15 * 4 * v * (1 - v));
  v = unit(v + (grade.highlights / 100) * 0.2 * v * v);
  v = 0.5 + ((v - 0.5) * grade.contrast) / 100;
  v = unit(v + (grade.brightness - 100) / 200);
  const black = (grade.blackLevel / 100) * 0.15;
  v = black >= 0 ? black + v * (1 - black) : unit((v + black) / (1 + black));
  return Math.min(Math.max(v * gain, x - MARGIN, 0), x + MARGIN, 1);
}

export function ramp(grade: Grade): [Uint16Array, Uint16Array, Uint16Array] {
  const own = [grade.gammaRed, grade.gammaGreen, grade.gammaBlue];
  const gain = gains(grade);
  return [0, 1, 2].map((channel) => Uint16Array.from({ length: 256 }, (_, level) => Math.round(curve(grade, own[channel]!, gain[channel]!, level / 255) * 65535))) as [Uint16Array, Uint16Array, Uint16Array];
}

const strength = (percent: number) => (percent <= 50 ? percent / 50 : 1 + ((percent - 50) / 50) * 0.8);

export function colorMatrix(grade: Grade, was: { vibrance: number; hue: number }): number[] {
  const s = strength(grade.vibrance ?? was.vibrance) / Math.max(0.05, strength(was.vibrance));
  const turn = (((grade.hue ?? was.hue) - was.hue) * Math.PI) / 180;
  const [c, n] = [Math.cos(turn), Math.sin(turn)];
  const hue = [
    0.213 + c * 0.787 - n * 0.213, 0.715 - c * 0.715 - n * 0.715, 0.072 - c * 0.072 + n * 0.928,
    0.213 - c * 0.213 + n * 0.143, 0.715 + c * 0.285 + n * 0.14, 0.072 - c * 0.072 - n * 0.283,
    0.213 - c * 0.213 - n * 0.787, 0.715 - c * 0.715 + n * 0.715, 0.072 + c * 0.928 + n * 0.072,
  ];
  const grey = [0.213, 0.715, 0.072];
  const saturate = [0, 1, 2].flatMap((row) => [0, 1, 2].map((column) => grey[column]! * (1 - s) + (row === column ? s : 0)));
  return [0, 1, 2].flatMap((row) => [0, 1, 2].map((column) => [0, 1, 2].reduce((sum, k) => sum + saturate[row * 3 + k]! * hue[k * 3 + column]!, 0)));
}

export function graded(data: Uint8ClampedArray, grade: Grade, was: { vibrance: number; hue: number }): Uint8ClampedArray<ArrayBuffer> {
  const tables = ramp(grade).map((channel) => Uint8Array.from(channel, (v) => Math.round(v / 257)));
  const m = colorMatrix(grade, was);
  const plain = m.every((v, i) => Math.abs(v - (i % 4 === 0 ? 1 : 0)) < 1e-6);
  const out = new Uint8ClampedArray(data.length);
  for (let i = 0; i < data.length; i += 4) {
    let [r, g, b] = [data[i]!, data[i + 1]!, data[i + 2]!];
    if (!plain) {
      const byte = (v: number) => Math.min(255, Math.max(0, Math.round(v)));
      [r, g, b] = [byte(m[0]! * r + m[1]! * g + m[2]! * b), byte(m[3]! * r + m[4]! * g + m[5]! * b), byte(m[6]! * r + m[7]! * g + m[8]! * b)];
    }
    out[i] = tables[0]![r]!;
    out[i + 1] = tables[1]![g]!;
    out[i + 2] = tables[2]![b]!;
    out[i + 3] = data[i + 3]!;
  }
  return out;
}

export const sameGrade = (a: Grade, b: Grade) => (Object.keys(NEUTRAL) as (keyof Grade)[]).every((key) => a[key] === b[key]);

const with_ = (changes: Partial<Grade>): Grade => ({ ...NEUTRAL, ...changes });

export const PRESETS: { name: string; what: string; grade: Grade }[] = [
  { name: 'Neutral', what: 'No changes', grade: NEUTRAL },
  { name: 'Vivid', what: 'Stronger colours and contrast', grade: with_({ contrast: 108, midtones: 8, vibrance: 80 }) },
  { name: 'Warm evening', what: 'Less blue light, a little dimmer', grade: with_({ temperature: 55, brightness: 95 }) },
  { name: 'Cool', what: 'Bluish white', grade: with_({ temperature: -40 }) },
  { name: 'Cinema', what: 'Deeper shadows, slightly warm', grade: with_({ gamma: 92, contrast: 106, shadows: -15, temperature: 15 }) },
  { name: 'Gaming', what: 'Lifted shadows, to see into the dark', grade: with_({ shadows: 45, gamma: 110, vibrance: 75 }) },
  { name: 'Reading', what: 'Soft and warm, for long text', grade: with_({ temperature: 30, contrast: 92, brightness: 94 }) },
];
