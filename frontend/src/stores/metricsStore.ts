import { create } from 'zustand';
import type { SystemSnapshot } from '../types/metrics';
import { useSettingsStore } from './settingsStore';

export const HISTORY_CAPACITY = 300;

interface MetricsState {
  latest: SystemSnapshot | null;
  cpuHistory: number[];
  ramHistory: number[];
  rxHistory: number[];
  txHistory: number[];
  diskReadHistory: number[];
  diskWriteHistory: number[];
  push: (snapshot: SystemSnapshot) => void;
  setWatched: (watched: boolean) => void;
}

let waiting: SystemSnapshot[] = [];
let watched = true;

function append(history: number[], values: number[]): number[] {
  return [...history, ...values].slice(-HISTORY_CAPACITY);
}

function added(state: MetricsState, samples: SystemSnapshot[]): Partial<MetricsState> {
  return {
    latest: samples.at(-1) ?? state.latest,
    cpuHistory: append(state.cpuHistory, samples.map((sample) => sample.cpu.usagePercent)),
    ramHistory: append(state.ramHistory, samples.map((sample) => sample.memory.usagePercent)),
    rxHistory: append(state.rxHistory, samples.map((sample) => sample.network.rxBytesPerSec)),
    txHistory: append(state.txHistory, samples.map((sample) => sample.network.txBytesPerSec)),
    diskReadHistory: append(state.diskReadHistory, samples.map((sample) => sample.disk?.readBytesPerSec ?? 0)),
    diskWriteHistory: append(state.diskWriteHistory, samples.map((sample) => sample.disk?.writeBytesPerSec ?? 0)),
  };
}

export const useMetricsStore = create<MetricsState>((set) => ({
  latest: null,
  cpuHistory: [],
  ramHistory: [],
  rxHistory: [],
  txHistory: [],
  diskReadHistory: [],
  diskWriteHistory: [],
  push: (snapshot) => {
    if (watched) set((state) => added(state, [snapshot]));
    else waiting = [...waiting, snapshot].slice(-HISTORY_CAPACITY);
  },
  setWatched: (now) => {
    watched = now;
    if (!now || waiting.length === 0) return;
    const samples = waiting;
    waiting = [];
    set((state) => added(state, samples));
  },
}));

export function useMetricsInterval(): number {
  return useSettingsStore((s) => s.settings?.metricsIntervalMs ?? 1000);
}
