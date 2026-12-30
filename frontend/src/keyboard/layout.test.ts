import { describe, expect, it } from 'vitest';
import { ALL_KEYS, KEY_BY_DOM, PRESETS } from './keys';
import { layoutKeys, neighbour } from './layout';

const scan = (dom: string) => KEY_BY_DOM.get(dom)!.scan;
const preset = (name: string) => PRESETS.find((item) => item.name === name)!.keys;
const at = (codes: number[]) => {
  const layout = layoutKeys(codes);
  const key = (dom: string) => layout.keys.find((placed) => placed.key.scan === scan(dom))!;
  return { ...layout, key };
};

const overlaps = (codes: number[]) => {
  const { keys } = layoutKeys(codes);
  return keys.filter((a, i) => keys.some((b, j) => j > i && a.x < b.x + b.w - 0.01 && b.x < a.x + a.w - 0.01 && a.y < b.y + b.h - 0.01 && b.y < a.y + a.h - 0.01));
};

describe('keyboard layout', () => {
  it('has every key of a full keyboard once', () => {
    expect(ALL_KEYS).toHaveLength(104);
    expect(new Set(ALL_KEYS.map((key) => key.scan)).size).toBe(104);
    expect(new Set(ALL_KEYS.map((key) => key.dom)).size).toBe(104);
    expect(overlaps(ALL_KEYS.map((key) => key.scan))).toEqual([]);
  });

  it('draws the left half as in the picture', () => {
    const left = at(preset('Left half'));
    expect([left.key('Escape').x, left.key('Escape').y]).toEqual([0, 0]);
    expect(left.key('Digit1').y).toBe(0);
    expect(left.height).toBe(5);
    expect(left.key('AltLeft').x).toBe(1.25);
    expect(left.key('Space').x).toBe(2.5);
    expect(left.width).toBe(7.25);
    expect(left.key('Space').x + left.key('Space').w).toBe(7.25);
    expect(overlaps(preset('Left half'))).toEqual([]);
  });

  it('closes up what is not there', () => {
    const wasd = at(preset('WASD'));
    expect([wasd.width, wasd.height]).toEqual([3, 2]);
    expect(wasd.key('KeyA').x).toBe(0);
    expect(wasd.key('KeyW').x).toBeCloseTo(0.75);
    expect(at(preset('Arrows')).width).toBe(3);
    const both = at([...preset('Left half'), ...preset('Arrows')]);
    expect(both.key('ArrowLeft').x).toBeCloseTo(7.5);
    expect(both.width).toBeCloseTo(10.5);
    expect(at(preset('Numpad')).key('NumLock')).toMatchObject({ x: 0, y: 0 });
    expect(overlaps(preset('Numpad'))).toEqual([]);
    expect(layoutKeys([])).toEqual({ keys: [], width: 0, height: 0 });
  });

  it('leaves no hole where a key is left out', () => {
    const doms = ['Escape', 'F1', 'F2', 'F3', 'F4', 'F5', 'Backquote', 'Digit1', 'Digit2', 'Digit3', 'Digit4', 'Digit5', 'Tab', 'KeyQ', 'KeyW', 'KeyE', 'KeyR', 'KeyT', 'KeyI',
      'CapsLock', 'KeyA', 'KeyS', 'KeyD', 'KeyF', 'KeyG', 'ShiftLeft', 'KeyZ', 'KeyX', 'KeyC', 'KeyV', 'KeyB', 'KeyM', 'ControlLeft', 'AltLeft', 'Space'];
    const mine = at(doms.map(scan));
    const right = (dom: string) => mine.key(dom).x + mine.key(dom).w;
    for (const [a, b] of [['KeyT', 'KeyI'], ['KeyB', 'KeyM'], ['Escape', 'F1'], ['F4', 'F5'], ['AltLeft', 'Space']]) expect(mine.key(b!).x, `${a} and ${b}`).toBeCloseTo(right(a!));
    expect(right('Space')).toBeCloseTo(right('KeyM'));
    expect(mine.width).toBeCloseTo(right('KeyM'));
    const far = at(['KeyW', 'KeyA', 'KeyS', 'KeyD', 'KeyM', 'F9'].map(scan));
    expect(far.width).toBeLessThanOrEqual(3.5);
    expect(far.height).toBeCloseTo(4.25);
    expect(at(['Numpad7', 'Numpad9', 'Numpad4', 'NumpadAdd'].map(scan)).key('NumpadAdd')).toMatchObject({ x: 2, y: 0, h: 2 });
  });

  it('never puts two keys on one another', () => {
    let seed = 7;
    const next = () => (seed = (seed * 48271) % 2147483647) / 2147483647;
    for (let n = 0; n < 300; n++) {
      const share = next();
      const codes = ALL_KEYS.filter(() => next() < share).map((key) => key.scan);
      const { keys, width, height } = layoutKeys(codes);
      expect(overlaps(codes)).toEqual([]);
      expect(keys).toHaveLength(codes.length);
      expect(keys.every((key) => key.x >= 0 && key.y >= 0 && key.x + key.w <= width + 0.01 && key.y + key.h <= height + 0.01)).toBe(true);
    }
  });

  it('leaves the whole keyboard as it is', () => {
    const whole = at(preset('Whole keyboard'));
    expect([whole.width, whole.height]).toEqual([22.5, 6.25]);
    expect(whole.key('Space')).toMatchObject({ x: 3.75, w: 6.25 });
  });

  it('moves between keys with the arrows', () => {
    expect(neighbour(scan('KeyS'), 'left')).toBe(scan('KeyA'));
    expect(neighbour(scan('KeyS'), 'right')).toBe(scan('KeyD'));
    expect(neighbour(scan('KeyS'), 'up')).toBe(scan('KeyW'));
    expect(neighbour(scan('KeyS'), 'down')).toBe(scan('KeyZ'));
    expect(neighbour(scan('Escape'), 'left')).toBe(scan('Escape'));
  });
});
