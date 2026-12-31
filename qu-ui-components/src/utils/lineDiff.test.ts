import { describe, expect, it } from 'vitest';
import { diffLines, foldSame } from './lineDiff';

const show = (a: string, b: string) => diffLines(a, b).map((l) => ({ same: ' ', removed: '-', added: '+' })[l.kind] + l.text);

describe('diffLines', () => {
  it('shows deleted lines without a new empty one', () => {
    expect(show('a\nb', '')).toEqual(['-a', '-b']);
    expect(show('', 'a')).toEqual(['+a']);
    expect(show('a\n', 'a')).toEqual([' a', '-']);
  });

  it('marks what went and what came', () => {
    expect(show('a\nb\nc', 'a\nx\nc')).toEqual([' a', '-b', '+x', ' c']);
    expect(show('a\nb', 'a\nb\nc')).toEqual([' a', ' b', '+c']);
    expect(show('a\na', 'a')).toEqual([' a', '-a']);
    expect(show('b\na\nc', 'a\nc\nd')).toEqual(['-b', ' a', ' c', '+d']);
    expect(show('a\r\nb', 'a\nb').every((l) => l[0] === ' ')).toBe(true);
  });

  it('gives back both texts, whatever they are', () => {
    let seed = 7;
    const r = (n: number) => (seed = (seed * 1103515245 + 12345) % 2147483648) % n;
    for (let t = 0; t < 300; t++) {
      const text = () => Array.from({ length: r(12) }, () => 'abc'[r(3)]).join('\n');
      const [a, b] = [text(), text()];
      const d = diffLines(a, b);
      expect(d.filter((l) => l.kind !== 'added').map((l) => l.text).join('\n')).toBe(a);
      expect(d.filter((l) => l.kind !== 'removed').map((l) => l.text).join('\n')).toBe(b);
    }
  });

  it('stays quick for long files', () => {
    const long = Array.from({ length: 30_000 }, (_, i) => `v${i} = ${i}`);
    const other = [...long];
    other[15_000] = 'v15000 = 1';
    const t = performance.now();
    expect(diffLines(long.join('\n'), other.join('\n')).filter((l) => l.kind !== 'same')).toHaveLength(2);
    expect(diffLines(long.join('\n'), long.map((l) => l + ' ').join('\n'))).toHaveLength(60_000);
    expect(performance.now() - t).toBeLessThan(2000);
  });
});

describe('foldSame', () => {
  it('keeps the surroundings of a change and counts the rest', () => {
    const a = Array.from({ length: 40 }, (_, i) => `l${i}`);
    const b = [...a];
    b[20] = 'new';
    const p = foldSame(diffLines(a.join('\n'), b.join('\n')));
    expect(p.map((x) => x.hidden)).toEqual([17, 0, 16]);
    expect(p[1].lines.map((l) => l.text)).toEqual(['l17', 'l18', 'l19', 'l20', 'new', 'l21', 'l22', 'l23']);
    expect(p.reduce((n, x) => n + x.lines.length, 0)).toBe(41);
    expect(foldSame(diffLines('a\nb\nc\nd\ne\nx', 'a\nb\nc\nd\ne\ny')).map((x) => x.hidden)).toEqual([0]);
  });
});
