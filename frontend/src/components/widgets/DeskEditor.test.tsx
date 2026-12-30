import { fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { invoke } from '../../lib/bridge';
import { WIDGET_DEFAULTS } from '../../lib/widgetDefaults';
import { useWidgetsStore } from '../../stores/widgetsStore';
import type { WidgetOptions, WidgetStatus } from '../../types/widgets';
import { DeskEditor } from './DeskEditor';
import { useWidgetOptions } from './useWidgets';

vi.mock('../../lib/bridge', () => ({ invoke: vi.fn(), insideTauri: false, bridgeAvailable: true }));
const call = vi.mocked(invoke);

function Editor() {
  const options = useWidgetOptions();
  return options && <DeskEditor options={options} />;
}
function open(change: Partial<WidgetStatus> = {}, options: Partial<WidgetOptions> = {}) {
  const status: WidgetStatus = {
    support: 'full', windowsBuild: 26100, hasBattery: false, available: true, smoothVersion: '0.6.0', running: true, trial: false, transparency: true, taskbarHidden: true,
    startWithWindows: true, trayIcons: 0, optionsError: null, lockScreen: 'picture',
    screens: [{ key: 'DISPLAY#A#1', number: 1, name: 'A', primary: true, x: 0, y: 0, width: 1920, height: 1080, work: [0, 0, 1920, 1000], taskbar: true }],
    options: { ...WIDGET_DEFAULTS, ...options }, ...change,
  };
  call.mockImplementation(async (command, args) => {
    if (command === 'window_wallpaper') return { image: null, color: null };
    if (command === 'widgets_cards') return (args!.cards as unknown[]).map(() => ({ image: 'data:image/png;base64,', size: [100, 50], radius: 14, ground: null }));
    if (command === 'widgets_choose_picture') return 'C:\\Pictures\\a.jpg';
    return status;
  });
  useWidgetsStore.setState({ status, pending: {}, busy: null, error: null, steps: [] });
  render(<Editor />);
}
const items = () => useWidgetsStore.getState().pending.desktopItems!;

describe('the editor of the cards', () => {
  beforeEach(() => {
    window.matchMedia ??= vi.fn().mockReturnValue({ matches: false, addEventListener: vi.fn(), removeEventListener: vi.fn() });
    call.mockReset();
  });

  it('has them painted by the widgets, without telling where they lie', async () => {
    open();
    await waitFor(() => expect(call).toHaveBeenCalledWith('widgets_cards', expect.anything()));
    const [, args] = call.mock.calls.find(([command]) => command === 'widgets_cards')!;
    const cards = args!.cards as Record<string, unknown>[];
    expect(cards).toHaveLength(6);
    expect(cards.every(({ x, y, lock, screen: on }) => x === 0 && y === 0 && lock === false && on === '')).toBe(true);
    await waitFor(() => expect(document.querySelectorAll('img')).toHaveLength(6));
  });

  it('offers 12 and 24 hours beside the clock', () => {
    open();
    fireEvent.click(screen.getByRole('button', { name: 'Clock card' }));
    fireEvent.click(screen.getByRole('radio', { name: '12-hour' }));
    expect(useWidgetsStore.getState().pending).toMatchObject({ clock: 'h12' });
    fireEvent.click(screen.getByRole('button', { name: 'Title card' }));
    expect(screen.queryByRole('radio', { name: '12-hour' })).toBeNull();
  });

  it('has the pictures painted with the time as it was chosen', async () => {
    open({}, { clock: 'h12' });
    await waitFor(() => expect(call).toHaveBeenCalledWith('widgets_cards', expect.objectContaining({ clock: 'h12' })));
  });

  it('moves a card with the arrow keys, and takes that back', () => {
    open();
    const clock = screen.getByRole('button', { name: 'Clock card' });
    fireEvent.keyDown(clock, { key: 'ArrowRight' });
    expect(items()[1]).toMatchObject({ kind: 'clock', anchor: 'bottom-left', x: 1403 });
    useWidgetsStore.getState().undo();
    expect(items()).toEqual(WIDGET_DEFAULTS.desktopItems);
  });

  it('adds, changes and removes cards', async () => {
    open();
    fireEvent.click(screen.getByRole('button', { name: 'Add Photo' }));
    expect(items()).toHaveLength(9);
    fireEvent.click(screen.getByRole('radio', { name: 'Large' }));
    fireEvent.click(screen.getByRole('button', { name: 'Choose a photo' }));
    await waitFor(() => expect(items()[8]).toMatchObject({ kind: 'picture', size: 'large', file: 'C:\\Pictures\\a.jpg' }));
    fireEvent.click(screen.getByRole('button', { name: 'Remove card' }));
    expect(items()).toEqual(WIDGET_DEFAULTS.desktopItems);
    fireEvent.focus(screen.getByRole('button', { name: 'Note card' }));
    fireEvent.change(screen.getByRole('textbox', { name: 'Text' }), { target: { value: 'Milk\nTea' } });
    expect(items()[5]).toMatchObject({ text: 'Milk\nTea' });
    expect(items()[5]!.edited).toBeGreaterThan(0);
  });

  it('removes a card with the X in its corner', () => {
    open();
    fireEvent.click(screen.getByRole('button', { name: 'Remove Title card' }));
    expect(items().map(({ kind }) => kind)).toEqual(WIDGET_DEFAULTS.desktopItems.slice(1).map(({ kind }) => kind));
  });

  it('asks before it removes what somebody has written, and keeps the keyboard in the editor', async () => {
    const [title, clock, , , , note] = WIDGET_DEFAULTS.desktopItems;
    open({}, { desktopItems: [title!, { ...note!, text: 'Milk' }, clock!] });
    const card = screen.getByRole('button', { name: 'Note card' });
    card.focus();
    fireEvent.keyDown(card, { key: 'Delete' });
    fireEvent.click(within(await screen.findByRole('dialog')).getByRole('button', { name: 'Cancel' }));
    expect(useWidgetsStore.getState().pending).toEqual({});
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    fireEvent.keyDown(screen.getByRole('button', { name: 'Note card' }), { key: 'Delete' });
    fireEvent.click(within(await screen.findByRole('dialog')).getByRole('button', { name: 'Remove' }));
    expect(items().map(({ kind }) => kind)).toEqual(['title', 'clock']);
    expect(screen.getByRole('button', { name: 'Clock card' })).toHaveFocus();
    fireEvent.keyDown(document.activeElement!, { key: 'Delete' });
    expect(screen.getByRole('button', { name: 'Title card' })).toHaveFocus();
    fireEvent.keyDown(document.activeElement!, { key: 'Delete' });
    expect(items()).toEqual([]);
    expect(screen.getByRole('group', { name: 'Your desktop' })).toHaveFocus();
  });

  it('says why a photo was refused', async () => {
    open({}, { desktopItems: [] });
    fireEvent.click(screen.getByRole('button', { name: 'Add Photo' }));
    call.mockRejectedValue(new Error('This photo is not on a drive of this PC.'));
    fireEvent.click(screen.getByRole('button', { name: 'Choose a photo' }));
    expect(await screen.findByRole('alert')).toHaveTextContent(/^This photo is not on a drive of this PC\.$/);
  });

  it('says that a trial leaves the lock screen alone', () => {
    open({ trial: true });
    expect(screen.queryByText(/your lock screen stays as it is/)).toBeNull();
    fireEvent.click(screen.getByRole('radio', { name: 'Lock screen' }));
    expect(screen.getByText(/your lock screen stays as it is/)).toBeInTheDocument();
  });

  it('warns before anybody can read notes on the lock screen, and offers no clock there', () => {
    open();
    fireEvent.click(screen.getByRole('radio', { name: 'Lock screen' }));
    expect(screen.queryByRole('button', { name: 'Add Clock' })).toBeNull();
    expect(screen.getByText('This clock belongs to Windows')).toBeInTheDocument();
    expect(screen.queryByText(/Anybody who sees/)).toBeNull();
    fireEvent.click(screen.getByRole('button', { name: 'Add Note' }));
    expect(items()[8]).toMatchObject({ kind: 'note', lock: true });
    expect(screen.getByText(/Anybody who sees/)).toBeInTheDocument();
  });

  it('says when Windows chooses the picture of the lock screen itself', () => {
    open({ lockScreen: 'spotlight' });
    expect(screen.queryByText(/Spotlight/)).toBeNull();
    fireEvent.click(screen.getByRole('radio', { name: 'Lock screen' }));
    expect(screen.getByText(/Spotlight/)).toBeInTheDocument();
  });

  it('shows each screen its own cards', () => {
    const second = { key: 'DISPLAY#B#2', number: 2, name: 'B', primary: false, x: 1920, y: 0, width: 1280, height: 1024, taskbar: true };
    const first = { key: 'DISPLAY#A#1', number: 1, name: 'A', primary: true, x: 0, y: 0, width: 1920, height: 1080, taskbar: true };
    open({ screens: [first, second] });
    fireEvent.click(screen.getByRole('radio', { name: 'Display 2' }));
    expect(screen.getByText(/No cards here yet/)).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: 'Add Music' }));
    expect(items()[8]).toMatchObject({ kind: 'music', screen: 'DISPLAY#B#2' });
  });
});
