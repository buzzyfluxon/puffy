import { beforeEach, describe, expect, it } from 'vitest';
import type { SystemSnapshot } from '../types/metrics';
import { useMetricsStore } from './metricsStore';

const sample = (cpu: number) => ({ cpu: { usagePercent: cpu }, memory: { usagePercent: 50 }, network: { rxBytesPerSec: 1, txBytesPerSec: 2 } }) as SystemSnapshot;
const store = () => useMetricsStore.getState();

describe('live metrics', () => {
  beforeEach(() => {
    store().setWatched(true);
    useMetricsStore.setState({ latest: null, cpuHistory: [], ramHistory: [], rxHistory: [], txHistory: [], diskReadHistory: [], diskWriteHistory: [] });
  });

  it('changes nothing while the window can’t be seen, and loses no sample', () => {
    store().push(sample(1));
    store().setWatched(false);
    let changes = 0;
    const stop = useMetricsStore.subscribe(() => (changes += 1));
    store().push(sample(2));
    store().push(sample(3));
    expect(changes).toBe(0);
    expect(store().cpuHistory).toEqual([1]);
    store().setWatched(true);
    stop();
    expect(changes).toBe(1);
    expect(store().cpuHistory).toEqual([1, 2, 3]);
    expect(store().latest?.cpu.usagePercent).toBe(3);
  });

  it('keeps five minutes', () => {
    for (let n = 0; n < 310; n += 1) store().push(sample(n));
    expect(store().cpuHistory).toHaveLength(300);
    expect(store().cpuHistory[0]).toBe(10);
  });
});
