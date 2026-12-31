import { describe, expect, it } from 'vitest';
import { endedEarly } from './Mascot';

describe('an answer that did not come to its end', () => {
  it('keeps what has arrived and says why there is no more', () => {
    expect(endedEarly('Use fft(x)', new Error('The connection broke off.'), false)).toEqual({ role: 'assistant', text: 'Use fft(x)', note: 'The connection broke off.' });
    expect(endedEarly('Use fft(x)', new Error('Stopped.'), true).note).toBe('Stopped before the end.');
    expect(endedEarly('', 'no net', false)).toEqual({ role: 'error', text: 'no net' });
  });
});
