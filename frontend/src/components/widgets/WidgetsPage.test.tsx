import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { invoke } from '../../lib/bridge';
import { useUiStore } from '../../stores/uiStore';
import { WIDGET_DEFAULTS } from '../../lib/widgetDefaults';
import { useControlLevel } from '../../stores/controlLevel';
import { useWidgetsStore } from '../../stores/widgetsStore';
import type { WidgetStatus } from '../../types/widgets';
import { supportWarning } from './catalog';
import { WidgetInsidePage } from './InsidePage';
import { WidgetsPage } from './WidgetsPage';

vi.mock('../../lib/bridge', () => ({ invoke: vi.fn(), insideTauri: false, bridgeAvailable: true }));
const call = vi.mocked(invoke);

const base: WidgetStatus = {
  support: 'full', windowsBuild: 26100, hasBattery: false, available: true, smoothVersion: '0.6.0',
  running: false, trial: false, transparency: true, taskbarHidden: false, startWithWindows: false, trayIcons: 0, screens: [], optionsError: null,
  options: { ...WIDGET_DEFAULTS, theme: 'dark', islands: ['cpu', 'status', 'pill', 'apps'] },
};

function open(change: Partial<WidgetStatus> = {}, Page = WidgetsPage) {
  const status = { ...base, ...change };
  call.mockImplementation(async (command) => {
    if (command === 'widgets_start') return { ...status, running: true };
    if (command === 'window_wallpaper') return { image: null, color: null };
    if (command === 'widgets_render') throw new Error('not in this test');
    return status;
  });
  useWidgetsStore.setState({ status, pending: {}, busy: null, error: null, steps: [] });
  render(<Page />);
}
const started = () => call.mock.calls.filter(([command]) => command === 'widgets_start');
const press = (name: string, within: ParentNode = document) =>
  fireEvent.click(Array.from(within.querySelectorAll('button')).find((button) => button.textContent === name)!);

