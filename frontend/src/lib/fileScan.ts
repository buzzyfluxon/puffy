import { invoke } from './bridge';

let latest = 0;
let running: Promise<unknown> = Promise.resolve();

const stop = () => invoke('scan_cancel').catch(() => {});

export function stopFileScan(): void {
  latest += 1;
  void stop();
}

export function runFileScan<T>(command: 'scan_directory' | 'analyze_folder' | 'find_duplicates', args: Record<string, unknown>): Promise<T> {
  const mine = ++latest;
  const before = running;
  const scan = (async () => {
    await stop();
    await before;
    if (mine !== latest) throw new Error('The search was cancelled.');
    return invoke<T>(command, args);
  })();
  running = scan.catch(() => {});
  return scan;
}
