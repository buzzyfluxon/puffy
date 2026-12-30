import { beforeEach, describe, expect, it, vi } from 'vitest';
import { useNotifications } from '../stores/notificationStore';
import type { JobUndo } from '../types/jobs';
import { invoke } from './bridge';
import { performUndo, useUndoCount } from './undo';

vi.mock('./bridge', () => ({ invoke: vi.fn() }));

const NOTICE = 1;
const first = () => useNotifications.getState().history.find((notice) => notice.id === NOTICE);
const answer = () => useNotifications.getState().history[0];

function offer(undo: JobUndo) {
  useNotifications.setState({ toasts: [], history: [{ id: NOTICE, tone: 'good', title: 'Cleaned', atMs: 1, read: true, undo }] });
  return performUndo(NOTICE, undo);
}

function shell(commands: Record<string, (args?: Record<string, unknown>) => unknown>) {
  vi.mocked(invoke).mockImplementation(async (command: string, args?: Record<string, unknown>) => commands[command]?.(args) ?? null);
}

describe('performUndo', () => {
  beforeEach(() => {
    vi.mocked(invoke).mockReset();
    useUndoCount.setState({ quarantineRestore: 0, debloatRevert: 0, startupRestore: 0 });
  });

  it('restores all files with one call and marks the notice', async () => {
    shell({ quarantine_restore_many: (args) => ({ restored: args?.ids, failed: [] }) });
    await offer({ kind: 'quarantineRestore', ids: ['a', 'b'] });
    expect(vi.mocked(invoke).mock.calls.filter(([command]) => command.startsWith('quarantine'))).toEqual([['quarantine_restore_many', { ids: ['a', 'b'] }]]);
    expect(first()?.undone).toBe(true);
    expect(useUndoCount.getState().quarantineRestore).toBe(1);
  });

  it('keeps what failed for another try', async () => {
    shell({ quarantine_restore_many: () => ({ restored: ['a'], failed: [{ id: 'b', error: 'The file exists.' }] }) });
    await offer({ kind: 'quarantineRestore', ids: ['a', 'b'] });
    expect(first()?.undone).toBeUndefined();
    expect(first()?.undo).toEqual({ kind: 'quarantineRestore', ids: ['b'] });
    expect(answer()).toMatchObject({ tone: 'bad', message: '1 file restored, 1 failed: The file exists.' });
  });

  it('can be tried again when nothing worked', async () => {
    shell({ quarantine_restore_many: () => { throw new Error('Quarantine is locked.'); } });
    await offer({ kind: 'quarantineRestore', ids: ['a'] });
    expect(first()?.undone).toBeUndefined();
    expect(first()?.undo).toEqual({ kind: 'quarantineRestore', ids: ['a'] });
    expect(useUndoCount.getState().quarantineRestore).toBe(0);
    expect(answer()).toMatchObject({ title: 'Undo failed', message: 'Quarantine is locked.' });
  });

  it('counts tweaks that were reverted before as done', async () => {
    shell({ debloat_revert: (args) => args?.itemId === 'x', debloat_applied: () => [] });
    await offer({ kind: 'debloatRevert', itemIds: ['x', 'y'] });
    expect(first()?.undone).toBe(true);
    expect(answer()).toMatchObject({ message: '1 tweak reverted, 1 already back.' });
  });
});
