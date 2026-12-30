import type { GearItem, Program } from '../../types/drivers';

export type ProgramFilter = 'updates' | 'all' | 'ignored';

export function shownPrograms(programs: Program[], filter: ProgramFilter, search: string): Program[] {
  const words = search.trim().toLowerCase();
  return programs.filter((program) => {
    if (filter === 'updates' && (!program.outdated || program.ignored)) return false;
    if (filter === 'ignored' && !program.ignored) return false;
    return !words || `${program.name} ${program.publisher} ${program.id}`.toLowerCase().includes(words);
  });
}

export function gearText({ status, connected, latest, maker }: GearItem): string {
  if (status === 'outdated') return 'A newer version is out.';
  if (status === 'upToDate') return 'You have the newest version.';
  if (status === 'notInstalled') return latest ? `Its software isn’t installed. The newest is ${latest}.` : `Its software isn’t installed. ${maker} publishes no version number.`;
  return connected ? `${maker} publishes no version number the app could compare.` : `Installed, but ${maker} publishes no version number the app could compare.`;
}
