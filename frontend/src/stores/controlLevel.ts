import { create } from 'zustand';

export type ControlLevel = 'minimal' | 'advanced';

const KEY = 'widgets-control';

function saved(): ControlLevel {
  try {
    return localStorage.getItem(KEY) === 'advanced' ? 'advanced' : 'minimal';
  } catch {
    return 'minimal';
  }
}

export const useControlLevel = create<{ level: ControlLevel; setLevel: (level: ControlLevel) => void }>((set) => ({
  level: saved(),
  setLevel: (level) => {
    try {
      localStorage.setItem(KEY, level);
    } catch {
    }
    set({ level });
  },
}));
