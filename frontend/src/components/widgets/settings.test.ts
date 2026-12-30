import { describe, expect, it } from 'vitest';
import { WIDGET_DEFAULTS } from '../../lib/widgetDefaults';
import type { WidgetOptions } from '../../types/widgets';
import { FOUND_SETTINGS, PERSONAL, SETTING_PAGES, settingsOf, toDefaults } from './settings';
import type { OptionKey } from './settings';

const all = SETTING_PAGES.flatMap(({ view }) => settingsOf(view));
const KEYS = Object.keys(WIDGET_DEFAULTS) as OptionKey[];

describe('the list of all widget options', () => {
  it('has every option exactly once', () => {
    const listed = all.flatMap(({ keys }) => keys);
    expect([...listed].sort()).toEqual([...KEYS].sort());
  });

  it('names each option of a page once, so that the search can point at it', () => {
    const names = FOUND_SETTINGS.map(({ view, title }) => `${view}/${title}`);
    expect(names.filter((name, index) => names.indexOf(name) !== index)).toEqual([]);
  });

  it('offers the value each choice starts with, and explains only values there are', () => {
    for (const { control, hints } of all) {
      if (control.kind === 'choice') {
        const values = control.choices.map(([value]) => value);
        expect(values, control.key).toContain(WIDGET_DEFAULTS[control.key]);
        if (hints) expect(Object.keys(hints).sort()).toEqual(values.map(String).sort());
      }
      if (control.kind === 'slider') {
        expect(WIDGET_DEFAULTS[control.key]).toBeGreaterThanOrEqual(control.min);
        expect(WIDGET_DEFAULTS[control.key]).toBeLessThanOrEqual(control.max);
      }
    }
  });

  it('makes an option usable with its one-click fix', () => {
    const off: WidgetOptions = { ...WIDGET_DEFAULTS, glass: 'solid', alertsInPill: false, hide: 'always', clipboardHistory: false };
    for (const { title, needs } of all) {
      if (needs?.fix) expect(needs.ok({ ...off, ...needs.fix.patch }), title).toBe(true);
    }
  });

  it('does not take cards for changed because the backend orders their keys otherwise', () => {
    const desktopItems = WIDGET_DEFAULTS.desktopItems.map((item) => Object.fromEntries(Object.entries(item).reverse()) as unknown as (typeof WIDGET_DEFAULTS.desktopItems)[number]);
    expect(toDefaults({ ...WIDGET_DEFAULTS, desktopItems }, WIDGET_DEFAULTS, KEYS)).toEqual({});
  });

  it('goes back to default without touching what belongs to the user', () => {
    const changed: WidgetOptions = { ...WIDGET_DEFAULTS, theme: 'dark', islands: ['pill', 'apps', 'status'], name: 'Ada', github: 'ada' };
    expect(toDefaults(changed, WIDGET_DEFAULTS, KEYS)).toEqual({ theme: 'auto', islands: WIDGET_DEFAULTS.islands });
    expect(toDefaults(WIDGET_DEFAULTS, WIDGET_DEFAULTS, KEYS)).toEqual({});
    expect(PERSONAL.every((key) => KEYS.includes(key))).toBe(true);
  });
});
