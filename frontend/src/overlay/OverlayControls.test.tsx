import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { mockKeyboard } from '../lib/keyboardMocks';
import { OverlayControls } from './OverlayControls';
import type { OverlaySettings } from './types';

const settings: OverlaySettings = { enabled: true, metrics: [], layout: 'stacked', x: 100, y: 3, opacity: 35, fontSize: 'standard', fontColor: 'white', hotkey: 'Alt+W', monitors: [], followMouse: false, hideIdle: false };

vi.mock('../lib/bridge', () => ({ insideTauri: false, invoke: vi.fn(async (command: string) => mockKeyboard(command)) }));

describe('Overlay monitors', () => {
  it('picks monitors for the statistics, or follows the mouse', async () => {
    const update = vi.fn(async () => null);
    render(<OverlayControls settings={settings} update={update} snapshot={null} hotkeys={[]} sections={['monitors']} />);
    fireEvent.click(await screen.findByRole('checkbox', { name: 'Display 2: VG27AQ' }));
    expect(update).toHaveBeenLastCalledWith({ monitors: ['DISPLAY#MAIN', 'DISPLAY#SIDE'] });
    fireEvent.click(screen.getByRole('button', { name: 'All monitors' }));
    expect(update).toHaveBeenLastCalledWith({ monitors: ['all'] });
    fireEvent.click(screen.getByRole('switch', { name: 'Follow the mouse' }));
    expect(update).toHaveBeenLastCalledWith({ followMouse: true });
  });
});
