import { describe, it, expect } from 'vitest';
import { EXPORT_AS, WORD_HINT, exportFileName, loadFigureCall, isQufigPath, pngSize } from './figureExport';

describe('size of an exported PNG', () => {
  it('is three times the figure, and never more than a canvas can hold', () => {
    expect(pngSize(900, 600, 3)).toEqual({ width: 2700, height: 1800 });
    for (const [w, h] of [[9000, 6000], [40000, 100], [30, 90000]]) {
      const p = pngSize(w, h, 3);
      expect(Math.max(p.width, p.height)).toBeLessThanOrEqual(16384);
      expect(p.width * p.height).toBeLessThanOrEqual(200_000_000);
      if (Math.min(p.width, p.height) > 50) expect(p.width / p.height).toBeCloseTo(w / h, 1);
    }
  });
});

describe('export-as menu', () => {
  it('offers the formats a whole figure can be written in', () => {
    expect(EXPORT_AS.map((f) => f.id)).toEqual(['svg', 'png', 'html', 'tikz', 'pdf', 'qufig']);
    expect(EXPORT_AS.map((f) => f.label)).toEqual(['SVG', 'PNG', 'HTML page', 'LaTeX (TikZ)', 'PDF', 'Qu figure (.qufig)']);
  });

  it('does not offer Word', () => {
    const ids = EXPORT_AS.map((f) => f.id as string);
    expect(ids).not.toContain('docx');
    expect(ids).not.toContain('word');
  });

  it('points Word users at SVG or PDF', () => {
    expect(WORD_HINT).toMatch(/Word/);
    expect(WORD_HINT).toMatch(/SVG/);
    expect(WORD_HINT).toMatch(/PDF/);
  });

  it('names a lone figure plainly and several figures with sortable numbers', () => {
    expect(exportFileName('pdf', 0, 1)).toBe('figure.pdf');
    expect(exportFileName('tikz', 0, 12)).toBe('figure-01.tikz');
    expect(exportFileName('html', 11, 12)).toBe('figure-12.html');
  });
});

describe('editable figure file (.qufig)', () => {
  it('is offered last in Export as, with the .qufig extension', () => {
    const q = EXPORT_AS[EXPORT_AS.length - 1];
    expect(q.id).toBe('qufig');
    expect(q.ext).toBe('qufig');
    expect(exportFileName('qufig', 0, 1)).toBe('figure.qufig');
    expect(exportFileName('qufig', 1, 3)).toBe('figure-02.qufig');
  });

  it('builds the load_figure line that reopens a file', () => {
    expect(loadFigureCall('/home/a/waves.qufig')).toBe('load_figure("/home/a/waves.qufig")');
  });

  it('turns Windows backslashes into slashes, so no letter after one is read as an escape', () => {
    expect(loadFigureCall('C:\\Users\\new\\table.qufig')).toBe('load_figure("C:/Users/new/table.qufig")');
    expect(loadFigureCall('\\\\server\\share\\f.qufig')).toBe('load_figure("//server/share/f.qufig")');
  });

  it('escapes what would otherwise be read as Qu syntax inside a string', () => {
    // `{...}` is interpolation in a Qu string; `{{` is a literal brace.
    expect(loadFigureCall('/tmp/{x}/f.qufig')).toBe('load_figure("/tmp/{{x}}/f.qufig")');
    expect(loadFigureCall('/tmp/a"b.qufig')).toBe('load_figure("/tmp/a\\"b.qufig")');
  });

  it('refuses an empty path', () => {
    expect(() => loadFigureCall('  ')).toThrow();
  });

  it('recognises figure files by extension, in any case', () => {
    expect(isQufigPath('a/b.qufig')).toBe(true);
    expect(isQufigPath('B.QUFIG')).toBe(true);
    expect(isQufigPath('b.qufig.txt')).toBe(false);
    expect(isQufigPath('b.svg')).toBe(false);
  });
});
