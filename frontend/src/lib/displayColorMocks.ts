import { NEUTRAL, ramp } from '../components/displaycolor/grade';
import type { DisplayColorState, Grade, Monitor, Preset } from '../types/displayColor';
import { mockEmit } from './events';

const monitor = (number: number, name: string, extra: Partial<Monitor>): Monitor => ({
  key: `DISPLAY#MOCK000${number}#1`, number, name, adapter: 'NVIDIA GeForce RTX 4070', primary: number === 1,
  x: (number - 1) * 1920, y: 0, width: 1920, height: 1080, on: false, grade: NEUTRAL, advancedColor: false,
  vibrance: { was: 50, default: 50, min: 0, max: 100 }, hue: { was: 0, default: 0, min: -180, max: 180 },
  driverNote: null, error: null, ...extra,
});

const monitors: Monitor[] = [
  monitor(1, 'EK220Q H3', {}),
  monitor(2, 'LM22-B201SW', { adapter: 'Intel UHD Graphics', vibrance: null, hue: null, driverNote: "Intel graphics don't let apps change these.", height: 1200, width: 1920, y: -60 }),
];
let presets: Preset[] = [{ name: 'My night', grade: { ...NEUTRAL, temperature: 65, brightness: 90 } }];
let waiting: { before: Map<string, { grade: Grade; on: boolean }>; until: number; timer: number } | null = null;

const state = (): DisplayColorState => ({
  monitors: monitors.map((m) => ({ ...m })),
  presets: [...presets],
  confirm: waiting ? { seconds: Math.max(0, Math.ceil((waiting.until - Date.now()) / 1000)), keys: [...waiting.before.keys()] } : null,
});

const far = (a: Grade, b: Grade) => ramp(a).some((channel, c) => channel.some((v, i) => Math.abs(v - ramp(b)[c]![i]!) > 0.22 * 65535));

function goBack() {
  if (!waiting) return;
  for (const [key, was] of waiting.before) Object.assign(monitors.find((m) => m.key === key)!, was);
  window.clearTimeout(waiting.timer);
  waiting = null;
}

export async function mockDisplayColor(command: string, args: Record<string, unknown> = {}): Promise<DisplayColorState | null> {
  const chosen = monitors.filter((m) => (args.keys as string[] | undefined)?.includes(m.key));
  switch (command) {
    case 'display_color_preview':
      return null;
    case 'display_color_commit': {
      const grade = args.grade as Grade;
      const before = waiting?.before ?? new Map(chosen.map((m) => [m.key, { grade: m.grade, on: m.on }]));
      const strong = chosen.some((m) => far((before.get(m.key)?.on ?? m.on) ? (before.get(m.key)?.grade ?? m.grade) : NEUTRAL, grade));
      if (waiting) window.clearTimeout(waiting.timer);
      chosen.forEach((m) => Object.assign(m, { grade, on: true }));
      waiting = strong
        ? { before, until: Date.now() + 12_000, timer: window.setTimeout(() => (goBack(), mockEmit('displayColor://changed', null)), 12_000) }
        : null;
      break;
    }
    case 'display_color_keep':
      if (waiting) window.clearTimeout(waiting.timer);
      waiting = null;
      break;
    case 'display_color_revert':
      goBack();
      break;
    case 'display_color_enable':
      goBack();
      chosen.forEach((m) => (m.on = Boolean(args.on)));
      break;
    case 'display_color_reset':
      goBack();
      chosen.forEach((m) => Object.assign(m, { on: false, grade: NEUTRAL }));
      break;
    case 'display_color_preset_save':
      presets = [...presets.filter((p) => p.name !== String(args.name).trim()), { name: String(args.name).trim(), grade: args.grade as Grade }];
      break;
    case 'display_color_preset_rename':
      if (presets.some((p) => p.name === args.to && args.from !== args.to)) throw new Error('There is a preset of that name already.');
      presets = presets.map((p) => (p.name === args.from ? { ...p, name: String(args.to) } : p));
      break;
    case 'display_color_preset_delete':
      presets = presets.filter((p) => p.name !== args.name);
      break;
  }
  return state();
}
