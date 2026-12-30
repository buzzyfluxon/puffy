export type MouseSide = 'left' | 'right';
export type KeyboardStyle = 'glass' | 'outline';
export type PressedColor = 'accent' | 'white' | 'green' | 'cyan' | 'yellow';
export type KeyLegends = 'symbols' | 'names';

export interface KeyboardSettings {
  enabled: boolean;
  keys: number[];
  mouse: boolean;
  sideButtons: boolean;
  wheel: boolean;
  x: number;
  y: number;
  size: number;
  sameSize: boolean;
  mouseSize: number;
  mouseSide: MouseSide;
  separate: boolean;
  mouseX: number;
  mouseY: number;
  monitors: string[];
  followMouse: boolean;
  hideIdle: boolean;
  voiceDot: boolean;
  opacity: number;
  style: KeyboardStyle;
  pressedColor: PressedColor;
  legends: KeyLegends;
}

export interface KeyboardInput {
  down: number[];
  tapped: number[];
  on?: number[];
}

export interface KeyboardMonitor {
  key: string;
  number: number;
  name: string;
  primary: boolean;
  x: number;
  y: number;
  width: number;
  height: number;
  work: [number, number, number, number];
  dpi: number;
}

export interface Area {
  left: number;
  top: number;
  width: number;
  height: number;
}

export interface HudScreen {
  stats: boolean;
  keys: boolean;
  area: Area;
}

export const KEYBOARD_SETTINGS_EVENT = 'keyboard://settings';
export const KEYBOARD_INPUT_EVENT = 'keyboard://input';
export const KEYBOARD_PREVIEW_EVENT = 'keyboard://preview';
export const KEYBOARD_SCREENS_EVENT = 'keyboard://screens';
export const KEYBOARD_VOICE_EVENT = 'keyboard://voice';

export type VoiceState = 0 | 1 | 2 | 3 | 4;

export interface Voice {
  state: VoiceState;
  widgets: boolean;
}

export const MOUSE = {
  left: 0xf001,
  right: 0xf002,
  middle: 0xf003,
  x1: 0xf004,
  x2: 0xf005,
  wheelUp: 0xf006,
  wheelDown: 0xf007,
} as const;
