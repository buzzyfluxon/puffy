import { ALL_KEYS, type KeyDef } from './keys';

export interface PlacedKey {
  key: KeyDef;
  x: number;
  y: number;
  w: number;
  h: number;
}

const BLOCK_GAP = 0.25;
const GAP_Y = 0.25;
const INDENT = 2.25;

const NUMBER_ROW = 1.25;
const BOTTOM_ROW = 5.25;
const MAIN_END = 15;
const BLOCKS = [0, 15.25, 18.5];
const SPACE = 0x39;
const ESCAPE = 0x01;
const GRAVE = 0x29;
const SPACE_WIDTH = 6.25;
const SPACE_MIN = 2;

const blockOf = (x: number) => BLOCKS.filter((start) => x >= start).length - 1;
const FULL_ROWS = ALL_KEYS.reduce((rows, key) => {
  const row = `${blockOf(key.x)}/${key.y}`;
  return rows.set(row, (rows.get(row) ?? 0) + 1);
}, new Map<string, number>());

function dropEscape(keys: PlacedKey[]) {
  const escape = keys.find((placed) => placed.key.scan === ESCAPE);
  const alone = !keys.some((placed) => placed.y === 0 && placed !== escape);
  const digits = keys.some((placed) => placed.y === NUMBER_ROW && placed.x < MAIN_END);
  const free = !keys.some((placed) => placed.key.scan === GRAVE);
  if (escape && alone && digits && free) escape.y = NUMBER_ROW;
}

function closeRows(keys: PlacedKey[], block: number) {
  const first = Math.min(...keys.map((placed) => placed.x));
  const ends = new Map<number, number>();
  for (const y of new Set(keys.map((placed) => placed.y))) {
    const row = keys.filter((placed) => placed.y === y && placed.h === 1).sort((a, b) => a.x - b.x);
    let at = Math.min(row[0]?.x ?? first, first + INDENT);
    if (row.length < (FULL_ROWS.get(`${block}/${y}`) ?? 0)) {
      for (const placed of row) {
        placed.x = at;
        at += placed.w;
      }
    }
    ends.set(y, Math.max(first, ...row.map((placed) => placed.x + placed.w)));
  }
  for (const tall of keys.filter((placed) => placed.h > 1)) {
    tall.x = Math.max(first, ...[...ends].filter(([y]) => y >= tall.y && y < tall.y + tall.h).map(([, end]) => end));
  }
}

function fitSpace(keys: PlacedKey[]) {
  const space = keys.find((placed) => placed.key.scan === SPACE);
  if (!space) return;
  const right = keys.filter((placed) => placed.y === BOTTOM_ROW && placed.x > space.x);
  const others = keys.filter((placed) => placed.y !== BOTTOM_ROW);
  const after = right.reduce((sum, placed) => sum + placed.w, 0);
  const reach = others.length ? Math.max(...others.map((placed) => placed.x + placed.w)) - space.x - after : SPACE_WIDTH;
  const width = Math.min(SPACE_WIDTH, Math.max(SPACE_MIN, reach));
  for (const placed of right) placed.x += width - space.w;
  space.w = width;
}

export function layoutKeys(codes: readonly number[]): { keys: PlacedKey[]; width: number; height: number } {
  const chosen = new Set(codes);
  const keys: PlacedKey[] = ALL_KEYS.filter((key) => chosen.has(key.scan)).map((key) => ({ key, x: key.x, y: key.y, w: key.w, h: key.h }));
  dropEscape(keys);
  let width = 0;
  BLOCKS.forEach((_, block) => {
    const own = keys.filter((placed) => blockOf(placed.key.x) === block);
    if (!own.length) return;
    closeRows(own, block);
    if (block === 0) fitSpace(own);
    const start = Math.min(...own.map((placed) => placed.x));
    const from = width > 0 ? width + BLOCK_GAP : 0;
    for (const placed of own) placed.x += from - start;
    width = Math.max(...own.map((placed) => placed.x + placed.w));
  });
  const rows = [...new Set(keys.flatMap((placed) => (placed.h > 1 ? [placed.y, placed.y + 1] : [placed.y])))].sort((a, b) => a - b);
  const top = new Map(rows.map((y, n) => [y, n + (rows[0] === 0 && n > 0 ? GAP_Y : 0)]));
  for (const placed of keys) placed.y = top.get(placed.y)!;
  return { keys, width, height: Math.max(0, ...keys.map((placed) => placed.y + placed.h)) };
}

export type Direction = 'left' | 'right' | 'up' | 'down';

export function neighbour(scan: number, direction: Direction): number {
  const from = ALL_KEYS.find((key) => key.scan === scan);
  if (!from) return scan;
  const centre = (key: KeyDef) => ({ x: key.x + key.w / 2, y: key.y + key.h / 2 });
  const a = centre(from);
  const sideways = direction === 'left' || direction === 'right';
  const sign = direction === 'left' || direction === 'up' ? -1 : 1;
  let best = scan;
  let score = Infinity;
  for (const key of ALL_KEYS) {
    if (key === from) continue;
    const b = centre(key);
    const along = (sideways ? b.x - a.x : b.y - a.y) * sign;
    const across = Math.abs(sideways ? b.y - a.y : b.x - a.x);
    if (along <= 0.1 || (sideways && !(key.y < from.y + from.h && from.y < key.y + key.h))) continue;
    const next = sideways ? along : along * 10 + across;
    if (next < score) {
      score = next;
      best = key.scan;
    }
  }
  return best;
}
