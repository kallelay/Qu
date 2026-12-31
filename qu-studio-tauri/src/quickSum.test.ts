import { expect, it } from 'vitest';
import { maySum, maySumInPalette } from './quickSum';

it('asks for one line at a time, and in the palette only for something with a digit', () => {
  expect(maySum('0.93*43')).toBe(true);
  expect(maySum('x*y')).toBe(true);
  expect(maySum('  ')).toBe(false);
  expect(maySum('for k in 1 to 3\n  k')).toBe(false);
  expect(maySum('1+'.repeat(200))).toBe(false);
  expect(maySumInPalette('open')).toBe(false);
  expect(maySumInPalette('2 V / 3 mA')).toBe(true);
});
