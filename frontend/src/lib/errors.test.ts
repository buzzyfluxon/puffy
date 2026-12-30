import { describe, expect, it } from 'vitest';
import { messageOf, wasCancelled } from './errors';

class BridgeError extends Error {
  override name = 'BridgeError';
}

describe('messageOf', () => {
  it('shows the reason only', () => {
    expect(messageOf(new BridgeError('Access is denied.'))).toBe('Access is denied.');
    expect(messageOf('BridgeError: Error: Access is denied.')).toBe('Access is denied.');
  });

  it('keeps colons that belong to the message', () => {
    expect(messageOf(new Error('Could not open D:\\Games: in use'))).toBe('Could not open D:\\Games: in use');
  });

  it('never shows an empty message', () => {
    expect(messageOf(new Error(''))).toBe('Something went wrong.');
  });
});

describe('wasCancelled', () => {
  it('tells a stop from a failure', () => {
    expect(wasCancelled(new BridgeError('the operation was cancelled'))).toBe(true);
    expect(wasCancelled(new BridgeError('Access is denied.'))).toBe(false);
  });
});
