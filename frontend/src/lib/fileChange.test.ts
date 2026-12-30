import { describe, expect, it } from 'vitest';
import type { DuplicateReport, ScanEntry } from '../types/files';
import { applyToDuplicates, applyToEntries, copiesOf, listedMarks, mergeListing, withoutFiles } from './fileChange';

const entry = (path: string, sizeBytes: number, isDir = false): ScanEntry => ({
  name: path.split('\\').pop() ?? path, path, isDir, sizeBytes, files: 1, folders: 0, modifiedMs: null,
});

const group = (hash: string, sizeBytes: number, paths: string[]) => ({
  hash, sizeBytes, wastedBytes: sizeBytes * (paths.length - 1), files: paths.map((path) => ({ path, modifiedMs: null })),
});

const report: DuplicateReport = {
  root: 'C:\\', filesScanned: 9, bytesHashed: 9, elapsedMs: 9, wastedBytes: 250,
  groups: [group('a', 100, ['C:\\a1', 'C:\\a2', 'C:\\a3']), group('b', 50, ['C:\\old\\b', 'C:\\b'])],
};

describe('applyToEntries', () => {
  const entries = [entry('C:\\Games', 500, true), entry('C:\\Games2', 90, true), entry('C:\\big.iso', 80)];

  it('drops a removed item and leaves the rest', () => {
    const next = applyToEntries(entries, { kind: 'removed', path: 'C:\\big.iso', sizeBytes: 80 });
    expect(next.map((item) => item.name)).toEqual(['Games', 'Games2']);
  });

  it('makes the folders above a removed item smaller', () => {
    const next = applyToEntries(entries, { kind: 'removed', path: 'C:\\Games\\old\\pak.vpk', sizeBytes: 200 });
    expect(next.map((item) => item.sizeBytes)).toEqual([300, 90, 80]);
  });

  it('renames in place, with everything inside', () => {
    const change = { kind: 'renamed', path: 'C:\\Games', newPath: 'C:\\Play', newName: 'Play' } as const;
    expect(applyToEntries(entries, change)[0]).toMatchObject({ name: 'Play', path: 'C:\\Play', sizeBytes: 500 });
    expect(applyToEntries([entry('C:\\Games\\a.txt', 1)], change)[0]).toMatchObject({ name: 'a.txt', path: 'C:\\Play\\a.txt' });
  });
});

describe('mergeListing', () => {
  it('keeps measured folder sizes and takes new files', () => {
    const known = [entry('C:\\Games', 500, true), entry('C:\\gone', 3)];
    const listed = [entry('C:\\new.bin', 700), entry('C:\\Games', 0, true)];
    expect(mergeListing(known, listed).map((item) => [item.name, item.sizeBytes])).toEqual([['new.bin', 700], ['Games', 500]]);
  });
});

describe('duplicates', () => {
  it('counts the wasted space again after a removal', () => {
    const next = withoutFiles(report, new Set(['C:\\a3', 'C:\\b']));
    expect(next.groups.map((item) => item.hash)).toEqual(['a']);
    expect(next.wastedBytes).toBe(100);
    expect(next.groups[0]?.wastedBytes).toBe(100);
  });

  it('ticks every copy except the oldest', () => {
    expect([...copiesOf(report)]).toEqual(['C:\\a2', 'C:\\a3', 'C:\\b']);
  });

  it('forgets ticks on files that left the list', () => {
    const change = { kind: 'removed', path: 'C:\\old', sizeBytes: 50 } as const;
    const next = applyToDuplicates(report, change);
    expect([...listedMarks(next, copiesOf(report))]).toEqual(['C:\\a2', 'C:\\a3']);
  });
});
