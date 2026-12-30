import { ChevronDown, Gauge, HardDrive, History, LayoutGrid, PanelLeftClose, PanelLeftOpen, PanelsTopLeft, Rocket, ShieldCheck, SlidersHorizontal, Trash2, Wrench } from 'lucide-react';
import { AnimatePresence, motion } from 'motion/react';
import { useEffect, useRef, useState } from 'react';
import { cn } from '../../lib/cn';
import { formatBytes } from '../../lib/format';
import { GRADE_LABEL, GRADE_TONE } from '../../lib/health';
import { springSnappy, springSoft } from '../../lib/motion';
import { useHealth } from '../../lib/useHealth';
import { totalJunk, useInsights } from '../../stores/insightsStore';
import { useUnreadCount } from '../../stores/notificationStore';
import { saveSettings, useSettingsStore } from '../../stores/settingsStore';
import { issueCount, updateCount, useDriverStore } from '../../stores/driverStore';
import { useUiStore } from '../../stores/uiStore';
import { WidgetsLogo } from '../widgets/WidgetsLogo';
import { WidgetNav, WidgetsCard } from './WidgetNav';
import { Label, NavItem } from './NavItem';
import type { ViewId } from '../../types/models';
import { GROUP_LABEL, GROUP_ORDER, ROUTES, routeFor } from '../app-shell/routes';
import type { AppMode, RouteDef, RouteGroup } from '../app-shell/routes';
import { Badge } from '../ui/Display';
import { RingGauge } from '../ui/RingGauge';
import { Tooltip } from '../ui/Tooltip';

const WIDE = 248;
const NARROW = 72;
const PEEK_CLOSE_MS = 350;

function useBadges(): Partial<Record<ViewId, string>> {
  const unread = useUnreadCount();
  const junk = totalJunk(useInsights((s) => s.junk));
  const update = useInsights((s) => s.update);
  const skipped = useSettingsStore((s) => s.settings?.skippedVersion);
  const badges: Partial<Record<ViewId, string>> = {};
  if (unread > 0) badges.notifications = unread > 99 ? '99+' : String(unread);
  if (junk !== null && junk > 100 * 1024 * 1024) badges.cleaner = formatBytes(junk);
  if (update?.available && update.available.version !== skipped) badges.updater = 'New';
  return badges;
}

const GROUP_ICON: Record<RouteGroup, typeof Gauge> = {
  home: LayoutGrid,
  monitor: Gauge,
  storage: HardDrive,
  clean: Trash2,
  optimize: SlidersHorizontal,
  activity: History,
  booster: Rocket,
  care: ShieldCheck,
  desktop: PanelsTopLeft,
  see: PanelsTopLeft,
  open: PanelsTopLeft,
  work: PanelsTopLeft,
  system: Wrench,
};

const GROUP_TINT: Record<RouteGroup, string> = {
  home: 'var(--accent)',
  monitor: 'var(--cat-documents)',
  storage: 'var(--cat-disk)',
  clean: 'var(--cat-video)',
  optimize: 'var(--cat-images)',
  activity: 'var(--cat-system)',
  booster: 'var(--good)',
  care: 'var(--cat-code)',
  desktop: 'var(--accent)',
  see: 'var(--accent)',
  open: 'var(--accent)',
  work: 'var(--accent)',
  system: 'var(--cat-system)',
};

function TreeChild({ route, active, badge, onSelect }: { route: RouteDef; active: boolean; badge: string | undefined; onSelect: () => void }) {
  return (
    <li className="relative">
      <button
        type="button"
        onClick={onSelect}
        aria-current={active ? 'page' : undefined}
        className={cn(
          'relative flex h-8 w-full items-center gap-2 rounded-[9px] px-3 text-left text-[12.5px] outline-none transition-colors',
          active ? 'font-semibold text-text' : 'font-medium text-muted hover:bg-[var(--hover)] hover:text-text',
        )}
      >
        {active && (
          <motion.span
            layoutId="nav-active-pill"
            transition={springSnappy}
            className="absolute inset-0 rounded-[9px]"
            style={{
              background: 'rgb(var(--accent-rgb) / 0.14)',
              border: '1px solid rgb(var(--accent-rgb) / 0.28)',
              boxShadow: 'inset 0 1px 0 rgb(255 255 255 / 0.1)',
            }}
            aria-hidden
          />
        )}
        <span className="relative flex-1 truncate">{route.label}</span>
        {route.soon && (
          <span className="relative rounded-full px-1.5 text-[9.5px] font-semibold uppercase tracking-wider text-faint" style={{ background: 'var(--surface-sunken)' }}>
            Soon
          </span>
        )}
        {badge && (
          <Badge tone={route.id === 'notifications' ? 'accent' : 'neutral'} className="relative">
            {badge}
          </Badge>
        )}
      </button>
    </li>
  );
}

