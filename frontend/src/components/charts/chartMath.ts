
export interface Point {
  x: number;
  y: number;
}

export function scaleY(value: number, max: number, height: number): number {
  if (max <= 0) return height;
  const clamped = Math.min(Math.max(value, 0), max);
  return height - (clamped / max) * height;
}

export function scaleX(index: number, count: number, width: number): number {
  if (count <= 1) return 0;
  return (index / (count - 1)) * width;
}

export function linePath(values: number[], width: number, height: number, max = 100): string {
  if (values.length === 0) return '';
  return values
    .map((value, index) => {
      const x = scaleX(index, values.length, width);
      const y = scaleY(value, max, height);
      return `${index === 0 ? 'M' : 'L'}${x.toFixed(2)},${y.toFixed(2)}`;
    })
    .join(' ');
}

export function areaPath(values: number[], width: number, height: number, max = 100): string {
  if (values.length === 0) return '';
  const line = linePath(values, width, height, max);
  const lastX = scaleX(values.length - 1, values.length, width);
  return `${line} L${lastX.toFixed(2)},${height} L0,${height} Z`;
}

export interface DonutSegment {
  path: string;
  fraction: number;
}

export function nearestIndex(fraction: number, count: number): number {
  if (count <= 1) return 0;
  const clamped = Math.min(Math.max(fraction, 0), 1);
  return Math.round(clamped * (count - 1));
}

export function donutSegmentAt(values: number[], fraction: number): number {
  if (values.length === 0) return 0;
  const total = values.reduce((sum, v) => sum + Math.max(v, 0), 0);
  if (total <= 0) return 0;
  let target = (((fraction % 1) + 1) % 1) * total;
  for (let i = 0; i < values.length; i += 1) {
    target -= Math.max(values[i] ?? 0, 0);
    if (target < 0) return i;
  }
  return values.length - 1;
}

export function donutSegments(values: number[], circumference: number): { offset: number; length: number }[] {
  const total = values.reduce((sum, v) => sum + Math.max(v, 0), 0);
  if (total <= 0) return values.map(() => ({ offset: 0, length: 0 }));
  let cursor = 0;
  return values.map((value) => {
    const length = (Math.max(value, 0) / total) * circumference;
    const segment = { offset: cursor, length };
    cursor += length;
    return segment;
  });
}
