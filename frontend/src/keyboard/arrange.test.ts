import { describe, expect, it } from 'vitest';
import { mockKeyboard } from '../lib/keyboardMocks';
import { arrange, dotRow, mouseUnits } from './arrange';
import { ALL_KEYS, KEY_BY_DOM, PRESETS } from './keys';
import { layoutKeys } from './layout';
import { sizes, UNIT } from './size';
import type { KeyboardSettings } from './types';

const settings = mockKeyboard('keyboard_get') as KeyboardSettings;
const left = PRESETS.find((p) => p.name === 'Left half')!.keys;
const more = (...doms: string[]) => [...left, ...doms.map((dom) => KEY_BY_DOM.get(dom)!.scan)];
const units = { key: UNIT, mouse: UNIT };

function place(codes: number[], patch: Partial<KeyboardSettings> = {}, sized = units) {
  const layout = layoutKeys(codes);
  const s = { ...settings, ...patch };
  const at = arrange(s, layout, sized, 'both');
  const rowEnd = at.padLeft + dotRow(layout).end * sized.key;
  const mouseLeft = at.padLeft + layout.width * sized.key + at.gap;
  return { layout, at, rowEnd, mouseLeft, dot: at.dot! };
}

function clear(codes: number[], patch: Partial<KeyboardSettings> = {}, sized = units) {
  const { layout, at, dot } = place(codes, patch, sized);
  const r = dot.size / 2;
  const keysLeft = patch.mouseSide === 'left' ? at.width - at.padRight - layout.width * sized.key : at.padLeft;
  const top = at.height - at.padding - layout.height * sized.key;
  for (const k of layout.keys) {
    const x = keysLeft + k.x * sized.key;
    const y = top + k.y * sized.key;
    const apart = dot.x + r <= x + 0.01 || dot.x - r >= x + k.w * sized.key - 0.01 || dot.y + r <= y + 0.01 || dot.y - r >= y + k.h * sized.key - 0.01;
    expect(apart, k.key.dom).toBe(true);
  }
  expect(dot.x - r).toBeGreaterThanOrEqual(0);
  expect(dot.x + r).toBeLessThanOrEqual(at.width + 0.01);
}

describe('the voice dot', () => {
  it('stands between T and the mouse, and moves along with more keys', () => {
    const t = place(left);
    expect(t.dot.x).toBeCloseTo((t.rowEnd + t.mouseLeft) / 2);
    expect(t.dot.y).toBeCloseTo(t.at.height - t.at.padding - t.layout.height * UNIT + 1.5 * UNIT);
    const i = place(more('KeyY', 'KeyU', 'KeyI'));
    expect(i.dot.x).toBeGreaterThan(t.dot.x);
    clear(left);
    clear(more('KeyY', 'KeyU', 'KeyI'));
    clear(more('KeyY', 'KeyU', 'KeyI', 'KeyO', 'KeyP', 'BracketLeft', 'BracketRight'));
    clear(ALL_KEYS.map((k) => k.scan));
  });

  it('widens the gap only as far as it must', () => {
    const all = place(ALL_KEYS.map((k) => k.scan));
    expect(all.at.gap).toBeCloseTo(1.1 * UNIT);
    expect(arrange({ ...settings, voiceDot: false }, all.layout, units, 'both')).toMatchObject({ gap: 0.6 * UNIT, dot: null });
    const short = place(more('KeyY'));
    expect(short.mouseLeft - short.rowEnd).toBeGreaterThanOrEqual(1.1 * UNIT - 0.01);
  });

  it('follows the size of the keys, and fits the screen with the dot', () => {
    for (const key of [UNIT / 2, UNIT * 2.5]) {
      expect(place(left, {}, { key, mouse: UNIT }).dot.size).toBeCloseTo(0.9 * key);
      clear(left, {}, { key, mouse: UNIT });
      clear(left, { mouseSide: 'left' }, { key, mouse: key });
    }
    const layout = layoutKeys(left);
    const room = { width: 500, height: 900 };
    const fitted = sizes({ ...settings, size: 250 }, layout, room);
    expect(arrange(settings, layout, fitted, 'both').width).toBeCloseTo(500);
  });

  it('stands beside what there is', () => {
    const layout = layoutKeys(left);
    for (const [patch, part] of [
      [{ mouse: false }, 'both'],
      [{ separate: true }, 'keys'],
    ] as const) {
      const at = arrange({ ...settings, ...patch }, layout, units, part);
      expect(at.dot!.x).toBeGreaterThan(at.padLeft + dotRow(layout).end * UNIT);
      expect(at.dot!.x + at.dot!.size / 2).toBeLessThanOrEqual(at.width);
    }
    expect(arrange({ ...settings, separate: true }, layout, units, 'mouse').dot).toBeNull();
    const none = arrange(settings, layoutKeys([]), units, 'both');
    expect(none.dot!.x + none.dot!.size / 2).toBeLessThan(none.padLeft);
    expect(none.width).toBeCloseTo(none.padLeft + UNIT * mouseUnits(layoutKeys([])) * 0.64 + none.padRight);
  });
});
