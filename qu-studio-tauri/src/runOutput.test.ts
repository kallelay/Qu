import { describe, expect, it } from 'vitest';
import {
  appendLines, countNewlines, droppedNotice, EMPTY_TERMINAL, exportRequest, nextFigures, NO_FIGURES, padToLine,
  printOnly, runOptions, shownFigures, splitOutput,
} from './runOutput';

describe('terminal lines', () => {
  it('keeps the newest 5000 of 7000 and says how many are gone', () => {
    const all = Array.from({ length: 7000 }, (_, i) => String(i + 1));
    let t = EMPTY_TERMINAL;
    for (let i = 0; i < all.length; i += 1000) t = appendLines(t, all.slice(i, i + 1000));
    expect(t.lines).toHaveLength(5000);
    expect(t.lines[0]).toBe('2001');
    expect(t.lines[4999]).toBe('7000');
    expect(droppedNotice(t.dropped)).toBe('… 2000 earlier lines are not shown');
  });

  it('keeps blank lines, also when a chunk ends in the middle of one', () => {
    const first = splitOutput('', 'a\n\nb');
    expect(first).toEqual({ lines: ['a', ''], rest: 'b' });
    const second = splitOutput(first.rest, 'c\r\n\nd\n');
    expect(second).toEqual({ lines: ['bc', '', 'd'], rest: '' });
    expect(countNewlines('a\n\nb')).toBe(2);
  });
});

describe('padToLine', () => {
  it('puts a cut piece of a file back on its line', () => {
    expect(padToLine('x = 1', 4).split('\n')).toEqual(['', '', '', 'x = 1']);
    expect(padToLine('x = 1', 1)).toBe('x = 1');
  });
});

describe('figures of a run', () => {
  const shown = { lost: [], live: ['old'] };

  it('a file run shows only its own figures', () => {
    expect(shownFigures(nextFigures(shown, { plots: ['new'] }, 'file', false))).toEqual(['new']);
    expect(shownFigures(nextFigures(shown, { plots: [] }, 'file', false))).toEqual([]);
    expect(runOptions('file', false).figures).toBe('clear');
  });

  it('with Keep the interpreter keeps the earlier ones and adds', () => {
    expect(runOptions('file', true).figures).toBe('new');
    expect(shownFigures(nextFigures(shown, { plots: ['old', 'new'] }, 'file', true))).toEqual(['old', 'new']);
  });

  it('a cell or a prompt line adds to what is there', () => {
    expect(runOptions('part', false)).toEqual({ figures: null, freshImports: false, echo: false });
    expect(runOptions('prompt', false)).toEqual({ figures: null, freshImports: false, echo: true });
  });

  it('kept figures outlive a stopped interpreter', () => {
    const stopped = nextFigures(shown, { plots: [], ended: true }, 'file', true);
    expect(shownFigures(stopped)).toEqual(['old']);
    const after = nextFigures(stopped, { plots: ['new'] }, 'file', true);
    expect(shownFigures(after)).toEqual(['old', 'new']);
    expect(after.live).toEqual(['new']);
    expect(shownFigures(nextFigures(after, { plots: ['only'] }, 'file', false))).toEqual(['only']);
    expect(nextFigures(NO_FIGURES, { plots: [], ended: true }, 'file', false)).toEqual(NO_FIGURES);
  });
});

describe('export', () => {
  const bySession = new Map([
    ['a.qu', { lost: ['x'], live: ['y', 'z'] }],
    ['b.qu', { lost: [], live: [] }],
    ['c.qu', { lost: ['x'], live: [] }],
  ]);

  it('asks the session of the figures on screen for exactly those it holds', () => {
    expect(exportRequest('a.qu', bySession)).toEqual({ session: 'a.qu', count: 2, lost: 1 });
    expect(exportRequest('b.qu', bySession)).toBe('nothing');
    expect(exportRequest('c.qu', bySession)).toBe('ended');
  });
});

describe('printing a report', () => {
  it('keeps its styles off the screen', () => {
    expect(printOnly('<style>body{max-width:960px}</style>')).toBe('<style media="print">body{max-width:960px}</style>');
    expect(printOnly('<style media="screen" id="a">p{}</style>')).toBe('<style media="print" id="a">p{}</style>');
  });
});
