import { beforeEach, describe, expect, it, vi } from 'vitest';
import { invoke } from './bridge';
import { wasCancelled } from './errors';
import { runFileScan, stopFileScan } from './fileScan';

vi.mock('./bridge', () => ({ invoke: vi.fn() }));

function fakeShell() {
  const started: string[] = [];
  let end: { finish: () => void; cancel: () => void } | undefined;
  vi.mocked(invoke).mockImplementation((command: string, args?: Record<string, unknown>) => {
    if (command === 'scan_cancel') {
      end?.cancel();
      return Promise.resolve(null);
    }
    const path = String(args?.path);
    started.push(path);
    return new Promise((resolve, reject) => {
      end = { finish: () => resolve(path), cancel: () => reject(new Error('the operation was cancelled')) };
    });
  });
  return { started, finish: () => end?.finish() };
}

const settled = (promise: Promise<unknown>) => promise.then(() => 'done', (error) => (wasCancelled(error) ? 'cancelled' : 'failed'));

describe('runFileScan', () => {
  beforeEach(() => {
    vi.mocked(invoke).mockReset();
  });

  it('stops the search before it, and skips one that never started', async () => {
    const shell = fakeShell();
    const first = settled(runFileScan('scan_directory', { path: 'C:\\' }));
    await vi.waitFor(() => expect(shell.started).toEqual(['C:\\']));
    const second = settled(runFileScan('scan_directory', { path: 'D:\\' }));
    const third = settled(runFileScan('find_duplicates', { path: 'E:\\' }));
    expect(await first).toBe('cancelled');
    expect(await second).toBe('cancelled');
    await vi.waitFor(() => expect(shell.started).toEqual(['C:\\', 'E:\\']));
    shell.finish();
    expect(await third).toBe('done');
  });

  it('ends as cancelled when the user stops it', async () => {
    const shell = fakeShell();
    const scan = settled(runFileScan('analyze_folder', { path: 'C:\\' }));
    await vi.waitFor(() => expect(shell.started).toHaveLength(1));
    stopFileScan();
    expect(await scan).toBe('cancelled');
  });
});
