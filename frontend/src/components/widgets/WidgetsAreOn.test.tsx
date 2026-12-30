import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { invoke } from '../../lib/bridge';
import { useWidgetsStore } from '../../stores/widgetsStore';
import { WidgetsAreOn } from './WidgetsAreOn';

vi.mock('../../lib/bridge', async (original) => ({ ...(await original<typeof import('../../lib/bridge')>()), invoke: vi.fn() }));
const call = vi.mocked(invoke);
const answer = (first: boolean) => call.mockImplementation(async (command) => (command === 'widgets_introduce' ? first : { running: false }));

describe('the first start with widgets', () => {
  beforeEach(() => {
    call.mockReset();
    useWidgetsStore.setState({ busy: null, error: null });
  });

  it('says that they are on and turns them off again', async () => {
    answer(true);
    render(<WidgetsAreOn />);
    fireEvent.click(await screen.findByRole('button', { name: 'Turn off' }));
    await waitFor(() => expect(call).toHaveBeenCalledWith('widgets_stop'));
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
  });

  it('stays open with the reason when turning them off fails', async () => {
    call.mockImplementation(async (command) => {
      if (command === 'widgets_stop') throw new Error('they don’t answer');
      return command === 'widgets_introduce';
    });
    render(<WidgetsAreOn />);
    fireEvent.click(await screen.findByRole('button', { name: 'Turn off' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('they don’t answer');
  });

  it('says nothing at any other start', async () => {
    answer(false);
    render(<WidgetsAreOn />);
    await waitFor(() => expect(call).toHaveBeenCalledWith('widgets_introduce'));
    expect(screen.queryByRole('dialog')).toBeNull();
  });
});
