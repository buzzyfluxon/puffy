import { describe, expect, it } from 'vitest';
import { WIDGET_DEFAULTS } from '../../lib/widgetDefaults';
import type { DeskItem } from '../../types/widgets';
import { areaOf, cleanText, freePlace, inside, KINDS, localSeconds, newItem, place, put, sizeOf, snap, startOver, unitOf } from './desk';
import type { Box } from './desk';

const sources = import.meta.glob<string>(['../../../../crates/core-widgets/src/cards.rs', '../../../../vendor/smooth/crates/core/src/desk.rs'], { query: '?raw', import: 'default', eager: true });
const source = (name: string) => Object.entries(sources).find(([path]) => path.endsWith(name))![1];
const FULL: Box = { x: 0, y: 0, w: 1920, h: 1000 };

describe('cards on the desktop', () => {
  it('start with the same cards as in the program and in the backend', () => {
    const text = source('/cards.rs').split('fn defaults()')[1]!.split('fn read_card')[0]!.replace(/\s+/g, ' ');
    const cards = [...text.matchAll(/card\( ?"([\w-]+)", (true|false), "([\w-]+)", (-?\d+), (-?\d+), "(\w+)", "(\w+)" ?\)/g)];
    expect(cards.map(([, kind, lock, anchor, x, y, size, style]) => [kind, lock === 'true', anchor, Number(x), Number(y), size, style])).toEqual(
      WIDGET_DEFAULTS.desktopItems.map(({ kind, lock, anchor, x, y, size, style }) => [kind, lock, anchor, x, y, size, style]),
    );
  });

  it('are as large as the program makes them', () => {
    const text = source('/desk.rs');
    expect(text).toContain('MEANT: (f32, f32) = (1920.0, 1000.0)');
    for (const [kind, name] of [['clock', 'Clock'], ['system', 'System'], ['picture', 'Picture'], ['music', 'Music'], ['power', 'Power']] as const) {
      const [small, medium, large] = (['small', 'medium', 'large'] as const).map((size) => sizeOf(kind, size));
      const numbers = text.match(new RegExp(`Kind::${name} => of\\(\\((.*?)\\)\\),`))![1]!.replaceAll('ONE', '168.0').replaceAll('TWO', '348.0').match(/[\d.]+/g)!.map(Number);
      expect(numbers, kind).toEqual([...small!, ...medium!, ...large!]);
    }
  });

  it('keep their place when they are put down, on every screen', () => {
    for (const area of [FULL, { x: 0, y: 40, w: 1366, h: 700 }, { x: 0, y: 0, w: 1080, h: 1880 }]) {
      for (const [sx, sy] of [[0, 0], [0.3, 0.1], [0.5, 0.5], [0.9, 0.2], [1, 1]] as const) {
        const box = { x: area.x + (area.w - 200) * sx, y: area.y + (area.h - 100) * sy, w: 200, h: 100 };
        const back = place(put(box, area), [200, 100], area);
        expect(Math.abs(back.x - box.x)).toBeLessThan(0.5);
        expect(Math.abs(back.y - box.y)).toBeLessThan(0.5);
      }
    }
    expect(put({ x: 1720, y: 900, w: 200, h: 100 }, FULL)).toEqual({ anchor: 'bottom-right', x: 0, y: 0 });
  });

  it('snap to a neighbour first and then to the grid, and never leave the screen', () => {
    const other = { x: 100, y: 205, w: 168, h: 168 };
    const at = (x: number, y: number) => snap({ x, y, w: 168, h: 168 }, [other], FULL, 1);
    expect(at(284, 209)).toMatchObject({ x: 280, y: 205 });
    expect(at(872, 700)).toMatchObject({ x: 876, y: 696 });
    expect(at(-30, 2000)).toMatchObject({ x: 0, y: 832 });
    expect(inside({ x: -5, y: 990, w: 100, h: 50 }, FULL)).toMatchObject({ x: 0, y: 950 });
  });

  it('go where there is room when they are new', () => {
    const first = freePlace([348, 168], [], FULL);
    expect(first).toEqual({ x: 786, y: 416, w: 348, h: 168 });
    const second = freePlace([348, 168], [first], FULL);
    expect(second.x >= first.x + first.w || second.x + second.w <= first.x || second.y >= first.y + first.h || second.y + second.h <= first.y).toBe(true);
  });

  it('use the free part of the desktop, and all of the lock screen', () => {
    const screen = { x: 1920, y: 0, width: 1920, height: 1080, work: [1920, 0, 1920, 1032] as [number, number, number, number] };
    expect(areaOf(screen, false)).toEqual({ x: 0, y: 0, w: 1920, h: 1032 });
    expect(areaOf(screen, true)).toEqual({ x: 0, y: 0, w: 1920, h: 1080 });
  });

  it('are as large as on the desktop, whatever the scale of Windows', () => {
    const table = source('/desk.rs').split('const UNITS')[1]!.split('];')[0]!;
    const units = [...table.matchAll(/\(([\d.]+), ([\d.]+), ([\d.]+), ([\d.]+)\),/g)].map((row) => row.slice(1).map(Number) as [number, number, number, number]);
    expect(units).toHaveLength(7);
    for (const [w, h, dpi, unit] of units) expect(unitOf({ x: 0, y: 0, w, h }, dpi), `${w} x ${h} at ${dpi}`).toBeCloseTo(unit, 3);
  });

  it('offer nothing on the lock screen that makes no sense there', () => {
    expect(KINDS.filter(({ lock }) => !lock).map(({ id }) => id)).toEqual(['clock', 'music', 'system', 'power', 'picture']);
    expect(WIDGET_DEFAULTS.desktopItems.filter(({ lock }) => lock).every(({ kind }) => !KINDS.find(({ id }) => id === kind)!.personal)).toBe(true);
  });

  it('keep what was written when they go back to their places', () => {
    const note = (text: string, lock = false): DeskItem => ({ ...newItem('note', lock, ''), text });
    const { desktopItems } = WIDGET_DEFAULTS;
    const again = startOver([note('Milk'), note('Tea'), note(' ')], desktopItems);
    expect(again).toHaveLength(desktopItems.length + 1);
    expect(again.filter(({ kind }) => kind === 'note').map(({ text }) => text)).toEqual(['Milk', 'Tea']);
    expect(startOver(again, desktopItems)).toEqual(again);
    expect(startOver(desktopItems, desktopItems)).toEqual(desktopItems);
  });

  it('take only text the widgets take', () => {
    expect(cleanText('a\r\nb\tc\u0000')).toBe('a\nb c');
    expect(cleanText('x'.repeat(3000))).toHaveLength(2000);
    expect(localSeconds(new Date(2026, 0, 1, 12, 0, 0)) % 86400).toBe(12 * 3600);
  });
});
