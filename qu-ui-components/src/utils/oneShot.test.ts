import { describe, expect, it } from 'vitest';
import { takeRequest } from './oneShot';

describe('takeRequest', () => {
  it('is carried out once, also by an editor that was made again', () => {
    const r = { text: 'b = 20', token: 1 };
    expect(takeRequest(r, 'a')).toBe(true);
    expect(takeRequest(r, 'a')).toBe(false);
    // the same text asked for again is a request of its own
    expect(takeRequest({ ...r }, 'a')).toBe(true);
    expect(takeRequest(null, 'a')).toBe(false);
    expect(takeRequest(undefined, 'a')).toBe(false);
  });
  it('never goes into another document, not even later', () => {
    const r = { token: 1, document: 'a' };
    expect(takeRequest(r, 'b')).toBe(false);
    expect(takeRequest(r, 'a')).toBe(false);
    expect(takeRequest({ token: 2, document: 'a' }, 'a')).toBe(true);
  });
});
