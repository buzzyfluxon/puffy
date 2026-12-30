import { useEffect, useState } from 'react';
import { invoke } from '../../lib/bridge';
import { useSystemDark } from '../../lib/appearance';
import type { WidgetOptions } from '../../types/widgets';
import { useWallpaper } from './useWallpaper';

type Box = [x: number, y: number, width: number, height: number];

export interface Layer {
  file: string;
  at: Box;
  radius: number;
  sprites: { key: string; at: Box; file: string }[];
  spots: { name: string; at: Box }[];
}

type Rgba = [number, number, number, number];

export interface Rendering {
  layers: Record<string, Layer> & { palette: Record<'accent' | 'text' | 'dim' | 'rim' | 'top' | 'bottom', Rgba> };
  images: Record<string, string>;
}

const cache = new Map<string, Promise<Rendering>>();

function render(dark: boolean, accent: string, clock: WidgetOptions['clock']): Promise<Rendering> {
  const key = `${dark} ${accent} ${clock}`;
  let drawn = cache.get(key);
  if (!drawn) {
    drawn = invoke<Rendering>('widgets_render', { dark, accent, clock });
    cache.set(key, drawn);
    drawn.catch(() => cache.delete(key));
  }
  return drawn;
}

export function useLook(options: WidgetOptions): { dark: boolean; accent: string; ready: boolean } {
  const systemDark = useSystemDark();
  const wallpaper = useWallpaper();
  return {
    dark: options.theme === 'auto' ? systemDark : options.theme === 'dark',
    accent: options.accent || wallpaper.accent || 'windows',
    ready: options.accent !== '' || wallpaper.ready,
  };
}

export function useRendering(options: WidgetOptions): { rendering: Rendering | null; failed: boolean } {
  const [state, setState] = useState<{ rendering: Rendering | null; failed: boolean }>({ rendering: null, failed: false });
  const { dark, accent, ready } = useLook(options);
  useEffect(() => {
    if (!ready) return;
    let cancelled = false;
    render(dark, accent, options.clock)
      .then((rendering) => {
        if (!cancelled) setState({ rendering, failed: false });
      })
      .catch(() => {
        if (!cancelled) setState((last) => ({ ...last, failed: true }));
      });
    return () => {
      cancelled = true;
    };
  }, [ready, dark, accent, options.clock]);
  return state;
}

export function css([r, g, b, a]: Rgba): string {
  return `rgb(${Math.round(r * 255)} ${Math.round(g * 255)} ${Math.round(b * 255)} / ${a.toFixed(3)})`;
}

export interface Band {
  view: string;
  y: number;
  height: number;
}

const TABS = [
  ['stash', 'home', 'Stash'],
  ['notifications', 'notes', 'Notifications'],
  ['todo', 'month', 'To do'],
] as const;

export function homeBands(layers: Rendering['layers'], options: WidgetOptions): { bands: Band[]; tabs: { labels: string[]; at: number } | null } | null {
  const home = layers.home;
  const spot = (name: string) => home?.spots.find((item) => item.name.startsWith(name))?.at;
  const [player, timer, stash, week] = [spot('Another player'), spot('Set a timer'), spot('Stash'), spot('Later')];
  if (!home || !player || !timer || !stash || !week) return null;
  const music = player[1] - 12;
  const clock = timer[1] - 9;
  const strip = stash[1] - 3;
  const list = stash[1] + stash[3] + 3;
  const calendar = week[1] - 8;
  const end = home.at[3];
  const bands: Band[] = [{ view: 'home', y: 0, height: music }];
  if (options.music) bands.push({ view: 'home', y: music, height: clock - music });
  if (options.timer) bands.push({ view: 'home', y: clock, height: strip - clock });
  const on = TABS.filter(([key]) => options[key]);
  const first = on[0];
  const at = bands.length;
  if (first) {
    if (on.length === TABS.length) bands.push({ view: 'home', y: strip, height: list - strip });
    bands.push({ view: first[1], y: list, height: calendar - list });
  }
  if (options.calendar) bands.push({ view: 'home', y: calendar, height: end - calendar });
  return { bands, tabs: on.length > 0 && on.length < TABS.length ? { labels: on.map(([, , label]) => label), at } : null };
}

export const u = (n: number) => `calc(var(--u) * ${n})`;

export function islandLayer(rendering: Rendering, id: string): Layer | undefined {
  return rendering.layers[`bar/${id === 'search' ? 'find' : id.replace('-', '')}`];
}

export function realBarWidth(rendering: Rendering, islands: string[]): number {
  return islands.reduce((sum, id) => sum + (islandLayer(rendering, id)?.at[2] ?? 46) + 8, 0);
}
