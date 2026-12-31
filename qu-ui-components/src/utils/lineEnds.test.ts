import { describe, expect, it } from 'vitest';
import { oneLineEnd, sameText } from './lineEnds';

describe('line ends', () => {
  it('compares texts whatever their line ends', () => {
    expect(sameText('a\r\nb\rc\n', 'a\nb\nc\n')).toBe(true);
    expect(sameText('a\nb', 'a\n\nb')).toBe(false);
  });
  it('gives mixed text the kind most lines have, as the editor does', () => {
    expect(oneLineEnd('a\r\nb\r\nc\nd')).toBe('a\r\nb\r\nc\r\nd');
    expect(oneLineEnd('a\nb\nc\r\nd')).toBe('a\nb\nc\nd');
    // A tie goes to the plain line feed.
    expect(oneLineEnd('a\r\nb\nc')).toBe('a\nb\nc');
    expect(oneLineEnd('a\rb')).toBe('a\r\nb');
  });
  it('leaves text with one kind alone', () => {
    for (const t of ['', 'a', 'a\nb\n', 'a\r\nb\r\n']) expect(oneLineEnd(t)).toBe(t);
  });
});
