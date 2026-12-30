import { create } from 'zustand';
import { useInsights } from '../stores/insightsStore';
import { notify, useNotifications } from '../stores/notificationStore';
import type { JobUndo } from '../types/jobs';
import { invoke } from './bridge';
import { messageOf } from './errors';

export const useUndoCount = create<Record<JobUndo['kind'], number>>(() => ({
  quarantineRestore: 0,
  debloatRevert: 0,
  startupRestore: 0,
}));

interface Outcome {
  done: number;
  already: number;
  left: JobUndo | null;
  reason?: string;
}

interface RestoredMany {
  restored: string[];
  failed: { id: string; error: string }[];
}

async function restoreFiles(ids: string[]): Promise<Outcome> {
  const { restored, failed } = await invoke<RestoredMany>('quarantine_restore_many', { ids });
  return {
    done: restored.length,
    already: 0,
    left: failed.length > 0 ? { kind: 'quarantineRestore', ids: failed.map(({ id }) => id) } : null,
    ...(failed[0] ? { reason: messageOf(failed[0].error) } : {}),
  };
}

async function revertTweaks(itemIds: string[]): Promise<Outcome> {
  const failed: string[] = [];
  let done = 0;
  let reason: string | undefined;
  for (const itemId of itemIds) {
    try {
      if (await invoke<boolean>('debloat_revert', { itemId })) done += 1;
    } catch (error) {
      failed.push(itemId);
      reason ??= messageOf(error);
    }
  }
  return {
    done,
    already: itemIds.length - done - failed.length,
    left: failed.length > 0 ? { kind: 'debloatRevert', itemIds: failed } : null,
    ...(reason ? { reason } : {}),
  };
}

function run(undo: JobUndo): Promise<Outcome> {
  switch (undo.kind) {
    case 'quarantineRestore':
      return restoreFiles(undo.ids);
    case 'debloatRevert':
      return revertTweaks(undo.itemIds);
    case 'startupRestore':
      return invoke('startup_restore', { id: undo.id }).then(() => ({ done: 1, already: 0, left: null }));
  }
}

function describe(kind: JobUndo['kind'], count: number): string {
  const one = count === 1;
  if (kind === 'quarantineRestore') return `${count} ${one ? 'file' : 'files'} restored`;
  if (kind === 'debloatRevert') return `${count} ${one ? 'tweak' : 'tweaks'} reverted`;
  return 'The startup entry is back';
}

function refreshAfter(kind: JobUndo['kind']) {
  if (kind === 'quarantineRestore') void useInsights.getState().refreshJunk();
  if (kind === 'debloatRevert') void useInsights.getState().refreshDebloat();
  if (kind === 'startupRestore') void useInsights.getState().refreshStartup();
  useUndoCount.setState((counts) => ({ [kind]: counts[kind] + 1 }));
}

export async function performUndo(noticeId: number, undo: JobUndo): Promise<void> {
  let outcome: Outcome;
  try {
    outcome = await run(undo);
  } catch (error) {
    notify('high', 'Undo failed', messageOf(error));
    return;
  }
  const { done, already, left, reason } = outcome;
  const { markUndone, keepUndo } = useNotifications.getState();
  if (left) keepUndo(noticeId, left);
  else markUndone(noticeId);
  if (done > 0) refreshAfter(undo.kind);

  if (left) {
    const count = left.kind === 'quarantineRestore' ? left.ids.length : left.kind === 'debloatRevert' ? left.itemIds.length : 1;
    notify('high', done > 0 ? 'Undo partly failed' : 'Undo failed', `${done > 0 ? `${describe(undo.kind, done)}, ` : ''}${count} failed${reason ? `: ${reason}` : '.'}`);
  } else if (done === 0) {
    notify('low', 'Nothing left to undo', 'It was already put back.');
  } else {
    notify('low', 'Undone', `${describe(undo.kind, done)}${already > 0 ? `, ${already} already back` : ''}.`);
  }
}