function HealthCard({ expanded }: { expanded: boolean }) {
  const health = useHealth();
  const navigate = useUiStore((s) => s.navigate);
  const loaded = useInsights((s) => s.loadedAtMs !== null);
  return (
    <button
      type="button"
      onClick={() => navigate('dashboard')}
      aria-label={`PC health ${health.score} of 100, ${GRADE_LABEL[health.grade]}`}
      className={cn('flex w-full items-center gap-3 rounded-[16px] p-2 text-left transition-colors hover:bg-[var(--hover)]', !expanded && 'justify-center')}
      style={{ background: expanded ? 'var(--surface-sunken)' : undefined }}
    >
      <RingGauge value={loaded ? health.score : null} size={38} stroke={4.5} tone={GRADE_TONE[health.grade]} label="PC health">
        <span className="tabular text-[11px] font-bold text-text">{loaded ? health.score : '–'}</span>
      </RingGauge>
      <Label show={expanded} className="flex min-w-0 flex-col">
        <span className="text-[12px] font-semibold text-text">PC health</span>
        <span className="text-[11px] text-muted">
          {loaded ? `${GRADE_LABEL[health.grade]}${health.issues.length ? ` · ${health.issues.length} to fix` : ''}` : 'Checking…'}
        </span>
      </Label>
    </button>
  );
}

const MODES: { mode: AppMode; label: string; short: string; icon: typeof LayoutGrid }[] = [
  { mode: 'utility', label: 'Utility', short: 'Utility', icon: LayoutGrid },
  { mode: 'drivers', label: 'Driver Booster', short: 'Booster', icon: Rocket },
  { mode: 'widgets', label: 'Widgets', short: 'Widgets', icon: PanelsTopLeft },
];

function ModeSwitch({ expanded }: { expanded: boolean }) {
  const mode = useUiStore((s) => s.mode);
  const switchMode = useUiStore((s) => s.switchMode);
  const driverIssues = issueCount(useDriverStore((s) => s.report));
  return (
    <div
      role="radiogroup"
      aria-label="App section"
      className={cn('relative mb-1 flex gap-1 rounded-[14px] p-1', expanded ? 'flex-row' : 'flex-col')}
      style={{ background: 'var(--surface-sunken)' }}
    >
      {MODES.map(({ mode: value, label, short, icon: Icon }) => {
        const active = mode === value;
        const button = (
          <button
            key={value}
            type="button"
            role="radio"
            aria-checked={active}
            aria-label={label}
            title={expanded && short !== label ? label : undefined}
            onClick={() => switchMode(value)}
            className={cn(
              'relative flex min-w-0 items-center justify-center gap-1 rounded-[10px] text-[11.5px] font-semibold outline-none transition-colors',
              expanded ? 'h-8 flex-1' : 'h-9 w-full shrink-0',
              active ? 'text-text' : 'text-faint hover:text-text',
            )}
          >
            {active && (
              <motion.span
                layoutId="mode-thumb"
                transition={springSnappy}
                className="absolute inset-0 rounded-[10px]"
                style={{ background: 'var(--surface-2)', border: '1px solid var(--glass-border)' }}
                aria-hidden
              />
            )}
            {value === 'widgets' ? (
              <WidgetsLogo size={16} className={cn('relative transition-opacity', !active && 'opacity-70')} />
            ) : (
              <Icon size={14} strokeWidth={active ? 2.2 : 1.9} className={cn('relative shrink-0', active && 'text-accent')} aria-hidden />
            )}
            {expanded && <span className="relative truncate">{short}</span>}
            {value === 'drivers' && driverIssues > 0 && <span className="absolute right-1.5 top-1.5 h-1.5 w-1.5 rounded-full bg-accent" aria-hidden />}
          </button>
        );
        return expanded ? (
          button
        ) : (
          <Tooltip key={value} content={label} side="right">
            {button}
          </Tooltip>
        );
      })}
    </div>
  );
}

