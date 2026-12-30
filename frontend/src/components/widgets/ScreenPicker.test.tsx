import { fireEvent, render, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { WIDGET_DEFAULTS } from '../../lib/widgetDefaults';
import { useWidgetsStore } from '../../stores/widgetsStore';
import type { WidgetOptions, WidgetScreen, WidgetStatus } from '../../types/widgets';
import { ScreenPicker } from './ScreenPicker';

vi.mock('../../lib/bridge', () => ({ invoke: vi.fn(async () => ({})), insideTauri: false, bridgeAvailable: true }));

const one: WidgetScreen = { key: 'DISPLAY#A', number: 1, name: 'EK220Q H3', primary: true, x: 0, y: 0, width: 1920, height: 1080, taskbar: true };
const two: WidgetScreen = { ...one, key: 'DISPLAY#B', number: 2, name: 'LM22-B201SW', primary: false, x: 1920 };

function open(screens: WidgetScreen[], options: Partial<WidgetOptions> = {}) {
  useWidgetsStore.setState({ status: { screens } as WidgetStatus, pending: {}, busy: null, error: null, steps: [] });
  render(<ScreenPicker options={{ ...WIDGET_DEFAULTS, ...options }} />);
}

describe('ScreenPicker', () => {
  beforeEach(() => vi.clearAllMocks());

  it('names the screens as Windows does and switches one', () => {
    open([one, two]);
    expect(screen.getByText('Display 1: EK220Q H3')).toBeInTheDocument();
    fireEvent.click(screen.getByRole('switch', { name: /LM22-B201SW/ }));
    expect(useWidgetsStore.getState().pending).toEqual({ allScreens: true, screensOff: ['DISPLAY#B'] });
  });

  it('keeps the bar on the last screen', () => {
    open([one, two], { screensOff: ['DISPLAY#B'] });
    fireEvent.click(screen.getByRole('switch', { name: /EK220Q/ }));
    expect(useWidgetsStore.getState().pending).toEqual({});
    expect(screen.getByText('Shows the Windows taskbar')).toBeInTheDocument();
  });

  it('says when Windows would show nothing there', () => {
    open([one, { ...two, taskbar: false }], { screensOff: ['DISPLAY#B'] });
    expect(screen.getByRole('button', { name: 'Taskbar settings' })).toBeInTheDocument();
  });

  it('has nothing to choose with one screen', () => {
    open([one]);
    expect(screen.queryByRole('switch')).toBeNull();
  });
});
