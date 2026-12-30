import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { invoke } from '../../lib/bridge';
import { useControlLevel } from '../../stores/controlLevel';
import { useUiStore } from '../../stores/uiStore';
import { useWidgetsStore } from '../../stores/widgetsStore';
import type { WidgetStatus } from '../../types/widgets';
import { ROUTES } from '../app-shell/routes';
import { AGREED } from '../widgets/agreed';
import { Sidebar } from './Sidebar';

vi.mock('../../lib/bridge', () => ({ invoke: vi.fn(), insideTauri: false, bridgeAvailable: false }));
const call = vi.mocked(invoke);
const status = (change: Partial<WidgetStatus>) => ({ running: false, trial: false, available: true, support: 'full', ...change }) as WidgetStatus;

function open(change: Partial<WidgetStatus> = {}) {
  const now = status(change);
  call.mockImplementation(async (command) => (command === 'widgets_stop' ? status({}) : command === 'widgets_start' ? status({ running: true }) : now));
  useWidgetsStore.setState({ status: now, pending: {}, busy: null, error: null, steps: [] });
  return render(<Sidebar />);
}

describe('Widgets sidebar', () => {
  beforeEach(() => {
    call.mockReset();
    localStorage.clear();
    useControlLevel.setState({ level: 'minimal' });
    useUiStore.setState({ view: 'widgets', mode: 'widgets' });
  });

  it('has two pages in Minimal control and all of them in Advanced control', () => {
    open();
    expect(screen.getByRole('button', { name: 'Home' })).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Bar' })).toBeNull();
    fireEvent.click(screen.getByRole('button', { name: /Want more/ }));
    for (const { label } of ROUTES.filter(({ mode }) => mode === 'widgets')) expect(screen.getByRole('button', { name: label })).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: 'Bar' }));
    expect(useUiStore.getState().view).toBe('widgetBar');
    expect(localStorage.getItem('widgets-control')).toBe('advanced');
  });

  it('turns them on and off from the small card, but asks on the first page before the first time', async () => {
    useUiStore.setState({ view: 'widgetInside' });
    const first = open();
    fireEvent.click(screen.getByRole('switch', { name: 'Widgets' }));
    expect(useUiStore.getState().view).toBe('widgets');
    expect(call).not.toHaveBeenCalledWith('widgets_start', expect.anything());
    first.unmount();
    localStorage.setItem(AGREED, '1');
    open();
    fireEvent.click(screen.getByRole('switch', { name: 'Widgets' }));
    await waitFor(() => expect(call).toHaveBeenCalledWith('widgets_start', { trial: false }));
    await waitFor(() => expect(screen.getByRole('switch', { name: 'Widgets' })).toBeChecked());
    fireEvent.click(screen.getByRole('switch', { name: 'Widgets' }));
    await waitFor(() => expect(call).toHaveBeenCalledWith('widgets_stop'));
  });

  it('shows them only in their section', () => {
    useUiStore.setState({ view: 'dashboard', mode: 'utility' });
    open();
    expect(screen.queryByRole('switch', { name: 'Widgets' })).toBeNull();
  });
});