function DriverCard({ expanded }: { expanded: boolean }) {
  const navigate = useUiStore((s) => s.navigate);
  const report = useDriverStore((s) => s.report);
  const phase = useDriverStore((s) => s.phase);
  const loadLast = useDriverStore((s) => s.loadLast);
  useEffect(() => {
    void loadLast();
  }, [loadLast]);
  const updates = updateCount(report);
  const issues = issueCount(report);
  const total = report?.items.length ?? 0;
  const score = report?.online ? Math.round(((total - Math.min(issues, total)) / Math.max(total, 1)) * 100) : null;
  const unknown = report !== null && !report.online;
  let status = `${updates} update${updates === 1 ? '' : 's'} · ${issues - updates} other`;
  if (phase === 'scanning') status = 'Scanning…';
  else if (!report) status = 'Not scanned yet';
  else if (unknown) status = issues === 0 ? 'Could not check for updates' : `${issues} to fix · updates not checked`;
  else if (issues === 0) status = 'All drivers up to date';
  return (
    <button
      type="button"
      onClick={() => navigate('driverScan')}
      aria-label={`Drivers: ${status}`}
      className={cn('flex w-full items-center gap-3 rounded-[16px] p-2 text-left transition-colors hover:bg-[var(--hover)]', !expanded && 'justify-center')}
      style={{ background: expanded ? 'var(--surface-sunken)' : undefined }}
    >
      <RingGauge value={score} size={38} stroke={4.5} tone={issues === 0 && !unknown ? 'good' : 'warn'} label="Driver health">
        <span className="tabular text-[11px] font-bold text-text">{report && !(unknown && issues === 0) ? issues || '✓' : '–'}</span>
      </RingGauge>
      <Label show={expanded} className="flex min-w-0 flex-col">
        <span className="text-[12px] font-semibold text-text">Drivers</span>
        <span className="truncate text-[11px] text-muted">{status}</span>
      </Label>
    </button>
  );
}

const slideOf = (mode: AppMode) => (mode === 'utility' ? -14 : 14);

