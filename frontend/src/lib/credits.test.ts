import { describe, expect, it } from 'vitest';
import notices from '../../../THIRD_PARTY_NOTICES.md?raw';
import readme from '../../../README.md?raw';
import { CREDITS } from './credits';

describe('credits', () => {
  it('thanks fursonek for Smooth', () => {
    const smooth = CREDITS.find((credit) => credit.url === 'https://github.com/fursonek/smooth');
    expect(smooth?.by).toBe('fursonek');
    expect(smooth?.note).toMatch(/thank you/i);
  });

  it.each(CREDITS)('$project is credited in the README and the notices too', ({ url, by, license }) => {
    expect(readme).toContain(url);
    expect(readme).toContain(by);
    if (license) expect(notices).toContain(url);
  });
});
