import type { DuplicateGroup, DuplicateReport, ScanEntry } from '../types/files';

export type FileChange =
  | { kind: 'removed'; path: string; sizeBytes: number }
  | { kind: 'renamed'; path: string; newPath: string; newName: string };

const isIn = (path: string, folder: string) => path.toLowerCase().startsWith(`${folder.replace(/\\$/, '')}\\`.toLowerCase());

export function movedPath(path: string, change: FileChange): string | null {
  const itself = path === change.path;
  if (!itself && !isIn(path, change.path)) return path;
  if (change.kind === 'removed') return null;
  return `${change.newPath}${path.slice(change.path.length)}`;
}

export function applyToFiles<T extends { path: string; name: string }>(files: T[], change: FileChange): T[] {
  return files.flatMap((file) => {
    const path = movedPath(file.path, change);
    if (path === null) return [];
    if (path === file.path) return [file];
    return [{ ...file, path, name: change.kind === 'renamed' && file.path === change.path ? change.newName : file.name }];
  });
}

export function applyToEntries(entries: ScanEntry[], change: FileChange): ScanEntry[] {
  const next = applyToFiles(entries, change);
  if (change.kind !== 'removed') return next;
  return next.map((entry) => (entry.isDir && isIn(change.path, entry.path) ? { ...entry, sizeBytes: Math.max(0, entry.sizeBytes - change.sizeBytes) } : entry));
}

export function mergeListing(known: ScanEntry[], listed: ScanEntry[]): ScanEntry[] {
  const before = new Map(known.map((entry) => [entry.path, entry]));
  return listed.map((entry) => (entry.isDir ? (before.get(entry.path) ?? entry) : entry)).sort((a, b) => b.sizeBytes - a.sizeBytes);
}


function withGroups(report: DuplicateReport, groups: DuplicateGroup[]): DuplicateReport {
  const left = groups
    .filter((group) => group.files.length > 1)
    .map((group) => ({ ...group, wastedBytes: group.sizeBytes * (group.files.length - 1) }));
  return { ...report, groups: left, wastedBytes: left.reduce((sum, group) => sum + group.wastedBytes, 0) };
}

export function withoutFiles(report: DuplicateReport, gone: ReadonlySet<string>): DuplicateReport {
  return withGroups(
    report,
    report.groups.map((group) => ({ ...group, files: group.files.filter((file) => !gone.has(file.path)) })),
  );
}

export function applyToDuplicates(report: DuplicateReport, change: FileChange): DuplicateReport {
  return withGroups(
    report,
    report.groups.map((group) => ({
      ...group,
      files: group.files.flatMap((file) => {
        const path = movedPath(file.path, change);
        return path === null ? [] : [{ ...file, path }];
      }),
    })),
  );
}

export function copiesOf(report: DuplicateReport): Set<string> {
  return new Set(report.groups.flatMap((group) => group.files.slice(1).map((file) => file.path)));
}

export function listedMarks(report: DuplicateReport, marked: ReadonlySet<string>): Set<string> {
  return new Set(report.groups.flatMap((group) => group.files.map((file) => file.path)).filter((path) => marked.has(path)));
}
