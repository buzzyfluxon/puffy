import { fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { invoke } from '../../lib/bridge';
import { useProgramStore } from '../../stores/programStore';
import type { GearItem, Program, ProgramsReport } from '../../types/drivers';
import { gearText, shownPrograms } from './programs';
import { ProgramsPage } from './ProgramsPage';

vi.mock('../../lib/bridge', () => ({ invoke: vi.fn(), insideTauri: false, bridgeAvailable: true }));
const call = vi.mocked(invoke);

const program = (name: string, change: Partial<Program> = {}): Program => ({ id: `Maker.${name}`, name, publisher: 'Maker', installed: '1.0', latest: '2.0', outdated: true, ignored: false, ...change });
const gear: GearItem = { maker: 'GameSir', connected: false, program: 'GameSir Connect', installed: '1.14.5', latest: '1.17.12', date: null, status: 'outdated', wingetId: null, page: 'https://gamesir.com/' };
const report: ProgramsReport = {
  checkedAtMs: Date.now(), tracked: 17676, unknown: 2, unnamedGear: false, wingetAvailable: true, error: null, gear: [gear],
  programs: [program('Git'), program('Node'), program('Steam', { outdated: false, latest: '1.0' }), program('Old', { ignored: true })],
};

function open(state: ProgramsReport | null) {
  call.mockImplementation(async (command) => {
    if (command === 'programs_update') return { results: [{ id: 'Maker.Git', ok: true, message: 'Updated.' }], report };
    return state;
  });
  useProgramStore.setState({ report: state, loaded: true, phase: 'idle', updating: null, error: null });
  render(<ProgramsPage />);
}
const calls = (command: string) => call.mock.calls.filter(([name]) => name === command);

describe('Program updates', () => {
  beforeEach(() => call.mockReset());

  it('shows what is outdated first, and the rest on request', () => {
    expect(shownPrograms(report.programs, 'updates', '').map(({ name }) => name)).toEqual(['Git', 'Node']);
    expect(shownPrograms(report.programs, 'all', 'steam').map(({ name }) => name)).toEqual(['Steam']);
    expect(shownPrograms(report.programs, 'ignored', '').map(({ name }) => name)).toEqual(['Old']);
  });

  it('asks before it updates, and then only what was chosen', async () => {
    open(report);
    expect(screen.getByText('2 programs have an update.')).toBeInTheDocument();
    fireEvent.click(within(screen.getByText('Git').closest('li')!).getByRole('button', { name: 'Update' }));
    expect(calls('programs_update')).toHaveLength(0);
    fireEvent.click(within(await screen.findByRole('dialog')).getByRole('button', { name: 'Update' }));
    await waitFor(() => expect(calls('programs_update')).toEqual([['programs_update', { ids: ['Maker.Git'] }]]));
  });

  it('changes nothing by itself when it opens', () => {
    open(null);
    expect(calls('programs_check')).toHaveLength(0);
    fireEvent.click(screen.getByRole('button', { name: 'Check now' }));
    expect(calls('programs_check')).toHaveLength(1);
  });

  it('says openly when a maker has no list', () => {
    expect(gearText({ ...gear, status: 'noList', latest: null })).toContain('publishes no version number');
    expect(gearText({ ...gear, status: 'notInstalled' })).toContain('The newest is 1.17.12');
    open(report);
    expect(screen.getByRole('button', { name: 'GameSir page' })).toBeInTheDocument();
  });
});
