import { describe, expect, it } from 'vitest';
import { cleanCalendar, cleanGithub, cleanPath, ISLANDS, islandInfo, moveIsland, partsFor, toggleIsland } from './catalog';

describe('widget catalog', () => {
  it('adds and removes islands without touching the rest', () => {
    expect(toggleIsland(['status', 'pill'], 'cpu')).toEqual(['cpu', 'status', 'pill']);
    expect(toggleIsland(['cpu', 'status', 'pill'], 'cpu')).toEqual(['status', 'pill']);
  });

  it('moves islands and stops at the ends', () => {
    expect(moveIsland(['a', 'b', 'c'], 0, 1)).toEqual(['b', 'a', 'c']);
    expect(moveIsland(['a', 'b', 'c'], 2, -1)).toEqual(['a', 'c', 'b']);
    expect(moveIsland(['a', 'b'], 0, -1)).toEqual(['a', 'b']);
    expect(moveIsland(['a', 'b'], 1, 1)).toEqual(['a', 'b']);
  });

  it('keeps the desktop button in its corner while others move', () => {
    expect(moveIsland(['a', 'b', 'show-desktop'], 1, 1)).toEqual(['a', 'b', 'show-desktop']);
    expect(moveIsland(['a', 'b', 'show-desktop'], 0, 1)).toEqual(['b', 'a', 'show-desktop']);
    expect(moveIsland(['a', 'b', 'show-desktop'], 2, -1)).toEqual(['a', 'show-desktop', 'b']);
  });

  it('takes addresses and paths the way people paste them', () => {
    expect(cleanCalendar(' webcal://p1.icloud.com/x.ics ')).toBe('https://p1.icloud.com/x.ics');
    expect(cleanPath('"C:\\limits.json"')).toBe('C:\\limits.json');
    expect(cleanGithub('https://github.com/ada/')).toBe('ada');
    expect(cleanGithub('@ada')).toBe('ada');
    expect(cleanGithub('ada')).toBe('ada');
  });

  it('has the three fixed islands and copes with unknown ones', () => {
    expect(ISLANDS.filter((island) => island.fixed).map((island) => island.id)).toEqual(['status', 'pill', 'apps']);
    expect(islandInfo('moon').label).toBe('moon');
  });

  it('mentions battery and power saving on laptops only', () => {
    const quick = (battery: boolean) => partsFor(battery).find((part) => part.view === 'quick')?.what;
    expect(quick(true)).toMatch(/battery and power saving/);
    expect(quick(false)).not.toMatch(/battery|power/);
  });
});
