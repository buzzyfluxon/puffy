import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { SegmentedControl } from './SegmentedControl';

const options = [
  { value: 'a', label: 'A' },
  { value: 'b', label: 'B' },
  { value: 'c', label: 'C' },
];
const stops = () => screen.getAllByRole('radio').filter((radio) => radio.tabIndex === 0).map((radio) => radio.textContent);

describe('SegmentedControl', () => {
  it('has one Tab stop: the chosen option, or the first when none is chosen', () => {
    const { rerender } = render(<SegmentedControl label="Pick" options={options} value="b" onChange={vi.fn()} />);
    expect(stops()).toEqual(['B']);
    rerender(<SegmentedControl label="Pick" options={options} value={undefined} onChange={vi.fn()} />);
    expect(stops()).toEqual(['A']);
  });

  it('chooses with the arrow keys, from either end when none is chosen', () => {
    const onChange = vi.fn();
    const { rerender } = render(<SegmentedControl label="Pick" options={options} value={undefined} onChange={onChange} />);
    const group = screen.getByRole('radiogroup');
    fireEvent.keyDown(group, { key: 'ArrowRight' });
    fireEvent.keyDown(group, { key: 'ArrowLeft' });
    rerender(<SegmentedControl label="Pick" options={options} value="c" onChange={onChange} />);
    fireEvent.keyDown(group, { key: 'ArrowRight' });
    expect(onChange.mock.calls).toEqual([['a'], ['c'], ['a']]);
    expect(screen.getByRole('radio', { name: 'A' })).toHaveFocus();
  });
});