export function Sidebar() {
  const view = useUiStore((s) => s.view);
  const mode = useUiStore((s) => s.mode);
  const navigate = useUiStore((s) => s.navigate);
  const peek = useUiStore((s) => s.sidebarPeek);
  const setPeek = useUiStore((s) => s.setSidebarPeek);
  const settings = useSettingsStore((s) => s.settings);
  const badges = useBadges();
  const [toggled, setToggled] = useState<Map<RouteGroup, boolean>>(new Map());
  const closeTimer = useRef<number | undefined>(undefined);

  const collapsed = settings?.sidebarCollapsed ?? false;
  const autoPeek = settings?.autoHideSidebar ?? true;
  const expanded = !collapsed || peek;

  useEffect(() => () => window.clearTimeout(closeTimer.current), []);

  const startPeek = () => {
    window.clearTimeout(closeTimer.current);
    if (collapsed && autoPeek) setPeek(true);
  };
  const endPeek = () => {
    window.clearTimeout(closeTimer.current);
    closeTimer.current = window.setTimeout(() => setPeek(false), PEEK_CLOSE_MS);
  };

  const activeGroup = routeFor(view).group;
  const isOpen = (group: RouteGroup) => toggled.get(group) ?? group === activeGroup;
  const toggleGroup = (group: RouteGroup) =>
    setToggled((current) => new Map(current).set(group, !(current.get(group) ?? group === activeGroup)));

  const select = (id: ViewId) => {
    navigate(id);
    setPeek(false);
  };

  return (
    <motion.div className="relative shrink-0" animate={{ width: collapsed ? NARROW + 12 : WIDE + 12 }} transition={springSoft} initial={false}>
      <motion.nav
        aria-label="Primary"
        initial={false}
        animate={{ width: expanded ? WIDE : NARROW }}
        transition={springSoft}
        onMouseEnter={startPeek}
        onMouseLeave={endPeek}
        className={cn('panel glass absolute bottom-3 left-3 top-1 z-20 flex flex-col overflow-hidden p-2.5', peek && collapsed && 'glass-raised')}
        style={{ borderRadius: 'var(--r-lg)' }}
      >
        <ModeSwitch expanded={expanded} />
        <AnimatePresence mode="wait" initial={false}>
          <motion.div
            key={mode}
            initial={{ opacity: 0, x: slideOf(mode), filter: 'blur(4px)' }}
            animate={{ opacity: 1, x: 0, filter: 'blur(0px)', transition: { duration: 0.22, ease: [0.22, 1, 0.36, 1] } }}
            exit={{ opacity: 0, x: -slideOf(mode), filter: 'blur(4px)', transition: { duration: 0.14 } }}
            className={cn(
              'flex min-h-0 flex-1 flex-col gap-0.5 overflow-y-auto overflow-x-hidden',
              expanded ? 'pr-0.5' : '[scrollbar-width:none] [&::-webkit-scrollbar]:hidden',
            )}
          >
          {mode === 'widgets' && <WidgetNav view={view} expanded={expanded} onSelect={select} />}
          {mode !== 'widgets' && GROUP_ORDER[mode].map((group) => {
            const routes = ROUTES.filter((route) => route.group === group);
            if (group === 'home' || !expanded) {
              return (
                <div key={group} className="flex flex-col gap-0.5">
                  {group !== 'home' && <div className="mx-auto my-2 h-px w-6" style={{ background: 'var(--border)' }} />}
                  {routes.map((route) => (
                    <NavItem key={route.id} route={route} expanded={expanded} active={view === route.id} badge={badges[route.id]} onSelect={() => select(route.id)} />
                  ))}
                </div>
              );
            }
            const open = isOpen(group);
            const GroupIcon = GROUP_ICON[group];
            const containsActive = routes.some((route) => route.id === view);
            return (
              <div key={group} className="flex flex-col">
                <button
                  type="button"
                  onClick={() => toggleGroup(group)}
                  aria-expanded={open}
                  className={cn(
                    'flex h-9 items-center gap-2.5 rounded-[11px] px-2 text-left text-[13px] font-medium transition-colors hover:bg-[var(--hover)]',
                    containsActive ? 'text-text' : 'text-muted hover:text-text',
                  )}
                >
                  <span
                    className="grid h-6 w-6 shrink-0 place-items-center rounded-[7px]"
                    style={{
                      background: `color-mix(in srgb, ${GROUP_TINT[group]} ${containsActive ? '24%' : '15%'}, transparent)`,
                      color: GROUP_TINT[group],
                    }}
                    aria-hidden
                  >
                    <GroupIcon size={13.5} strokeWidth={2.1} aria-hidden />
                  </span>
                  <span className="flex-1 truncate">{GROUP_LABEL[group]}</span>
                  <motion.span animate={{ rotate: open ? 180 : 0 }} transition={springSnappy} className="text-faint">
                    <ChevronDown size={14} aria-hidden />
                  </motion.span>
                </button>
                <AnimatePresence initial={false}>
                  {open && (
                    <motion.ul
                      initial={{ height: 0, opacity: 0 }}
                      animate={{ height: 'auto', opacity: 1 }}
                      exit={{ height: 0, opacity: 0 }}
                      transition={springSoft}
                      className="flex flex-col gap-0.5 overflow-hidden py-0.5 pl-7"
                    >
                      {routes.map((route) => (
                        <TreeChild
                          key={route.id}
                          route={route}
                          active={view === route.id}
                          badge={badges[route.id]}
                          onSelect={() => select(route.id)}
                        />
                      ))}
                    </motion.ul>
                  )}
                </AnimatePresence>
              </div>
            );
          })}
          </motion.div>
        </AnimatePresence>

        <div className="mt-2 flex flex-col gap-1.5 border-t border-border pt-2.5">
          <AnimatePresence mode="wait" initial={false}>
            {!(mode === 'utility' && view === 'dashboard') && (
              <motion.div key={mode} initial={{ opacity: 0, height: 0 }} animate={{ opacity: 1, height: 'auto' }} exit={{ opacity: 0, height: 0 }} transition={{ duration: 0.16 }} className="overflow-hidden">
                {mode === 'drivers' ? <DriverCard expanded={expanded} /> : mode === 'widgets' ? <WidgetsCard expanded={expanded} /> : <HealthCard expanded={expanded} />}
              </motion.div>
            )}
          </AnimatePresence>
          <NavItem route={routeFor('settings')} expanded={expanded} active={view === 'settings'} badge={undefined} onSelect={() => select('settings')} />
          <button
            type="button"
            onClick={() => {
              setPeek(false);
              void saveSettings({ sidebarCollapsed: !collapsed });
            }}
            aria-label={collapsed ? 'Pin sidebar open' : 'Collapse sidebar'}
            className={cn('flex h-8 items-center gap-3 rounded-[10px] text-[12px] text-faint transition-colors hover:bg-[var(--hover)] hover:text-text', expanded ? 'px-3' : 'justify-center')}
          >
            {collapsed ? <PanelLeftOpen size={16} aria-hidden /> : <PanelLeftClose size={16} aria-hidden />}
            <Label show={expanded}>{collapsed ? 'Pin open' : 'Collapse'}</Label>
          </button>
        </div>
      </motion.nav>
    </motion.div>
  );
}
