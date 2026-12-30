import { create } from 'zustand';
import { createJSONStorage, persist } from 'zustand/middleware';
import type { Tone } from '../components/ui/tone';
import type { JobDone, JobProgress, JobUndo } from '../types/jobs';

export type NoticeTier = 'high' | 'medium' | 'low';

const TIER_TONE: Record<NoticeTier, Tone> = { high: 'bad', medium: 'accent', low: 'good' };

export interface Notice {
  id: number;
  tone: Tone;
  title: string;
  message?: string;
  atMs: number;
  read: boolean;
  jobId?: string;
  running?: boolean;
  percent?: number | null;
  undo?: JobUndo;
  undone?: boolean;
}

const HISTORY_LIMIT = 100;
const TOAST_MS = 6000;
const TOAST_WITH_UNDO_MS = 10000;

interface NotificationState {
  history: Notice[];
  toasts: number[];
  notify: (notice: { tier: NoticeTier; title: string; message?: string; undo?: JobUndo }) => void;
  jobProgress: (progress: JobProgress) => void;
  jobDone: (done: JobDone) => void;
  dismissToast: (id: number) => void;
  markAllRead: () => void;
  markUndone: (id: number) => void;
  keepUndo: (id: number, undo: JobUndo) => void;
  clear: () => void;
}

function withoutStartupUndo(notice: Notice): Notice {
  if (notice.undo?.kind !== 'startupRestore') return notice;
  const rest = { ...notice };
  delete rest.undo;
  return rest;
}

let nextId = Date.now();
const timers = new Map<number, number>();

export const useNotifications = create<NotificationState>()(
  persist(
    (set, get) => {
      const scheduleDismiss = (id: number, ms: number) => {
        window.clearTimeout(timers.get(id));
        timers.set(
          id,
          window.setTimeout(() => {
            timers.delete(id);
            get().dismissToast(id);
          }, ms),
        );
      };
      const add = (notice: Omit<Notice, 'id' | 'atMs' | 'read'>, dismissAfter: number | null): number => {
        const id = nextId++;
        set((state) => ({
          history: [
            { ...notice, id, atMs: Date.now(), read: false },
            ...(notice.undo?.kind === 'startupRestore' ? state.history.map(withoutStartupUndo) : state.history),
          ].slice(0, HISTORY_LIMIT),
          toasts: [...state.toasts.slice(-3), id],
        }));
        if (dismissAfter !== null) scheduleDismiss(id, dismissAfter);
        return id;
      };

      const runningNotice = (jobId: string) => get().history.find((notice) => notice.running && notice.jobId === jobId);

      return {
        history: [],
        toasts: [],
        notify: ({ tier, title, message, undo }) => {
          add(
            { tone: TIER_TONE[tier], title, ...(message ? { message } : {}), ...(undo ? { undo } : {}) },
            undo ? TOAST_WITH_UNDO_MS : TOAST_MS,
          );
        },
        jobProgress: (progress) => {
          const existing = runningNotice(progress.id);
          if (!existing) {
            add(
              { tone: 'accent', title: progress.title, message: progress.message, jobId: progress.id, running: true, percent: progress.percent },
              null,
            );
            return;
          }
          set((state) => ({
            history: state.history.map((notice) =>
              notice.id === existing.id ? { ...notice, message: progress.message, percent: progress.percent } : notice,
            ),
          }));
        },
        jobDone: (done) => {
          const existing = runningNotice(done.id);
          const finished = {
            tone: (done.ok ? 'good' : 'bad') as Tone,
            title: done.title,
            message: done.summary,
            jobId: done.id,
            running: false,
            percent: 100,
            ...(done.undo ? { undo: done.undo } : {}),
          };
          const ms = done.undo ? TOAST_WITH_UNDO_MS : TOAST_MS;
          if (!existing) {
            add(finished, ms);
            return;
          }
          set((state) => ({
            history: state.history.map((notice) =>
              notice.id === existing.id ? { ...notice, ...finished, atMs: Date.now(), read: false } : notice,
            ),
            toasts: state.toasts.includes(existing.id) ? state.toasts : [...state.toasts.slice(-3), existing.id],
          }));
          scheduleDismiss(existing.id, ms);
        },
        dismissToast: (id) => {
          window.clearTimeout(timers.get(id));
          timers.delete(id);
          set((state) => ({ toasts: state.toasts.filter((item) => item !== id) }));
        },
        markAllRead: () => set((state) => ({ history: state.history.map((notice) => ({ ...notice, read: true })) })),
        markUndone: (id) =>
          set((state) => ({
            history: state.history.map((notice) => (notice.id === id ? { ...notice, undone: true } : notice)),
          })),
        keepUndo: (id, undo) =>
          set((state) => ({ history: state.history.map((notice) => (notice.id === id ? { ...notice, undo } : notice)) })),
        clear: () => set((state) => ({ history: state.history.filter((notice) => notice.running) })),
      };
    },
    {
      name: 'aio-notifications',
      storage: createJSONStorage(() => localStorage),
      partialize: (state) => ({ history: state.history.filter((notice) => !notice.running).map(withoutStartupUndo) }),
    },
  ),
);

export function useUnreadCount(): number {
  return useNotifications((state) => state.history.reduce((count, notice) => count + (notice.read ? 0 : 1), 0));
}

export function notify(tier: NoticeTier, title: string, message?: string, undo?: JobUndo) {
  useNotifications.getState().notify({ tier, title, ...(message ? { message } : {}), ...(undo ? { undo } : {}) });
}