describe('WidgetsPage', () => {
  beforeEach(() => {
    window.matchMedia ??= vi.fn().mockReturnValue({ matches: false, addEventListener: vi.fn(), removeEventListener: vi.fn() });
    call.mockReset();
    localStorage.clear();
    useControlLevel.setState({ level: 'minimal' });
    useUiStore.setState({ view: 'widgets' });
  });

  it('asks once before it replaces the taskbar', async () => {
    open();
    press('Turn on');
    expect(started()).toEqual([]);
    press('Turn on', await screen.findByRole('dialog'));
    await waitFor(() => expect(started()).toEqual([['widgets_start', { trial: false }]]));
    expect(await screen.findByText('Widgets are on')).toBeInTheDocument();
    cleanup();
    call.mockReset();
    open();
    press('Turn on');
    await waitFor(() => expect(started()).toHaveLength(1));
  });

  it('offers everything for an idle PC in one place, also while the cards are off', () => {
    open({ running: true, options: { ...WIDGET_DEFAULTS, desktopOn: false } });
    const pick = screen.getByRole('radiogroup', { name: 'Widgets on your desktop' });
    fireEvent.click(Array.from(pick.querySelectorAll('[role=radio]')).find((radio) => radio.textContent === 'Only when idle')!);
    expect(useWidgetsStore.getState().pending).toEqual({ desktopOn: true, desktopShown: 'idle' });
    fireEvent.click(screen.getByRole('switch', { name: 'Blur the background' }));
    expect(useWidgetsStore.getState().pending.desktopBlur).toBe(true);
    expect(screen.getByRole('slider', { name: 'Idle after' })).toBeEnabled();
  });

  it('starts a trial without a question, since it replaces nothing', async () => {
    open();
    press('Try beside the taskbar');
    await waitFor(() => expect(started()).toEqual([['widgets_start', { trial: true }]]));
  });

  it('says so at the top when the taskbar was left hidden', async () => {
    open({ taskbarHidden: true });
    press('Bring it back now');
    await waitFor(() => expect(call).toHaveBeenCalledWith('widgets_stop'));
    cleanup();
    open({ taskbarHidden: true, running: true });
    expect(screen.queryByText('Bring it back now')).toBeNull();
  });

  it('can always bring back a hidden taskbar', async () => {
    open({ taskbarHidden: true });
    press('Bring it back');
    await waitFor(() => expect(call).toHaveBeenCalledWith('widgets_stop'));
  });

  it('says what the widgets leave out on a desktop PC', () => {
    open({}, WidgetInsidePage);
    expect(screen.getByText(/leave battery and power saving out/)).toBeInTheDocument();
    cleanup();
    open({ hasBattery: true }, WidgetInsidePage);
    expect(screen.getByText(/show its battery and power saving/)).toBeInTheDocument();
  });

  const pending = () => useWidgetsStore.getState().pending;

  it('has a few big choices in Minimal control', () => {
    open();
    fireEvent.click(screen.getByRole('radio', { name: /^Clear/ }));
    expect(pending()).toMatchObject({ glass: 'wallpaper', tint: 0.34 });
    screen.getByRole('radio', { name: /^Clear/ }).focus();
    fireEvent.keyDown(screen.getByRole('radio', { name: /^Clear/ }), { key: 'ArrowRight' });
    expect(pending()).toMatchObject({ glass: 'wallpaper', tint: 0.62, motion: 'calm' });
    fireEvent.click(screen.getByRole('radio', { name: 'Quiet' }));
    expect(pending()).toMatchObject({ doNotDisturb: true });
    fireEvent.click(screen.getByRole('switch', { name: 'New Start, Alt + Tab and Win + V' }));
    expect(pending()).toMatchObject({ winKey: false, altTab: false, clipboardKey: false });
    fireEvent.click(screen.getByRole('switch', { name: 'Show Processor' }));
    expect(pending().islands).toEqual(['status', 'pill', 'apps']);
  });

  it('has a card for each page in Advanced control, which says how things are', () => {
    open();
    fireEvent.click(screen.getByRole('radio', { name: 'Advanced control' }));
    expect(pending()).toEqual({});
    fireEvent.click(screen.getByRole('button', { name: /At the bottom, 4 widgets/ }));
    expect(useUiStore.getState().view).toBe('widgetBar');
  });

  it('goes back to default after a question, in part or as a whole, and takes that back', async () => {
    open({ options: { ...base.options!, middleClickCloses: true, town: { name: 'Dhaka', region: '', lat: 23.7, lon: 90.4 } } });
    press('Reset to default');
    expect(pending()).toEqual({});
    press('Reset Minimal control', await screen.findByRole('dialog'));
    expect(pending()).toEqual({ theme: 'auto', islands: WIDGET_DEFAULTS.islands });
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    press('Reset to default');
    press('Reset everything', await screen.findByRole('dialog'));
    expect(pending()).toEqual({ theme: 'auto', islands: WIDGET_DEFAULTS.islands, middleClickCloses: false });
    fireEvent.click(await screen.findByRole('button', { name: 'Undo last change' }));
    fireEvent.click(await screen.findByRole('button', { name: 'Undo last change' }));
    expect(pending()).toEqual({ theme: 'dark', islands: base.options!.islands, middleClickCloses: true });
  });

  it('warns on Windows 10 and blocks where it cannot run', () => {
    expect(supportWarning({ support: 'full' })).toBeNull();
    expect(supportWarning({ support: 'windows10' })).toContain('Windows 11');
    open({ support: 'none' });
    expect(screen.getByRole('button', { name: 'Turn on' })).toBeDisabled();
    cleanup();
    open({ available: false });
    expect(screen.getByRole('button', { name: 'Turn on' })).toBeDisabled();
    expect(screen.getByText(/missing from the app’s folder/)).toBeInTheDocument();
  });
});
