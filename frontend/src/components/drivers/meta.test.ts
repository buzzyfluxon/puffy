import { describe, expect, it } from 'vitest';
import type { ScanItem, ScanReport } from '../../types/drivers';
import { packTiles, scannedItems } from './meta';

describe('packTiles', () => {
  it('fills every row of 12 columns', () => {
    for (const counts of [[16, 2, 2, 2, 1, 1, 1, 1, 3], [1], [8, 1], [3, 3, 3], [1, 1, 1, 1, 26, 3]]) {
      const widths = packTiles(counts);
      let row = 0;
      for (const width of widths) {
        row += width;
        expect(row).toBeLessThanOrEqual(12);
        if (row === 12) row = 0;
      }
      expect(row).toBe(0);
    }
  });

  it('gives a lone category and big ones the whole row', () => {
    expect(packTiles([1])).toEqual([12]);
    expect(packTiles([26, 1])).toEqual([12, 12]);
  });
});

describe('scannedItems', () => {
  const items = [{ status: 'upToDate' }, { status: 'missing' }] as ScanItem[];
  const statuses = (online: boolean) => scannedItems({ items, online } as ScanReport).map((item) => item.status);

  it('calls no driver up to date when Windows Update was not reached', () => {
    expect(statuses(true)).toEqual(['upToDate', 'missing']);
    expect(statuses(false)).toEqual(['unchecked', 'missing']);
  });
});
