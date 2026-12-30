import { describe, expect, it } from 'vitest';
import { mockKeyboard } from '../lib/keyboardMocks';
import { ALL_KEYS, KEY_BY_DOM, legend } from './keys';
import { areaOf, pixelsOf, targets, toggleMonitor } from './monitors';
import { parts } from './parts';
import { mouseUnits, sizes, UNIT } from './size';
import type { KeyboardMonitor, KeyboardSettings } from './types';

const settings = mockKeyboard('keyboard_get') as KeyboardSettings;
const monitors = mockKeyboard('keyboard_monitors') as KeyboardMonitor[];
const [main, side] = ['DISPLAY#MAIN', 'DISPLAY#SIDE'];

describe('legends', () => {
  const printed = (dom: string, symbols: boolean, letters = {}) => legend(KEY_BY_DOM.get(dom)!, letters, symbols);

  it('says Ctrl and Alt on Windows keys, in both modes', () => {
    for (const symbols of [true, false]) {
      expect(printed('ControlLeft', symbols)).toBe('Ctrl');
      expect(printed('ControlRight', symbols)).toBe('Ctrl');
      expect(printed('AltLeft', symbols)).toBe('Alt');
      expect(printed('AltRight', symbols)).toBe('Alt');
      expect(printed('AltRight', symbols, { 0xe038: 'AltGr' })).toBe('AltGr');
      expect(ALL_KEYS.map((key) => legend(key, {}, symbols)).join('')).not.toMatch(/[⌃⌥⌘^⊞≣]/);
    }
  });

  it('keeps symbols where Windows keyboards print them', () => {
    const symbols = ['ShiftLeft', 'Tab', 'Backspace', 'Enter', 'CapsLock'].map((dom) => printed(dom, true));
    expect(symbols).toEqual(['⇧', '⇥', '⟵', '↵', '⇪']);
    expect(['ShiftLeft', 'Tab', 'Backspace', 'Enter', 'CapsLock'].map((dom) => printed(dom, false))).toEqual(['Shift', 'Tab', 'Backspace', 'Enter', 'Caps']);
    expect(ALL_KEYS.filter((key) => key.icon).map((key) => key.dom)).toEqual(['MetaLeft', 'MetaRight', 'ContextMenu']);
  });
});

describe('sizes', () => {
  const layout = { width: 10, height: 5 };

  it('is one size for both, or one each', () => {
    expect(sizes({ ...settings, size: 200, mouseSize: 50 }, layout)).toEqual({ key: 2 * UNIT, mouse: 2 * UNIT });
    expect(sizes({ ...settings, size: 200, mouseSize: 50, sameSize: false }, layout)).toEqual({ key: 2 * UNIT, mouse: UNIT / 2 });
  });

  it('never outgrows the screen', () => {
    const room = { width: 800, height: 600 };
    const big = sizes({ ...settings, size: 250, voiceDot: false }, layout, room);
    const width = big.key * (layout.width + 0.2) + big.key * 0.6 + big.mouse * mouseUnits(layout) * 0.64;
    expect(width).toBeCloseTo(800);
    expect(big.mouse).toBe(big.key);
    const apart = sizes({ ...settings, size: 250, mouseSize: 100, sameSize: false, separate: true, voiceDot: false }, layout, room);
    expect(apart.mouse).toBe(UNIT);
    expect(apart.key * 10.2).toBeCloseTo(800);
    expect(sizes(settings, layout, { width: 1920, height: 1032 }).key).toBe(UNIT);
    expect(sizes(settings, { width: 0, height: 0 }, room).mouse).toBe(UNIT);
  });

  it('gives the mouse its own place only when asked', () => {
    expect(parts({ ...settings, x: 10, y: 20 })).toEqual([{ part: 'both', x: 10, y: 20 }]);
    expect(parts({ ...settings, separate: true }).map((item) => item.part)).toEqual(['keys', 'mouse']);
    expect(parts({ ...settings, separate: true, mouse: false })).toHaveLength(1);
  });
});

describe('monitors', () => {
  it('shows on the main one when none or a missing one is chosen', () => {
    expect(targets([], monitors)).toEqual([main]);
    expect(targets(['all'], monitors)).toEqual([main, side]);
    expect(targets(['DISPLAY#GONE'], monitors)).toEqual([main]);
  });

  it('keeps one, and what is unplugged', () => {
    expect(toggleMonitor([], monitors, side)).toEqual([main, side]);
    expect(toggleMonitor([], monitors, main)).toEqual([]);
    expect(toggleMonitor([main, side], monitors, side)).toEqual([]);
    expect(toggleMonitor([main, side], monitors, main)).toEqual([side]);
    expect(toggleMonitor(['all'], monitors, main)).toEqual([side]);
    expect(toggleMonitor(['DISPLAY#GONE'], monitors, side)).toEqual([main, side, 'DISPLAY#GONE']);
  });

  it('leaves the taskbar free and counts the scale', () => {
    expect(areaOf(monitors[0]!)).toEqual({ left: 0, top: 0, width: 1, height: 1032 / 1080 });
    expect(pixelsOf(monitors[1]!)).toEqual({ width: 2048, height: 1152 });
  });
});
