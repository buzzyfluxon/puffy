import { describe, expect, it } from 'vitest';
import { same } from './same';

describe('same', () => {
  it('does not mind the order of keys, but that of a list', () => {
    expect(same([{ kind: 'note', at: { x: 1, y: 2 } }], [{ at: { y: 2, x: 1 }, kind: 'note' }])).toBe(true);
    expect(same([1, 2], [2, 1])).toBe(false);
    expect(same({ a: 1 }, { a: 1, b: null })).toBe(false);
    expect(same(null, {})).toBe(false);
    expect(same('a', 'a')).toBe(true);
  });
});
