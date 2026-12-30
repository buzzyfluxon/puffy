import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { invoke } from '../lib/bridge';
import type { WidgetOptions, WidgetStatus } from '../types/widgets';
import { useWidgetsStore } from './widgetsStore';

vi.mock('../lib/bridge', () => ({ invoke: vi.fn() }));
const call = vi.mocked(invoke);
const store = () => useWidgetsStore.getState();

const status = (change: Partial<WidgetStatus> = {}) => ({ running: false, options: { theme: 'auto' } as WidgetOptions, ...change }) as WidgetStatus;

describe('widgetsStore', () => {
  beforeEach(() => {
    vi.useFakeTimers();
    call.mockReset();
    useWidgetsStore.setState({ status: status(), pending: {}, busy: null, error: null, steps: [] });
  });
  afterEach(() => vi.useRealTimers());

  it('shows a choice at once and sends quick changes together', async () => {
    const applied = status({ options: { theme: 'dark', edge: 'top' } as WidgetOptions });
    call.mockResolvedValue(applied);
    store().set('theme', 'dark');
    store().set('edge', 'top');
    expect(store().pending).toEqual({ theme: 'dark', edge: 'top' });
    expect(call).not.toHaveBeenCalled();
    await vi.runAllTimersAsync();
    expect(call.mock.calls).toEqual([['widgets_configure', { patch: { theme: 'dark', edge: 'top' } }]]);
    expect(store()).toMatchObject({ pending: {}, status: applied });
  });

  it('keeps a choice that was made while the last one was on its way', async () => {
    let answer: (value: WidgetStatus) => void = () => {};
    call.mockReturnValueOnce(new Promise<WidgetStatus>((resolve) => (answer = resolve))).mockResolvedValue(status());
    store().set('iconSize', 20);
    await vi.advanceTimersByTimeAsync(250);
    store().set('iconSize', 24);
    answer(status());
    await vi.advanceTimersByTimeAsync(0);
    expect(store().pending).toEqual({ iconSize: 24 });
    await vi.runAllTimersAsync();
    expect(call).toHaveBeenLastCalledWith('widgets_configure', { patch: { iconSize: 24 } });
    expect(store().pending).toEqual({});
  });

  it('goes back to what is in effect when a change fails, and says why', async () => {
    call.mockRejectedValue(new Error('the widgets don’t answer'));
    store().set('theme', 'dark');
    await vi.runAllTimersAsync();
    expect(store()).toMatchObject({ pending: {}, error: 'the widgets don’t answer' });
  });

  it('keeps what was chosen after a change that fails', async () => {
    let fail: (reason: Error) => void = () => {};
    call.mockReturnValueOnce(new Promise((_, reject) => (fail = reject)));
    store().set('theme', 'dark');
    await vi.advanceTimersByTimeAsync(250);
    store().set('iconSize', 20);
    fail(new Error('no answer'));
    await vi.advanceTimersByTimeAsync(0);
    expect(store().pending).toEqual({ iconSize: 20 });
  });

  it('forgets that the state could not be read once it can', async () => {
    call.mockRejectedValueOnce(new Error('busy'));
    await store().refresh();
    expect(store().error).toBe('busy');
    call.mockResolvedValue(status());
    await store().refresh();
    expect(store().error).toBeNull();
  });

  it('sends pending choices before it turns the widgets on', async () => {
    call.mockResolvedValue(status({ running: true }));
    store().set('theme', 'light');
    await store().start(false);
    expect(call.mock.calls.map(([command]) => command)).toEqual(['widgets_configure', 'widgets_start']);
    expect(store()).toMatchObject({ busy: null, status: { running: true } });
  });

  it('takes changes back, one step at a time', async () => {
    const start = { theme: 'auto', edge: 'bottom', iconSize: 26 } as WidgetOptions;
    let options = start;
    call.mockImplementation(async (_, args) => status({ options: (options = { ...options, ...(args?.patch as Partial<WidgetOptions>) }) }));
    useWidgetsStore.setState({ status: status({ options: start }) });
    store().apply({ theme: 'dark', edge: 'top' });
    await vi.runAllTimersAsync();
    for (const size of [27, 28, 30]) store().set('iconSize', size);
    await vi.runAllTimersAsync();
    expect(store().steps).toHaveLength(2);
    store().undo();
    await vi.runAllTimersAsync();
    expect(options).toMatchObject({ theme: 'dark', edge: 'top', iconSize: 26 });
    store().undo();
    await vi.runAllTimersAsync();
    expect(options).toEqual(start);
    expect(store().steps).toEqual([]);
    store().undo();
    expect(store().pending).toEqual({});
  });

  it('knows what a failed change leaves to take back', async () => {
    const start = { theme: 'auto', edge: 'bottom', size: 'normal' } as WidgetOptions;
    let options = start;
    let fail = false;
    call.mockImplementation(async (_, args) => {
      if (fail) throw new Error('no answer');
      return status({ options: (options = { ...options, ...(args?.patch as Partial<WidgetOptions>) }) });
    });
    useWidgetsStore.setState({ status: status({ options: start }) });
    store().set('theme', 'dark');
    await vi.runAllTimersAsync();
    fail = true;
    store().set('edge', 'top');
    store().set('size', 'large');
    await vi.runAllTimersAsync();
    expect(store().steps.map(({ before }) => before)).toEqual([{ theme: 'auto' }]);
    store().undo();
    await vi.runAllTimersAsync();
    expect(store().steps.map(({ before }) => before)).toEqual([{ theme: 'auto' }]);
    fail = false;
    store().undo();
    await vi.runAllTimersAsync();
    expect(options).toEqual(start);
    expect(store().steps).toEqual([]);
  });

  it('takes no step for what is chosen already, and forgets one that was overtaken', async () => {
    const start = { theme: 'auto', islands: ['pill'] } as WidgetOptions;
    useWidgetsStore.setState({ status: status({ options: start }) });
    store().set('theme', 'auto');
    store().set('islands', ['pill']);
    expect(store()).toMatchObject({ steps: [], pending: {} });
    call.mockResolvedValue(status({ options: { ...start, islands: ['pill', 'cpu'] } }));
    store().set('islands', ['pill', 'cpu']);
    await vi.runAllTimersAsync();
    expect(store().steps).toHaveLength(1);
    call.mockResolvedValue(status({ options: { ...start, islands: ['cpu', 'pill'] } }));
    await store().refresh();
    expect(store().steps).toEqual([]);
  });

  it('does not let a state read before a change replace the one after it', async () => {
    let answer: (value: WidgetStatus) => void = () => {};
    call.mockReturnValueOnce(new Promise<WidgetStatus>((resolve) => (answer = resolve)));
    const reading = store().refresh();
    const after = status({ options: { theme: 'dark' } as WidgetOptions });
    call.mockResolvedValue(after);
    store().set('theme', 'dark');
    await vi.runAllTimersAsync();
    answer(status());
    await reading;
    expect(store().status).toEqual(after);
  });

  it('does one thing at a time', async () => {
    useWidgetsStore.setState({ busy: 'start' });
    await store().stop();
    await store().refresh();
    expect(call).not.toHaveBeenCalled();
  });
});
