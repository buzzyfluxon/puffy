import { beforeEach, describe, expect, it, vi } from 'vitest';
import { useChanges } from './changesStore';
import { useNotifications } from './notificationStore';

const stage = (label: string, apply: () => Promise<void>) => useChanges.getState().stage({ section: 'Settings', label, kind: 'modified', apply });

describe('saving staged changes', () => {
  beforeEach(() => {
    useChanges.setState({ changes: [] });
    useNotifications.setState({ history: [], toasts: [] });
  });

  it('goes on after a failure, keeps that change and names it', async () => {
    const motion = vi.fn(async () => {});
    stage('Color mode', async () => { throw new Error('Disk is full.'); });
    stage('Motion', motion);
    await useChanges.getState().saveAll();
    expect(motion).toHaveBeenCalledOnce();
    expect(useChanges.getState().changes.map((change) => change.label)).toEqual(['Color mode']);
    expect(useNotifications.getState().history[0]).toMatchObject({ tone: 'bad', message: 'Color mode: Disk is full.' });
  });

  it('keeps a choice made while the one before is being saved', async () => {
    const later = vi.fn(async () => {});
    stage('Motion', async () => stage('Motion', later));
    await useChanges.getState().saveAll();
    expect(useChanges.getState().changes).toHaveLength(1);
    expect(later).not.toHaveBeenCalled();
  });
});
