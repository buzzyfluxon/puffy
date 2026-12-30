import { describe, expect, it } from 'vitest';
import type { Grade } from '../../types/displayColor';
import cases from './grade-cases.json';
import { NEUTRAL, PRESETS, graded, ramp } from './grade';

describe('the grade of the preview', () => {
  it('does the same maths as the backend', () => {
    expect(cases.length).toBeGreaterThan(4);
    for (const { grade, out } of cases) {
      const made = ramp(grade as Grade);
      made.forEach((channel, index) => {
        [0, 32, 128, 224, 255].forEach((level, i) => expect(Math.abs(channel[level]! - out[index]![i]!)).toBeLessThanOrEqual(1));
      });
    }
  });

  it('leaves a picture as it is when nothing is set', () => {
    const picture = Uint8ClampedArray.from({ length: 1024 }, (_, i) => i % 256);
    expect(Array.from(graded(picture, NEUTRAL, { vibrance: 80, hue: 0 }))).toEqual(Array.from(picture));
  });

  it('turns colour to grey without vibrance', () => {
    const [r, g, b] = graded(Uint8ClampedArray.of(200, 40, 40, 255), { ...NEUTRAL, vibrance: 0 }, { vibrance: 50, hue: 0 });
    expect(r).toBe(g);
    expect(g).toBe(b);
  });

  it('has a preset for every use, and Neutral changes nothing', () => {
    expect(PRESETS.map((preset) => preset.name)).toEqual(['Neutral', 'Vivid', 'Warm evening', 'Cool', 'Cinema', 'Gaming', 'Reading']);
    expect(PRESETS[0]!.grade).toEqual(NEUTRAL);
  });
});
