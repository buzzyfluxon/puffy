import { Search } from 'lucide-react';
import { useEffect, useMemo, useRef, useState } from 'react';
import { invoke } from '../../lib/bridge';
import { fuzzyScore } from '../../lib/fuzzy';
import { spotlight } from '../../lib/spotlight';
import { useDriverStore } from '../../stores/driverStore';
import { useUiStore } from '../../stores/uiStore';
import { GROUP_LABEL, ROUTES, routeFor } from '../app-shell/routes';
import type { RouteDef } from '../app-shell/routes';
import { PLACES } from './places';
import type { DiskInfo } from '../../types/metrics';
import type { DebloatItem, StartupEntry } from '../../types/maintenance';
import type { ViewId } from '../../types/models';

interface SearchResult {
  id: string;
  title: string;
  trail: string;
  keywords: string;
  view: ViewId;
  pendingSearch?: string;
  spot?: string;
}

const SHOWN = 20;
const LEAST_SCORE = 28;

function placeOf(route: RouteDef): string {
  const section = { drivers: 'Driver Booster', widgets: 'Widgets', utility: GROUP_LABEL[route.group], shared: 'App' }[route.mode];
  return `${section} / ${route.label}`;
}

const PAGES: SearchResult[] = ROUTES.map((route) => ({
  id: `page-${route.id}`,
  title: route.label,
  trail: placeOf(route),
  keywords: `${route.keywords} ${route.sub}`,
  view: route.id,
}));

const OPTIONS: SearchResult[] = PLACES.map(({ title, view, words }) => ({
  id: `place-${view}-${title}`,
  title,
  trail: placeOf(routeFor(view)),
  keywords: words ?? '',
  view,
  spot: title,
}));

function bestScore(query: string, result: SearchResult): number {
  return Math.max(
    fuzzyScore(query, result.title) * 1.2,
    fuzzyScore(query, result.keywords),
    fuzzyScore(query, result.trail) * 0.8,
  ) as number;
}

