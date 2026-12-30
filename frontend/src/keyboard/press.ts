import { MOUSE, type KeyboardInput } from './types';

export const MIN_LIT_MS = 70;
export const TICK_MS = 140;

export function createPressStore() {
  let down = new Set<number>();
  const until = new Map<number, number>();
  const lit = new Set<number>();
  const timers = new Map<number, number>();
  const listeners = new Map<number, Set<() => void>>();
  let on = new Set<number>();

  const settle = (id: number) => {
    window.clearTimeout(timers.get(id));
    timers.delete(id);
    const left = (until.get(id) ?? 0) - performance.now();
    const on = down.has(id) || left > 0;
    if (on && !down.has(id)) timers.set(id, window.setTimeout(() => settle(id), left + 1));
    if (on === lit.has(id)) return;
    if (on) lit.add(id);
    else lit.delete(id);
    listeners.get(id)?.forEach((listener) => listener());
  };

  return {
    apply(input: KeyboardInput) {
      const before = down;
      down = new Set(input.down);
      const now = performance.now();
      for (const id of input.tapped) {
        until.set(id, now + (id === MOUSE.wheelUp || id === MOUSE.wheelDown ? TICK_MS : MIN_LIT_MS));
      }
      new Set([...before, ...down, ...input.tapped]).forEach(settle);
      const were = on;
      on = new Set(input.on ?? []);
      for (const id of new Set([...were, ...on])) {
        if (were.has(id) !== on.has(id)) listeners.get(id)?.forEach((listener) => listener());
      }
    },
    isLit: (id: number) => lit.has(id),
    isOn: (id: number) => on.has(id),
    subscribe(id: number, listener: () => void) {
      const set = listeners.get(id) ?? new Set<() => void>();
      set.add(listener);
      listeners.set(id, set);
      return () => {
        set.delete(listener);
      };
    },
    dispose() {
      timers.forEach((timer) => window.clearTimeout(timer));
      timers.clear();
    },
  };
}

export type PressStore = ReturnType<typeof createPressStore>;
