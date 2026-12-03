import { describe, it, expect } from 'vitest';
import { EXPORT_AS, WORD_HINT, exportFileName, loadFigureCall, isQufigPath } from './figureExport';

describe('export-as menu', () => {
  it('offers exactly the formats the engine writes for a whole figure', () => {
    expect(EXPORT_AS.map((f) => f.id)).toEqual(['svg', 'html', 'tikz', 'pdf', 'qufig']);
    expect(EXPORT_AS.map((f) => f.label)).toEqual(['SVG', 'HTML page', 'LaTeX (TikZ)', 'PDF', 'Qu figure (.qufig)']);
  });

  it('does not offer PNG or Word', () => {
    const ids = EXPORT_AS.map((f) => f.id as string);
    expect(ids).not.toContain('png');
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
