import { beforeEach, describe, expect, it } from 'vitest';
import type { JobDone } from '../types/jobs';
import { notify, useNotifications } from './notificationStore';

const done = (change: Partial<JobDone> = {}): JobDone => ({
  id: 'job-1', kind: 'clean', title: 'Clean', ok: true, summary: 'Freed 1 GB', undo: null, finishedAtMs: 1, ...change,
});
const history = () => useNotifications.getState().history;

describe('job notices', () => {
  beforeEach(() => useNotifications.setState({ history: [], toasts: [] }));

  it('turns the running notice into the finished one', () => {
    const { jobProgress, jobDone } = useNotifications.getState();
    jobProgress({ id: 'job-1', kind: 'clean', title: 'Clean', percent: 10, message: 'Moving' });
    jobDone(done());
    expect(history()).toHaveLength(1);
    expect(history()[0]).toMatchObject({ running: false, message: 'Freed 1 GB' });
  });

  it('never touches a finished notice with the same id, nor lends its undo', () => {
    const { jobProgress, jobDone } = useNotifications.getState();
    jobDone(done({ undo: { kind: 'quarantineRestore', ids: ['old'] } }));
    jobProgress({ id: 'job-1', kind: 'debloat', title: 'Debloat', percent: 10, message: 'Applying' });
    jobDone(done({ title: 'Debloat', summary: '2 applied' }));
    expect(history().map((notice) => notice.message)).toEqual(['2 applied', 'Freed 1 GB']);
    expect(history()[0]?.undo).toBeUndefined();
    expect(history()[1]?.undo).toEqual({ kind: 'quarantineRestore', ids: ['old'] });
  });

  it('offers to put back only the startup entry removed last', () => {
    notify('medium', 'Removed', 'Steam', { kind: 'startupRestore', id: 'steam' });
    notify('medium', 'Removed', 'Discord', { kind: 'startupRestore', id: 'discord' });
    expect(history().map((notice) => notice.undo)).toEqual([{ kind: 'startupRestore', id: 'discord' }, undefined]);
  });
});
