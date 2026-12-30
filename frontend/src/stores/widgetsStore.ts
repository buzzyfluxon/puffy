import { create } from 'zustand';
import { invoke } from '../lib/bridge';
import { same } from '../lib/same';
import type { WidgetOptions, WidgetStatus } from '../types/widgets';

export type WidgetTask = 'try' | 'start' | 'stop' | 'autostart' | 'repair';

const GATHER_MS = 200;
const ONE_STEP_MS = 900;
const UNDO_STEPS = 30;

interface Step {
  at: number;
  before: Partial<WidgetOptions>;
}

interface WidgetsState {
  status: WidgetStatus | null;
  pending: Partial<WidgetOptions>;
  busy: WidgetTask | null;
  error: string | null;
  refresh: () => Promise<void>;
  set: <K extends keyof WidgetOptions>(key: K, value: WidgetOptions[K]) => void;
  apply: (patch: Partial<WidgetOptions>) => void;
  steps: Step[];
  undo: () => void;
  start: (trial: boolean) => Promise<void>;
  stop: () => Promise<void>;
  setAutostart: (enabled: boolean) => Promise<void>;
  openSettings: () => Promise<void>;
  repair: () => Promise<void>;
}

const messageOf = (error: unknown) => (error instanceof Error ? error.message : String(error));

export const useWidgetsStore = create<WidgetsState>((set, get) => {
  let timer: number | undefined;
  let sending: Promise<void> | null = null;
  let unread = false;
  let changes = 0;
  let last = { keys: '', at: 0 };
  let count = 0;
  let good = 0;
  let taken: (Step & { takenAt: number })[] = [];

  const send = async () => {
    const patch = get().pending;
    if (Object.keys(patch).length === 0) return;
    const upTo = count;
    try {
      const status = await invoke<WidgetStatus>('widgets_configure', { patch });
      const left = Object.entries(get().pending).filter(([key, value]) => patch[key as keyof WidgetOptions] !== value);
      changes += 1;
      good = upTo;
      taken = taken.filter(({ takenAt }) => takenAt > upTo);
      set({ status, pending: Object.fromEntries(left) });
    } catch (error) {
      const left = Object.entries(get().pending).filter(([key, value]) => patch[key as keyof WidgetOptions] !== value);
      unread = false;
      changes += 1;
      last = { keys: '', at: 0 };
      const back = taken.filter(({ at, takenAt }) => takenAt <= upTo && at <= good).map(({ at, before }) => ({ at, before }));
      taken = taken.filter(({ takenAt }) => takenAt > upTo);
      const steps = [...get().steps.filter(({ at }) => at <= good || at > upTo), ...back].sort((a, b) => a.at - b.at);
      set({ pending: Object.fromEntries(left), error: messageOf(error), steps });
    }
  };
  const change = (patch: Partial<WidgetOptions>) => {
    set({ pending: { ...get().pending, ...patch }, error: null });
    window.clearTimeout(timer);
    timer = window.setTimeout(() => void flush(), GATHER_MS);
  };
  const current = (): Partial<WidgetOptions> => ({ ...get().status?.options, ...get().pending });
  const remember = (patch: Partial<WidgetOptions>) => {
    const { status, steps } = get();
    if (!status?.options) return;
    const now = current();
    const keys = Object.keys(patch) as (keyof WidgetOptions)[];
    const id = keys.join();
    const goesOn = id === last.keys && Date.now() - last.at < ONE_STEP_MS;
    last = { keys: id, at: Date.now() };
    if (goesOn) return;
    const before = Object.fromEntries(keys.map((key) => [key, now[key]])) as Partial<WidgetOptions>;
    set({ steps: [...steps, { at: ++count, before }].slice(-UNDO_STEPS) });
  };
  const flush = async () => {
    window.clearTimeout(timer);
    while (sending) await sending;
    sending = send().finally(() => {
      sending = null;
    });
    await sending;
  };

  const run = async (task: WidgetTask, work: () => Promise<WidgetStatus>) => {
    if (get().busy) return;
    set({ busy: task, error: null });
    try {
      await flush();
      const status = await work();
      changes += 1;
      set({ status });
    } catch (error) {
      set({ error: messageOf(error) });
    } finally {
      set({ busy: null });
      if (get().error) void get().refresh();
    }
  };

  return {
    status: null,
    pending: {},
    busy: null,
    error: null,
    steps: [],
    refresh: async () => {
      if (get().busy || sending) return;
      const seen = changes;
      try {
        const status = await invoke<WidgetStatus>('widgets_status');
        if (!get().busy && !sending && seen === changes) {
          const old = get().status?.options;
          const elsewhere = Object.keys(status.options ?? {}).filter((key) => old && !same(old[key as keyof WidgetOptions], status.options?.[key as keyof WidgetOptions]));
          const steps = get().steps.filter(({ before }) => !elsewhere.some((key) => key in before));
          set({ status, ...(unread ? { error: null } : {}), ...(steps.length < get().steps.length ? { steps } : {}) });
        }
        unread = false;
      } catch (error) {
        unread = true;
        set({ error: messageOf(error) });
      }
    },
    set: (key, value) => get().apply({ [key]: value }),
    apply: (wanted) => {
      const now = current();
      const patch = Object.fromEntries(Object.entries(wanted).filter(([key, value]) => !(key in now) || !same(now[key as keyof WidgetOptions], value))) as Partial<WidgetOptions>;
      if (Object.keys(patch).length === 0) return;
      remember(patch);
      change(patch);
    },
    undo: () => {
      const { steps } = get();
      const step = steps.at(-1);
      if (!step) return;
      last = { keys: '', at: 0 };
      taken = [...taken, { ...step, takenAt: ++count }];
      set({ steps: steps.slice(0, -1) });
      change(step.before);
    },
    start: (trial) => run(trial ? 'try' : 'start', () => invoke<WidgetStatus>('widgets_start', { trial })),
    stop: () => run('stop', () => invoke<WidgetStatus>('widgets_stop')),
    setAutostart: (enabled) => run('autostart', () => invoke<WidgetStatus>('widgets_autostart', { enabled })),
    repair: () => run('repair', () => invoke<WidgetStatus>('widgets_repair')),
    openSettings: async () => {
      try {
        await invoke('widgets_open_settings');
      } catch (error) {
        set({ error: messageOf(error) });
      }
    },
  };
});
