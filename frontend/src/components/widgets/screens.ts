import type { WidgetOptions, WidgetScreen } from '../../types/widgets';

type ScreenOptions = Pick<WidgetOptions, 'allScreens' | 'screensOff'>;

export function withoutBar(options: ScreenOptions, screens: WidgetScreen[]): string[] {
  const off = screens.filter((screen, index) => (options.allScreens ? options.screensOff.includes(screen.key) : index > 0)).map((screen) => screen.key);
  return off.length === screens.length ? off.slice(1) : off;
}

export function toggleScreen(options: ScreenOptions, screens: WidgetScreen[], key: string): ScreenOptions {
  const off = withoutBar(options, screens);
  const next = off.includes(key) ? off.filter((item) => item !== key) : [...off, key];
  const elsewhere = options.screensOff.filter((item) => !screens.some((screen) => screen.key === item));
  return { allScreens: true, screensOff: next.length < screens.length ? [...next, ...elsewhere] : options.screensOff };
}