export function CommandPalette({ open, onClose }: { open: boolean; onClose: () => void }) {
  const setView = useUiStore((s) => s.setView);
  const setPendingSearch = useUiStore((s) => s.setPendingSearch);
  const [query, setQuery] = useState('');
  const [active, setActive] = useState(0);
  const [debloatItems, setDebloatItems] = useState<DebloatItem[]>([]);
  const [startup, setStartup] = useState<StartupEntry[]>([]);
  const [disks, setDisks] = useState<DiskInfo[]>([]);
  const drivers = useDriverStore((s) => s.report);
  const loadDrivers = useDriverStore((s) => s.loadLast);
  const inputRef = useRef<HTMLInputElement>(null);
  const activeRef = useRef<HTMLLIElement>(null);

  useEffect(() => {
    if (!open) return;
    setQuery('');
    setActive(0);
    inputRef.current?.focus();
    void invoke<DebloatItem[]>('debloat_list').then(setDebloatItems).catch(() => {});
    void invoke<StartupEntry[]>('startup_list').then(setStartup).catch(() => {});
    void invoke<DiskInfo[]>('list_disks').then(setDisks).catch(() => {});
    void loadDrivers();
  }, [open, loadDrivers]);

  const everything = useMemo<SearchResult[]>(() => {
    const results: SearchResult[] = [...PAGES, ...OPTIONS];
    for (const { device } of drivers?.items ?? []) {
      if (device.isVirtual) continue;
      results.push({
        id: `driver-${device.deviceId}`,
        title: device.name,
        trail: 'Driver Booster / Scan',
        keywords: `driver ${device.manufacturer} ${device.category}`,
        view: 'driverScan',
        spot: device.name,
      });
    }
    for (const item of debloatItems) {
      results.push({
        id: `debloat-${item.id}`,
        title: item.name,
        trail: `Debloat / ${item.category}`,
        keywords: `${item.description} ${item.target ?? ''} ${item.recommendation}`,
        view: 'debloat',
        pendingSearch: item.name,
      });
    }
    for (const entry of startup) {
      results.push({
        id: `startup-${entry.id}`,
        title: entry.name,
        trail: 'Startup / ' + (entry.command.split('\\').pop() ?? entry.command),
        keywords: `${entry.command} ${entry.id}`,
        view: 'startup',
      });
    }
    for (const disk of disks) {
      results.push({
        id: `disk-${disk.id}`,
        title: `${disk.mount} ${disk.name}`,
        trail: 'Disks / volume',
        keywords: `${disk.fileSystem} ${disk.kind} ${disk.health.status}`,
        view: 'disks',
      });
    }
    return results;
  }, [debloatItems, startup, disks, drivers]);

  const results = useMemo(() => {
    return everything
      .map((result) => ({ result, score: bestScore(query, result) }))
      .filter((entry) => entry.score > (query.trim() ? LEAST_SCORE : 0))
      .sort((a, b) => b.score - a.score)
      .slice(0, SHOWN)
      .map((entry) => entry.result);
  }, [everything, query]);

  useEffect(() => {
    setActive((current) => Math.min(current, Math.max(results.length - 1, 0)));
  }, [results.length]);

  const activeId = results[active]?.id;
  useEffect(() => {
    activeRef.current?.scrollIntoView?.({ block: 'nearest' });
  }, [activeId]);

  if (!open) return null;

  const choose = (result: SearchResult | undefined) => {
    if (!result) return;
    setView(result.view);
    if (result.pendingSearch !== undefined) setPendingSearch(result.pendingSearch);
    if (result.spot !== undefined) spotlight(result.spot);
    onClose();
  };

  return (
    <div
      className="fixed inset-0 z-[60] flex items-start justify-center px-4 pt-[14vh] backdrop-blur-md"
      style={{ background: 'var(--scrim)' }}
      role="presentation"
      onClick={onClose}
    >
      <div
        role="dialog"
        aria-modal="true"
        aria-label="Search everything"
        className="glass-raised animate-rise-in w-full max-w-2xl overflow-hidden rounded-[var(--r-xl)]"
        onClick={(event) => event.stopPropagation()}
      >
        <div className="flex items-center gap-3 border-b border-border px-5 py-4">
          <Search size={18} className="shrink-0 text-accent" aria-hidden />
          <input
            ref={inputRef}
            value={query}
            onChange={(event) => {
              setQuery(event.target.value);
              setActive(0);
            }}
            onKeyDown={(event) => {
              if (event.key === 'ArrowDown') {
                event.preventDefault();
                setActive((current) => Math.min(current + 1, results.length - 1));
              } else if (event.key === 'ArrowUp') {
                event.preventDefault();
                setActive((current) => Math.max(current - 1, 0));
              } else if (event.key === 'Enter') {
                event.preventDefault();
                choose(results[active]);
              } else if (event.key === 'Escape') {
                onClose();
              }
            }}
            placeholder="Search pages, drivers, widgets, tweaks, settings…"
            aria-label="Search everything"
            role="combobox"
            aria-expanded
            aria-controls="search-results"
            aria-activedescendant={activeId ? `search-${activeId}` : undefined}
            className="flex-1 bg-transparent font-display text-[16px] tracking-tight text-text outline-none placeholder:text-faint"
          />
          <kbd className="rounded-md border border-border px-2 py-0.5 text-[10.5px] font-medium text-faint">Esc</kbd>
        </div>
        <ul id="search-results" role="listbox" aria-label="Results" className="max-h-[22rem] overflow-y-auto p-2">
          {results.length === 0 && (
            <li className="px-4 py-8 text-center text-[13px] text-muted">
              Nothing matches “{query}”.
            </li>
          )}
          {results.map((result, index) => (
            <li key={result.id} ref={index === active ? activeRef : undefined} id={`search-${result.id}`} role="option" aria-selected={index === active}>
              <button
                type="button"
                onMouseMove={() => setActive(index)}
                onClick={() => choose(result)}
                className={`flex w-full items-center justify-between gap-3 rounded-[11px] px-3.5 py-2.5 text-left transition-colors ${
                  index === active ? 'bg-[rgb(var(--accent-rgb)/0.14)]' : 'hover:bg-[var(--hover)]'
                }`}
              >
                <span className={`min-w-0 flex-1 truncate text-[13.5px] font-medium ${index === active ? 'text-text' : 'text-text'}`}>
                  {result.title}
                </span>
                <span className="shrink-0 text-[11px] text-muted">{result.trail}</span>
              </button>
            </li>
          ))}
        </ul>
        <div className="flex items-center justify-between border-t border-border px-5 py-2 text-[11px] text-faint">
          <span>↑↓ to move · Enter to open</span>
          <span className="numeric">{results.length} result{results.length === 1 ? '' : 's'}</span>
        </div>
      </div>
    </div>
  );
}
