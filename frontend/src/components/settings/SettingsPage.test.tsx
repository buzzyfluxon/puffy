import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { invoke } from '../../lib/bridge';
import { useChanges } from '../../stores/changesStore';
import { useNotifications } from '../../stores/notificationStore';
import { useSettingsStore } from '../../stores/settingsStore';
import type { AppSettings } from '../../types/models';
import { SettingsPage } from './SettingsPage';

vi.mock('../../lib/bridge', () => ({ invoke: vi.fn() }));

const saved = { mode: 'light', theme: 'midnight', closeToTray: true, metricsIntervalMs: 1000, networkUnit: 'bytes' } as AppSettings;

function shell(refuse = false) {
  let settings = saved;
  vi.mocked(invoke).mockImplementation(async (command: string, args?: Record<string, unknown>) => {
    if (command !== 'update_settings') return false;
    if (refuse) throw new Error('Access is denied.');
    settings = { ...settings, ...(args?.patch as Partial<AppSettings>) };
    return settings;
  });
}

describe('SettingsPage', () => {
  beforeEach(() => {
    useSettingsStore.setState({ settings: saved });
    useChanges.setState({ changes: [] });
    useNotifications.setState({ history: [], toasts: [] });
  });

  it('applies a switch at once, there and back', async () => {
    shell();
    const user = userEvent.setup();
    render(<SettingsPage />);
    const tray = screen.getByRole('switch', { name: 'Close to tray' });
    await user.click(tray);
    expect(tray).not.toBeChecked();
    await user.click(tray);
    expect(tray).toBeChecked();
    expect(useChanges.getState().changes).toEqual([]);
  });

  it('says why a switch could not be saved', async () => {
    shell(true);
    const user = userEvent.setup();
    render(<SettingsPage />);
    await user.click(screen.getByRole('switch', { name: 'Close to tray' }));
    expect(screen.getByRole('switch', { name: 'Close to tray' })).toBeChecked();
    expect(useNotifications.getState().history[0]).toMatchObject({ tone: 'bad', message: 'Access is denied.' });
  });

  it('previews the look, and drops the preview when the saved one is picked again', async () => {
    shell();
    const user = userEvent.setup();
    render(<SettingsPage />);
    await user.click(screen.getByRole('radio', { name: 'Dark' }));
    expect(useChanges.getState().changes).toHaveLength(1);
    await user.click(screen.getByRole('radio', { name: 'Light' }));
    expect(useChanges.getState().changes).toEqual([]);
  });
});
