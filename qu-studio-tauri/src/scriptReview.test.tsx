import React from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { ScriptReview, countFindings, headline, isChanged, placeOf, placeWas, rangeOf, type Finding, type ScriptReviewState } from './ScriptReview';

const finding = (part: Partial<Finding> = {}): Finding => ({ from: 2, to: 2, code: 'for k in 1 to 3', severity: 'error', why: '`x[3]` is out of range.', certain: false, fix: 'for k in 0 to 2', note: null, ...part });
const CODE = 'x = [1, 2, 3]\nfor k in 1 to 3\n    print(x[k])\nend\n';
const state = (part: Partial<ScriptReviewState> = {}): ScriptReviewState => ({
  id: 'a', file: 'm1', text: CODE, name: 'fit.qu', model: 'big', findings: [finding()], dropped: 0, soFar: 0, waiting: (s) => `Waiting for big, ${s} s.`, note: null, error: null, closed: {}, ...part,
});
const none = () => undefined;
const html = (part: Partial<ScriptReviewState> = {}, code = CODE) =>
  renderToStaticMarkup(<ScriptReview review={state(part)} code={code} onJump={none} onShow={none} onDismiss={none} onAgain={none} onClose={none} />);

describe('the review of a script', () => {
  it('finds the lines again after changes above them', () => {
    const now = (code: string, part: Partial<Finding> = {}, text = CODE) => placeOf(finding(part), text, code);
    expect(now(CODE)).toEqual({ from: 2, to: 2 });
    expect(now(`# one\n# two\n${CODE}`)).toEqual({ from: 4, to: 4 });
    expect(now(CODE.replace(/\n/g, '\r\n'))).toEqual({ from: 2, to: 2 });
    expect(now(CODE.replace('1 to 3', '0 to 2'))).toBeNull();
    expect(now(CODE, { code: 'for k in 1 to 3\n    print(x[k])', to: 3 })).toEqual({ from: 2, to: 3 });
    // The same line twice: a finding stays with its own, also when that one is corrected.
    const twice = `${CODE}y = 1\nfor k in 1 to 3\n    print(k)\nend\n`;
    expect(now(`# one\n${twice}`, { from: 6, to: 6 }, twice)).toEqual({ from: 7, to: 7 });
    expect(now(twice.replace('1 to 3', '0 to 2'), {}, twice)).toBeNull();
    expect(now(twice.replace('1 to 3', '0 to 2'), { from: 6, to: 6 }, twice)).toEqual({ from: 6, to: 6 });
    // A file in which everything has changed.
    const long = Array.from({ length: 3000 }, (_, i) => `a${i}`).join('\n');
    expect(now(`b\n${long.replace(/a(\d*[1-9])\b/g, 'c$1')}\nz`, { from: 1001, to: 1001 }, long)).toEqual({ from: 1002, to: 1002 });
  });

  it('is done with a line that is taken away, and leaves an equal one alone', () => {
    const text = 'a = 1\nx = 2\nx = x + 1\nx = x + 1\nprint(x)';
    const f = finding({ from: 4, to: 4, code: 'x = x + 1', fix: '' });
    const after = 'a = 1\nx = 2\nx = x + 1\nprint(x)';
    expect(rangeOf({ from: 4, to: 4 }, text, true)).toEqual({ startLineNumber: 4, startColumn: 1, endLineNumber: 5, endColumn: 1 });
    expect(rangeOf({ from: 5, to: 5 }, text, true)).toEqual({ startLineNumber: 4, startColumn: 10, endLineNumber: 5, endColumn: 9 });
    expect(rangeOf({ from: 4, to: 4 }, text, false)).toEqual({ startLineNumber: 4, startColumn: 1, endLineNumber: 4, endColumn: 10 });
    const r = { findings: [f], closed: { 0: 'changed' as const }, text };
    expect(headline(r, after)).toBe('All findings dealt with');
    expect(placeOf(f, text, after)).toBeNull();
    expect(headline(r, text)).toBe('1 finding');
  });

  it('shows place, kind, reason and the way to the change', () => {
    const h = html();
    expect(h).toContain('Line 2');
    expect(h).toContain('Mistake');
    expect(h).toContain('<code class="font-mono">x[3]</code> is out of range.');
    expect(h).toContain('Show change');
    expect(h).toContain('Findings of big are suggestions and can be wrong.');
    expect(html({ findings: [finding({ fix: null })] })).not.toContain('Show change');
  });

  it('says what is certain and what was left out', () => {
    const h = html({ findings: [finding({ certain: true, why: 'unknown function `rmss`' })], dropped: 2 });
    expect(h).toContain('found by Qu');
    expect(h).not.toContain('can be wrong');
    expect(h).toContain('2 more findings left out');
  });

  it('offers no change for lines that are gone', () => {
    const h = html({}, 'y = 1\n');
    expect(h).toContain('These lines have changed since the review.');
    expect(h).not.toContain('Show change');
  });

  it('counts what is left to do', () => {
    const after = CODE.replace('1 to 3', '0 to 2');
    expect(headline(state(), CODE)).toBe('1 finding');
    expect(headline(state({ closed: { 0: 'changed' } }), after)).toBe('All findings dealt with');
    expect(headline(state({ findings: [] }), CODE)).toBe('Nothing found');
    // Ctrl+Z: the old lines are back.
    expect(headline(state({ closed: { 0: 'changed' } }), CODE)).toBe('1 finding');
    expect(isChanged(finding({ fix: null }), 'changed', CODE, CODE)).toBe(true);
    // A change that keeps the line and adds one.
    const more = finding({ fix: 'for k in 1 to 3\n    # one more' });
    expect(isChanged(more, 'changed', CODE, CODE)).toBe(false);
    expect(isChanged(more, 'changed', CODE, CODE.replace('for k in 1 to 3', more.fix!))).toBe(true);
    expect(html({ findings: [] })).toContain('no proof that the script is right');
    expect(html({ closed: { 0: 'dismissed' } })).not.toContain('Line 2');
    expect(html({ closed: { 0: 'changed' } }, CODE.replace('1 to 3', '0 to 2'))).toContain('Changed');
  });

  it('names the line of a finished finding where it is now', () => {
    const text = 'a = 1\nb = 2\nb = 2\nc = 3\nprint(d)';
    const f = finding({ from: 5, to: 5, code: 'print(d)', fix: 'print(c)' });
    const code = 'a = 1\nb = 2\nc = 3\nprint(c)';
    expect(placeWas(f, text, code)).toBe(4);
    expect(html({ text, findings: [f], closed: { 0: 'changed' } }, code)).toContain('Line 4');
    expect(placeWas({ ...f, from: 1, to: 1 }, text, 'x = 1\nb = 2')).toBe(1);
  });

  it('says what happens while the model reads', () => {
    expect(html({ findings: null, soFar: 2 })).toContain('Waiting for big, 0 s. 2 findings so far.');
    expect(html({ findings: null })).toContain('Stop');
    expect(countFindings('<finding>a</finding>\n<finding>b')).toBe(1);
    expect(html({ findings: null, error: 'No answer.' })).toContain('role="alert"');
  });

  it('shows text of the model as text', () => {
    expect(html({ findings: [finding({ why: '<img src=x onerror=alert(1)> and `a' })] })).toContain('&lt;img src=x onerror=alert(1)&gt; and `a');
  });
});
