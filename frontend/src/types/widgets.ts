
export type WidgetSupport = 'full' | 'windows10' | 'arm' | 'none';

export interface WidgetOptions {
  theme: 'auto' | 'dark' | 'light';
  glass: 'live' | 'wallpaper' | 'solid';
  accent: string;
  glassApps: string[];
  glassExcept: string[];
  glassAlso: string[];
  glassMotion: boolean;
  shadow: boolean;
  shadowStrength: number;
  noteIsland: boolean;
  noteIslandSize: 'auto' | 'small' | 'normal' | 'large';
  noteIslandOn: 'active' | 'main' | 'every';
  noteIslandSpeed: 'smooth' | 'fast' | 'slow';
  notchOn: boolean;
  notchShow: string[];
  notchScreens: 'main' | 'active' | 'every';
  notchWhen: 'running' | 'always' | 'news';
  notchSeconds: number;
  notchHover: boolean;
  notchBarToo: boolean;
  notchGames: boolean;
  notchSmall: 'icons' | 'text';
  notchLook: 'black' | 'glass';
  notchSize: number;
  glassBehind: 'wallpaper' | 'live';
  glassText: 'balanced' | 'clear' | 'glass';
  motion: 'springy' | 'calm';
  size: 'small' | 'normal' | 'large' | 'larger';
  edge: 'bottom' | 'top';
  startAt: 'apps' | 'pill' | 'left' | 'middle' | 'right';
  hide: 'never' | 'covered' | 'always';
  iconSize: number;
  barGlass: 'maximised' | 'open' | 'always' | 'never';
  barGlassStrength: number;
  barColour: string;
  barColourStrength: number;
  appsInMiddle: boolean;
  shrink: boolean;
  trayAuto: boolean;
  allScreens: boolean;
  screensOff: string[];
  floatingPanels: boolean;
  magnify: boolean;
  islands: string[];
  combine: boolean;
  groups: string[][];
  music: boolean;
  timer: boolean;
  stash: boolean;
  todo: boolean;
  notifications: boolean;
  calendar: boolean;
  replaceTaskbar: boolean;
  winKey: boolean;
  altTab: boolean;
  switcherStyle: 'grid' | 'flip' | 'cover';
  switcherReflections: boolean;
  clipboardKey: boolean;
  clipboardHistory: boolean;
  skipSecrets: boolean;
  language: string;
  name: string;
  clock: 'auto' | 'h24' | 'h12';
  weekStartsMonday: boolean;
  volumeKeys: boolean;
  stepAside: boolean;
  tint: number;
  font: string;
  speed: 'relaxed' | 'normal' | 'snappy';
  scrollTitles: boolean;
  albumColour: boolean;
  appsOn: 'everywhere' | 'main-and-own' | 'own';
  reserveSpace: boolean;
  middleClickCloses: boolean;
  labels: boolean;
  badges: boolean;
  diskShows: 'free' | 'activity';
  hiddenApps: string[];
  focusMinutes: number;
  searchEngine: 'google' | 'duck-duck-go' | 'bing' | 'brave';
  searchBrowser: string;
  searchWindow: 'small' | 'medium' | 'large' | 'full';
  findFiles: boolean;
  recentFiles: boolean;
  allApps: boolean;
  doNotDisturb: boolean;
  alertsInPill: boolean;
  alertSeconds: number;
  loginCodes: boolean;
  screenshots: boolean;
  agents: 'off' | 'needed' | 'all';
  muted: string[];
  aiClaude: boolean;
  aiCodex: boolean;
  aiT3: boolean;
  aiSources: string[];
  aiDetail: 'rings' | 'numbers' | 'names';
  aiCount: 'left' | 'used';
  aiLimit: 'fullest' | 'session' | 'week';
  aiWarn: boolean;
  town: WidgetTown | null;
  units: 'celsius' | 'fahrenheit';
  calendars: string[];
  github: string;
  downloadSources: string[];
  downloadsTell: boolean;
  downloadsRing: boolean;
  desktopOn: boolean;
  lockOn: boolean;
  desktopIcons: 'show' | 'idle' | 'hide';
  desktopShown: 'always' | 'idle';
  desktopBlur: boolean;
  desktopIconsAfter: number;
  desktopItems: DeskItem[];
}

export type DeskKind = 'title' | 'clock' | 'calendar' | 'todo' | 'note' | 'weather' | 'music' | 'system' | 'batteries' | 'power' | 'picture';
export type DeskAnchor = 'top-left' | 'top' | 'top-right' | 'left' | 'middle' | 'right' | 'bottom-left' | 'bottom' | 'bottom-right';
export type DeskSize = 'small' | 'medium' | 'large';
export type DeskStyle = 'glass' | 'dark' | 'light' | 'plain';

export interface DeskItem {
  kind: DeskKind;
  lock: boolean;
  screen: string;
  anchor: DeskAnchor;
  x: number;
  y: number;
  size: DeskSize;
  style: DeskStyle;
  text: string;
  file: string;
  seconds: boolean;
  edited: number;
}

export interface DeskPicture {
  image: string;
  size: [number, number];
  radius: number;
  ground: Record<'top' | 'bottom' | 'rim', [number, number, number, number]> | null;
}

export interface WidgetTown {
  name: string;
  region: string;
  lat: number;
  lon: number;
}

export interface WidgetProgram {
  file: string;
  name: string;
  running: boolean;
}

export interface WidgetScreen {
  key: string;
  number: number;
  name: string;
  primary: boolean;
  x: number;
  y: number;
  width: number;
  height: number;
  work?: [number, number, number, number];
  dpi?: number;
  taskbar: boolean;
}

export interface WidgetStatus {
  support: WidgetSupport;
  windowsBuild: number | null;
  hasBattery: boolean;
  available: boolean;
  smoothVersion: string;
  running: boolean;
  trial: boolean;
  transparency: boolean;
  taskbarHidden: boolean;
  startWithWindows: boolean;
  lockScreen?: 'picture' | 'spotlight' | 'slideshow' | 'managed';
  trayIcons: number;
  screens: WidgetScreen[];
  options: WidgetOptions | null;
  optionsError: string | null;
}
