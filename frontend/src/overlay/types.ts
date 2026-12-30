export type OverlayLayout = 'stacked' | 'linear' | 'double';
export type OverlayFontSize = 'small' | 'standard' | 'large';
export type OverlayFontColor = 'white' | 'accent' | 'green' | 'cyan' | 'yellow';

export interface OverlaySettings {
  enabled: boolean;
  metrics: string[];
  layout: OverlayLayout;
  x: number;
  y: number;
  opacity: number;
  fontSize: OverlayFontSize;
  fontColor: OverlayFontColor;
  hotkey: string;
  monitors: string[];
  followMouse: boolean;
  hideIdle: boolean;
}

export const IDLE_EVENT = 'overlay://idle';
export const SETTINGS_EVENT = 'overlay://settings';
