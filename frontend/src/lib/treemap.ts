export interface TreemapRect<T> {
  item: T;
  x: number;
  y: number;
  width: number;
  height: number;
}

interface Box {
  x: number;
  y: number;
  width: number;
  height: number;
}

function worst(row: number[], side: number): number {
  const sum = row.reduce((total, value) => total + value, 0);
  if (sum === 0 || side === 0) return Infinity;
  const max = Math.max(...row);
  const min = Math.min(...row);
  const s2 = side * side;
  const sum2 = sum * sum;
  return Math.max((s2 * max) / sum2, sum2 / (s2 * min));
}

export function squarify<T>(items: T[], valueOf: (item: T) => number, width: number, height: number): TreemapRect<T>[] {
  const positive = items.filter((item) => valueOf(item) > 0).sort((a, b) => valueOf(b) - valueOf(a));
  const total = positive.reduce((sum, item) => sum + valueOf(item), 0);
  if (total === 0 || width <= 0 || height <= 0) return [];
  const scale = (width * height) / total;
  const areas = positive.map((item) => valueOf(item) * scale);

  const out: TreemapRect<T>[] = [];
  let box: Box = { x: 0, y: 0, width, height };
  let index = 0;

  while (index < areas.length) {
    const side = Math.min(box.width, box.height);
    const row: number[] = [];
    let next = index;
    while (next < areas.length) {
      const candidate = [...row, areas[next] as number];
      if (row.length > 0 && worst(candidate, side) > worst(row, side)) break;
      row.push(areas[next] as number);
      next += 1;
    }
    const rowSum = row.reduce((sum, value) => sum + value, 0);
    const horizontal = box.width >= box.height;
    const thickness = rowSum / side;
    let offset = 0;
    row.forEach((area, i) => {
      const length = area / thickness;
      const item = positive[index + i] as T;
      out.push(
        horizontal
          ? { item, x: box.x, y: box.y + offset, width: thickness, height: length }
          : { item, x: box.x + offset, y: box.y, width: length, height: thickness },
      );
      offset += length;
    });
    box = horizontal
      ? { x: box.x + thickness, y: box.y, width: box.width - thickness, height: box.height }
      : { x: box.x, y: box.y + thickness, width: box.width, height: box.height - thickness };
    index = next;
  }
  return out;
}
