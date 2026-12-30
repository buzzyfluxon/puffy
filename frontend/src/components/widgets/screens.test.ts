import { describe, expect, it } from 'vitest';
import type { WidgetScreen } from '../../types/widgets';
import { toggleScreen, withoutBar } from './screens';

const screen = (key: string, primary = false): WidgetScreen => ({ key, number: 1, name: key, primary, x: 0, y: 0, width: 1920, height: 1080, taskbar: true });
const both = [screen('A', true), screen('B')];

describe('which screens have the bar', () => {
  it('switches one screen and keeps the choice for those that are not connected', () => {
    const first = toggleScreen({ allScreens: true, screensOff: ['Z'] }, both, 'B');
    expect(first).toEqual({ allScreens: true, screensOff: ['B', 'Z'] });
    expect(withoutBar(first, both)).toEqual(['B']);
    expect(toggleScreen(first, both, 'B').screensOff).toEqual(['Z']);
  });

  it('never leaves all of them without it', () => {
    expect(toggleScreen({ allScreens: true, screensOff: ['B'] }, both, 'A').screensOff).toEqual(['B']);
    expect(withoutBar({ allScreens: true, screensOff: ['A', 'B'] }, both)).toEqual(['B']);
  });

  it('understands the older setting for the main screen only', () => {
    expect(withoutBar({ allScreens: false, screensOff: [] }, both)).toEqual(['B']);
    expect(toggleScreen({ allScreens: false, screensOff: [] }, both, 'B')).toEqual({ allScreens: true, screensOff: [] });
  });
});
