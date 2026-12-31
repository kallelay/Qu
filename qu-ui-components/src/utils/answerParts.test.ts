import { describe, expect, it } from 'vitest';
import { answerParts, inline } from './answerParts';

describe('answerParts', () => {
  it('separates code from text', () => {
    expect(answerParts('Try this:\n```qu\nx = 1\n  y = 2\n```\nIt sets x.')).toEqual([
      { kind: 'text', text: 'Try this:' }, { kind: 'code', text: 'x = 1\n  y = 2' }, { kind: 'text', text: 'It sets x.' },
    ]);
    expect(answerParts('```\nx = 1')).toEqual([{ kind: 'code', text: 'x = 1' }]);
    expect(answerParts('plain')).toEqual([{ kind: 'text', text: 'plain' }]);
    expect(answerParts('')).toEqual([]);
  });
  it('finds code and bold in a line and leaves powers alone', () => {
    expect(inline('Use `fft(x)` **once**')).toEqual([
      { look: 'plain', text: 'Use ' }, { look: 'code', text: 'fft(x)' }, { look: 'plain', text: ' ' }, { look: 'bold', text: 'once' },
    ]);
    expect(inline('2**3 and 4**5')).toEqual([{ look: 'plain', text: '2**3 and 4**5' }]);
  });
});
