import { act, render, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { mockEmit } from '../lib/events';
import { mockKeyboard } from '../lib/keyboardMocks';
import type { KeyboardSettings } from '../keyboard/types';
import { OverlayHud } from './OverlayHud';
import { IDLE_EVENT, type OverlaySettings } from './types';

const overlay: OverlaySettings = { enabled: true, metrics: ['cpuUtil'], layout: 'stacked', x: 100, y: 3, opacity: 35, fontSize: 'standard', fontColor: 'white', hotkey: 'Alt+W', monitors: [], followMouse: false, hideIdle: false };
const saved = { overlay, keyboard: mockKeyboard('keyboard_get') as KeyboardSettings, idle: false };

vi.mock('../lib/bridge', () => ({
  insideTauri: false,
  invoke: vi.fn(async (command: string) => {
    if (command === 'overlay_get') return saved.overlay;
    if (command === 'keyboard_get') return saved.keyboard;
    if (command === 'overlay_idle') return saved.idle;
    return mockKeyboard(command);
  }),
}));
vi.mock('../lib/events', async (original) => {
  const bus = new Map<string, Set<(payload: unknown) => void>>();
  return {
    ...(await original<object>()),
    mockEmit: (event: string, payload: unknown) => bus.get(event)?.forEach((handler) => handler(payload)),
    onBackendEvent: async (event: string, handler: (payload: unknown) => void) => {
      const set = bus.get(event) ?? new Set();
      set.add(handler);
      bus.set(event, set);
      return () => set.delete(handler);
    },
  };
});

const away = () => [...document.querySelectorAll('[data-away]')].map((part) => part.getAttribute('data-away') === 'true');

describe('What is on the screen while nobody is there', () => {
  beforeEach(() => {
    window.matchMedia ??= vi.fn().mockReturnValue({ matches: false, addEventListener: vi.fn(), removeEventListener: vi.fn() });
    saved.overlay = { ...overlay };
    saved.keyboard = { ...saved.keyboard, enabled: true, hideIdle: false };
    saved.idle = false;
  });

  it('stays unless asked to go', async () => {
    render(<OverlayHud />);
    await waitFor(() => expect(away()).toEqual([false, false]));
    act(() => mockEmit(IDLE_EVENT, true));
    expect(away()).toEqual([false, false]);
  });

  it('hides only what is to hide, and brings it back', async () => {
    saved.keyboard = { ...saved.keyboard, hideIdle: true };
    render(<OverlayHud />);
    await waitFor(() => expect(away()).toEqual([false, false]));
    act(() => mockEmit(IDLE_EVENT, true));
    expect(away()).toEqual([false, true]);
    act(() => mockEmit(IDLE_EVENT, false));
    expect(away()).toEqual([false, false]);
  });

  it('knows it when it opens while nobody is there', async () => {
    saved.overlay = { ...overlay, hideIdle: true };
    saved.idle = true;
    render(<OverlayHud />);
    await waitFor(() => expect(away()).toEqual([true, false]));
  });
});
