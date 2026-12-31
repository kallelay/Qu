import { describe, expect, it } from 'vitest';
import { foldableBlocks, partAround, toHover, toSignature, roomForSuggestion, toSuggestions, WHOLE_TEXT } from './editorHelp';

const kinds = { Function: 1, Variable: 4, Keyword: 17, Constant: 14, Field: 3, Module: 8, Property: 9, Text: 18 };

describe('answers of the language server in the shapes of the editor', () => {
  it('completion', () => {
    const range = { startLineNumber: 1 };
    const got = toSuggestions(
      { isIncomplete: true, items: [{ label: 'linspace', kind: 3, detail: 'linspace(a, b, n)', documentation: { kind: 'markdown', value: 'Points.' }, sortText: '1linspace' }] },
      kinds,
      range
    );
    expect(got.incomplete).toBe(true);
    expect(got.suggestions).toEqual([
      { label: 'linspace', kind: 1, insertText: 'linspace', detail: 'linspace(a, b, n)', documentation: { value: 'Points.' }, sortText: '1linspace', range },
    ]);
    expect(toSuggestions(null, kinds, range).suggestions).toEqual([]);
  });

  it('hover counts lines from 1 and adds the lines left out', () => {
    const answer = { contents: { value: 'text' }, range: { start: { line: 4, character: 2 }, end: { line: 4, character: 6 } } };
    expect(toHover(answer, 10)).toEqual({
      contents: [{ value: 'text' }],
      range: { startLineNumber: 15, startColumn: 3, endLineNumber: 15, endColumn: 7 },
    });
    expect(toHover(null, 0)).toBeNull();
  });

  it('argument hints', () => {
    const got = toSignature({ signatures: [{ label: 'f(a, b)', parameters: [{ label: 'a' }, { label: 'b' }] }], activeSignature: 0, activeParameter: 1 });
    expect(got?.value.activeParameter).toBe(1);
    expect(got?.value.signatures[0].parameters).toEqual([{ label: 'a' }, { label: 'b' }]);
    expect(toSignature(null)).toBeNull();
  });
});

describe('the text that is sent', () => {
  const model = (lines: string[]) => ({
    getValueLength: () => lines.join('\n').length,
    getValue: () => lines.join('\n'),
    getLineCount: () => lines.length,
    getLineMaxColumn: (l: number) => lines[l - 1].length + 1,
    getValueInRange: (r: any) => lines.slice(r.startLineNumber - 1, r.endLineNumber).join('\n'),
  });
  it('is the whole text, or the lines around the cursor of a very long one', () => {
    expect(partAround(model(['a', 'b']), 2)).toEqual({ text: 'a\nb', skipped: 0 });
    const long = Array.from({ length: 20_000 }, (_, i) => `value_${i} = ${'1'.repeat(30)}`);
    const part = partAround(model(long), 10_000);
    expect(long.join('\n').length).toBeGreaterThan(WHOLE_TEXT);
    expect(part.skipped).toBe(8499);
    expect(part.text.split('\n')[10_000 - 1 - part.skipped]).toBe(long[9_999]);
  });
});

it('suggestions come at the end of what is written', () => {
  expect(roomForSuggestion('plot(x, )', 9)).toBe(true);
  expect(roomForSuggestion('y = ', 5)).toBe(true);
  expect(roomForSuggestion('y = sin(x)', 6)).toBe(false);
  expect(roomForSuggestion('y = a + b', 6)).toBe(false);
});

describe('foldable blocks', () => {
  it('fold nested blocks up to the line before their end', () => {
    const src = ['function f(x)', '  for k in 0 to 3', '    print k', '', '    print x', '  end', '  return x', 'end', 'y = 1'];
    expect(foldableBlocks(src)).toEqual([
      { start: 1, end: 7 },
      { start: 2, end: 5 },
    ]);
  });
  it('a flat script has none, and an open block reaches the last line', () => {
    expect(foldableBlocks(['a = 1', '', 'b = 2'])).toEqual([]);
    expect(foldableBlocks(['if a', '\tb = 1', ''])).toEqual([{ start: 1, end: 2 }]);
  });
});
