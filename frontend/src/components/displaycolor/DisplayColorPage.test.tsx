import { fireEvent, render, screen, within } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { NEUTRAL } from './grade';
import { DisplayColorPage } from './DisplayColorPage';

const calls: [string, Record<string, unknown> | undefined][] = [];
let slow: (() => void)[] | null = null;

const monitor = (number: number, extra = {}) => ({
  key: `DISPLAY#M${number}`, number, name: `Screen ${number}`, adapter: 'NVIDIA', primary: number === 1, x: (number - 1) * 1920, y: 0, width: 1920, height: 1080,
  on: false, grade: NEUTRAL, advancedColor: false, vibrance: { was: 80, default: 50, min: 0, max: 100 }, hue: { was: 0, default: 0, min: -180, max: 180 }, driverNote: null, error: null, ...extra,
});

vi.mock('../../lib/bridge', () => ({
  invoke: vi.fn(async (command: string, args?: Record<string, unknown>) => {
    calls.push([command, args]);
    if (command === 'window_wallpaper') return { image: null, color: null };
    if (command === 'display_color_preview') return null;
    if (command === 'display_color_preset_save') throw new Error('Delete a preset first: there are 30 already.');
    if (command === 'display_color_commit' && slow) {
      await new Promise<void>((resolve) => slow!.push(resolve));
      return { monitors: [monitor(1, { on: true, grade: args!.grade })], presets: [], confirm: null };
    }
    return {
      monitors: [monitor(1), monitor(2, { advancedColor: true, vibrance: null, hue: null, driverNote: "Intel graphics don't let apps change these." })],
      presets: [],
      confirm: command === 'display_color_commit' ? { seconds: 12, keys: ['DISPLAY#M1'] } : null,
    };
  }),
}));

const called = (command: string) => calls.filter(([name]) => name === command).map(([, args]) => args);

HTMLCanvasElement.prototype.getContext = () => null;

describe('Display colours', () => {
  it('takes a preset for the chosen monitor, asks to keep it, and Esc goes back', async () => {
    render(<DisplayColorPage />);
    fireEvent.click(await screen.findByRole('button', { name: 'Warm evening' }));
    const dialog = await screen.findByRole('dialog', { name: 'Keep these colours?' });
    expect(called('display_color_commit')[0]).toMatchObject({ keys: ['DISPLAY#M1'], grade: { temperature: 55 } });
    fireEvent.keyDown(dialog, { key: 'Escape' });
    await vi.waitFor(() => expect(called('display_color_revert').length).toBe(1));
  });

  it('keeps the vibrance as it was until it is changed, and says why a monitor has none', async () => {
    render(<DisplayColorPage />);
    expect(await screen.findByRole('slider', { name: 'Digital vibrance' })).toHaveValue('80');
    fireEvent.click(screen.getByRole('radio', { name: /Display 2/ }));
    expect(screen.getByRole('slider', { name: 'Digital vibrance' })).toBeDisabled();
    expect(screen.getAllByText("Intel graphics don't let apps change these.").length).toBeGreaterThan(0);
    expect(screen.getByText(/uses HDR or automatic colour management/)).toBeInTheDocument();
  });

  it('keeps a change made while the one before is still on its way', async () => {
    calls.length = 0;
    slow = [];
    render(<DisplayColorPage />);
    const slider = await screen.findByRole('slider', { name: 'Brightness' });
    const set = (value: number) => {
      fireEvent.change(slider, { target: { value: String(value) } });
      fireEvent.pointerUp(slider);
    };
    set(105);
    await vi.waitFor(() => expect(slow).toHaveLength(1));
    set(110);
    slow[0]!();
    await vi.waitFor(() => expect(slow).toHaveLength(2));
    expect(slider).toHaveValue('110');
    const contrast = screen.getByRole('slider', { name: 'Contrast' });
    fireEvent.change(contrast, { target: { value: '101' } });
    fireEvent.pointerUp(contrast);
    slow[1]!();
    await vi.waitFor(() => expect(slow).toHaveLength(3));
    expect(called('display_color_commit')[2]).toMatchObject({ grade: { brightness: 110, contrast: 101 } });
    slow[2]!();
    slow = null;
  });

  it('says in the dialog why a preset could not be saved', async () => {
    render(<DisplayColorPage />);
    fireEvent.click(await screen.findByRole('button', { name: 'Save as preset' }));
    const dialog = await screen.findByRole('dialog', { name: 'Save as preset' });
    fireEvent.change(within(dialog).getByRole('textbox', { name: 'Name' }), { target: { value: 'Night' } });
    fireEvent.click(within(dialog).getByRole('button', { name: 'Save' }));
    expect(await within(dialog).findByRole('alert')).toHaveTextContent('there are 30 already');
    expect(screen.getAllByRole('alert')).toHaveLength(1);
  });

  it('speaks of two HDR monitors in the plural', async () => {
    const { invoke } = await import('../../lib/bridge');
    vi.mocked(invoke).mockImplementationOnce(async () => ({ monitors: [monitor(1, { advancedColor: true }), monitor(2, { advancedColor: true })], presets: [], confirm: null }));
    render(<DisplayColorPage />);
    fireEvent.click(await screen.findByRole('radio', { name: 'All monitors' }));
    expect(screen.getByText(/Display 1 and Display 2 use HDR.*ignores .* Turn it off in Windows display settings/)).toBeInTheDocument();
  });

  it('sends a moved slider once, then commits it on release, for all monitors', async () => {
    calls.length = 0;
    render(<DisplayColorPage />);
    fireEvent.click(await screen.findByRole('radio', { name: 'All monitors' }));
    const slider = screen.getByRole('slider', { name: 'Brightness' });
    fireEvent.change(slider, { target: { value: '105' } });
    fireEvent.change(slider, { target: { value: '110' } });
    await vi.waitFor(() => expect(called('display_color_preview')).toHaveLength(1));
    expect(called('display_color_preview')[0]).toMatchObject({ keys: ['DISPLAY#M1', 'DISPLAY#M2'], grade: { brightness: 110 } });
    fireEvent.pointerUp(slider);
    await vi.waitFor(() => expect(called('display_color_commit')[0]).toMatchObject({ grade: { brightness: 110 } }));
  });
});
