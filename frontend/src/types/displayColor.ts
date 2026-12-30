
export interface Grade {
  brightness: number;
  contrast: number;
  gamma: number;
  gammaRed: number;
  gammaGreen: number;
  gammaBlue: number;
  temperature: number;
  tint: number;
  shadows: number;
  midtones: number;
  highlights: number;
  blackLevel: number;
  vibrance: number | null;
  hue: number | null;
}

export interface DriverLevel {
  was: number;
  default: number;
  min: number;
  max: number;
}

export interface Monitor {
  key: string;
  number: number;
  name: string;
  adapter: string;
  primary: boolean;
  x: number;
  y: number;
  width: number;
  height: number;
  on: boolean;
  grade: Grade;
  advancedColor: boolean;
  vibrance: DriverLevel | null;
  hue: DriverLevel | null;
  driverNote: string | null;
  error: string | null;
}

export interface Preset {
  name: string;
  grade: Grade;
}

export interface DisplayColorState {
  monitors: Monitor[];
  presets: Preset[];
  confirm: { seconds: number; keys: string[] } | null;
}
