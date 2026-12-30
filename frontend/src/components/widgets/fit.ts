import type { WidgetOptions } from '../../types/widgets';
import { together } from './groups';

export const LEAST_FIT = 0.7;

export const SIZE = { small: 0.88, normal: 1, large: 1.14, larger: 1.3 } as const;

const WIDTHS: Record<string, number> = {
  status: 230, pill: 190, apps: 388, memory: 134, cpu: 135, disk: 134, network: 168, github: 192, 'screen-time': 144, ai: 40, wallpaper: 40, 'show-desktop': 40, 'task-manager': 72, batteries: 150, voice: 40, search: 40, downloads: 230, steam: 98,
};

function side(islands: string[], tray: number): number {
  const widths = islands.filter((id) => id !== 'tray' || tray > 0).map((id) => (id === 'tray' ? 12 + 32 * tray : (WIDTHS[id] ?? 140)));
  return widths.reduce((sum, width) => sum + width + 8, 0);
}

function sides(islands: string[], tray: number, together: Together): [number, number] {
  const [from, to] = middle(islands, together);
  return [side(islands.slice(0, from), tray), side(islands.slice(to), tray)];
}

type Together = (a: string, b: string) => boolean;
const ALONE: Together = () => false;

function middle(islands: string[], together: Together): [number, number] {
  const ours = (id: string) => id === 'apps' || together(id, 'apps');
  return [islands.findIndex(ours), islands.map(ours).lastIndexOf(true) + 1];
}

function centredNeeds(islands: string[], tray: number, together: Together): number {
  const [from, to] = middle(islands, together);
  return side(islands.slice(from, to), tray) - 8 + 2 * (Math.max(...sides(islands, tray, together)) + 8);
}

export const hasGroups = (islands: string[], together: Together) => islands.some((id, k) => k > 0 && together(islands[k - 1]!, id));
const UNEVEN = 300;

export function appsInMiddle(islands: string[], tray: number, width: number, together: Together): boolean {
  if (!islands.includes('apps') || !hasGroups(islands, together)) return islands.includes('apps');
  const [before, after] = sides(islands, tray, together);
  return centredNeeds(islands, tray, together) <= width && Math.abs(before - after) <= UNEVEN;
}

export function balanced(islands: string[], tray: number, width: number, together: Together = ALONE): string[] {
  let order = islands;
  while (order.includes('apps') && centredNeeds(order, tray, together) > width) {
    const [apps, rest] = middle(order, together);
    const [before, after] = sides(order, tray, together);
    const left = before >= after;
    const end = order.length - (order.at(-1) === 'show-desktop' ? 1 : 0);
    const from = left ? Array.from({ length: apps }, (_, k) => k) : Array.from({ length: Math.max(0, end - rest) }, (_, k) => end - 1 - k);
    const now = centredNeeds(order, tray, together);
    const next = from
      .map((k) => {
        const block = order.filter((id) => id === order[k] || together(id, order[k]!));
        if (order.indexOf(block.at(-1)!) >= end) return order;
        const others = order.filter((id) => !block.includes(id));
        others.splice(left ? end - block.length : 0, 0, ...block);
        return others;
      })
      .find((candidate) => centredNeeds(candidate, tray, together) < now);
    if (!next) break;
    order = next;
  }
  return order;
}

export interface Fit {
  size: number;
  full: boolean;
}

export function barFit(islands: string[], tray: number, options: Pick<WidgetOptions, 'size' | 'appsInMiddle' | 'combine' | 'groups'>, width: number): Fit {
  const room = width / SIZE[options.size];
  islands = islands.filter((id) => id !== 'downloads');
  const one = together(options);
  const row = side(islands, tray) + 8;
  const centred = options.appsInMiddle && islands.includes('apps') ? centredNeeds(balanced(islands, tray, room, one), tray, one) : row;
  const needs = hasGroups(islands, one) ? Math.min(row, centred) : centred;
  const wanted = needs <= room ? 1 : Math.floor((room / needs) * 100) / 100;
  return { size: Math.max(LEAST_FIT, wanted), full: wanted < LEAST_FIT };
}

export const smaller = (size: number) => `${Math.round((1 - size) * 100)}%`;
