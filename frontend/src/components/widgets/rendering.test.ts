import { describe, expect, it, vi } from 'vitest';
import type { WidgetOptions } from '../../types/widgets';
import { css, homeBands } from './rendering';
import type { Rendering } from './rendering';
import { vividColour } from './useWallpaper';

const many = (hex: number, count: number) => Array.from({ length: count }, () => [hex >> 16, (hex >> 8) & 255, hex & 255, 255]).flat();

vi.mock('../../lib/bridge', () => ({ invoke: vi.fn() }));

const layers = {
  home: {
    file: '1.png', at: [0, 0, 456, 796], radius: 28, sprites: [],
    spots: [
      { name: 'Another player', at: [396, 92, 28, 28] },
      { name: 'Set a timer', at: [28, 215, 145, 34] },
      { name: 'Stash', at: [21, 271, 136, 30] },
      { name: 'Later', at: [409, 513, 28, 28] },
    ],
  },
} as unknown as Rendering['layers'];
const all = { music: true, timer: true, stash: true, todo: true, notifications: true, calendar: true } as WidgetOptions;

describe('home panel preview', () => {
  it('is the whole picture when everything is on', () => {
    const parts = homeBands(layers, all);
    expect(parts?.tabs).toBeNull();
    let y = 0;
    for (const band of parts?.bands ?? []) {
      expect(band.y).toBe(y);
      y += band.height;
    }
    expect(y).toBe(796);
  });

  it('leaves out what is off and shows the list of the first tab that is on', () => {
    const parts = homeBands(layers, { ...all, music: false, stash: false, calendar: false });
    expect(parts?.bands.map((band) => [band.view, band.y])).toEqual([['home', 0], ['home', 206], ['notes', 304]]);
    expect(parts?.tabs).toEqual({ labels: ['Notifications', 'To do'], at: 2 });
    expect(homeBands(layers, { ...all, stash: false, todo: false, notifications: false })?.tabs).toBeNull();
  });

  it('gives up when the picture is not laid out as expected', () => {
    expect(homeBands({} as Rendering['layers'], all)).toBeNull();
  });
});

describe('colours', () => {
  it('turns painted colours into CSS', () => {
    expect(css([1, 0.5, 0, 0.62])).toBe('rgb(255 128 0 / 0.620)');
  });

  it('takes the hue that covers most of a picture and makes it readable on dark glass', () => {
    const picture = (...pixels: [number, number, number][]) => pixels.flatMap((pixel) => [...pixel, 255]);
    const violet: [number, number, number] = [70, 40, 140];
    const accent = vividColour(picture(violet, violet, violet, [200, 20, 20], [10, 10, 10]))!;
    const [r, g, b] = [1, 3, 5].map((i) => parseInt(accent.slice(i, i + 2), 16)) as [number, number, number];
    expect(b).toBeGreaterThan(r);
    expect(r).toBeGreaterThan(g);
    expect(Math.min(r, g, b)).toBeGreaterThan(90);
    expect(vividColour(picture([10, 10, 10], [200, 200, 200]))).toBeNull();
  });

  it('picks the colour one would name, as the widgets do', () => {
    const neon = vividColour([...many(0x5a6472, 960), ...many(0xe8e020, 40)])!;
    expect(neon).toMatch(/^#[c-f][0-9a-f][c-f][0-9a-f][0-6]/);
    expect(vividColour(many(0x3b8bff, 100))).toMatch(/^#[34][0-9a-f]8[0-9a-f]f/);
  });
});
