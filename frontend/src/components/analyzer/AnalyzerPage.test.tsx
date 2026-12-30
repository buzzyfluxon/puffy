import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import { invoke } from '../../lib/bridge';
import { useInsights } from '../../stores/insightsStore';
import type { DiskInfo } from '../../types/metrics';
import { AnalyzerPage } from './AnalyzerPage';

vi.mock('../../lib/bridge', () => ({ invoke: vi.fn() }));

describe('AnalyzerPage', () => {
  it('offers a new scan after Stop, without an error', async () => {
    let cancel = () => {};
    vi.mocked(invoke).mockImplementation((command: string) => {
      if (command === 'scan_directory') {
        return new Promise((_, reject) => {
          cancel = () => reject(new Error('the operation was cancelled'));
        });
      }
      if (command === 'scan_cancel') cancel();
      return Promise.resolve([]);
    });
    useInsights.setState({ disks: [{ id: 'C:\\', mount: 'C:\\' } as DiskInfo] });
    const user = userEvent.setup();
    const { unmount } = render(<AnalyzerPage />);
    await vi.waitFor(() => expect(invoke).toHaveBeenCalledWith('scan_directory', { path: 'C:\\' }));
    expect(screen.getByText('Scanning…')).toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: 'Stop' }));
    expect(await screen.findByText(/The scan was stopped/)).toBeInTheDocument();
    expect(screen.queryByText('Scanning…')).toBeNull();
    expect(screen.queryByRole('alert')).toBeNull();
    expect(screen.getAllByRole('button', { name: 'Scan' }).length).toBeGreaterThan(0);

    vi.mocked(invoke).mockClear();
    unmount();
    expect(invoke).toHaveBeenCalledWith('scan_cancel');
  });
});
