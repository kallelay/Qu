export interface DiffLine {
  kind: 'same' | 'removed' | 'added';
  text: string;
}

/** Above this many cells the comparison table would take seconds and hundreds
 *  of megabytes; the changed block is then shown as one replacement. */
const MOST_CELLS = 4_000_000;

/** Line by line comparison (longest common subsequence). Equal lines at the
 *  start and the end are set aside first, so a small change in a long file
 *  costs nothing. */
export function diffLines(before: string, after: string): DiffLine[] {
  // Empty text has no lines: what is deleted is not replaced by an empty one.
  const lines = (text: string) => (text ? text.split(/\r\n|\r|\n/) : []);
  const [a, b] = [lines(before), lines(after)];
  let s = 0;
  while (s < a.length && s < b.length && a[s] === b[s]) s++;
  let e = 0;
  while (e < a.length - s && e < b.length - s && a[a.length - 1 - e] === b[b.length - 1 - e]) e++;
  const line = (kind: DiffLine['kind']) => (text: string): DiffLine => ({ kind, text });
  return [
    ...a.slice(0, s).map(line('same')),
    ...middle(a.slice(s, a.length - e), b.slice(s, b.length - e)),
    ...a.slice(a.length - e).map(line('same')),
  ];
}

function middle(a: string[], b: string[]): DiffLine[] {
  const n = a.length;
  const m = b.length;
  const out: DiffLine[] = [];
  let i = 0;
  let j = 0;
  if (n * m <= MOST_CELLS) {
    // dp[i][j]: length of the longest common subsequence of a[i..] and b[j..]
    const dp = Array.from({ length: n + 1 }, () => new Uint32Array(m + 1));
    for (let p = n - 1; p >= 0; p--) {
      for (let q = m - 1; q >= 0; q--) {
        dp[p][q] = a[p] === b[q] ? dp[p + 1][q + 1] + 1 : Math.max(dp[p + 1][q], dp[p][q + 1]);
      }
    }
    while (i < n && j < m) {
      if (a[i] === b[j]) { out.push({ kind: 'same', text: a[i++] }); j++; }
      else if (dp[i + 1][j] >= dp[i][j + 1]) out.push({ kind: 'removed', text: a[i++] });
      else out.push({ kind: 'added', text: b[j++] });
    }
  }
  while (i < n) out.push({ kind: 'removed', text: a[i++] });
  while (j < m) out.push({ kind: 'added', text: b[j++] });
  return out;
}

export interface DiffPart {
  /** How many equal lines are folded away here; 0 for lines that are shown. */
  hidden: number;
  lines: DiffLine[];
}

/** The changes with a few equal lines around them; longer equal stretches become a count. */
export function foldSame(lines: DiffLine[], around = 3): DiffPart[] {
  const near = new Uint8Array(lines.length);
  lines.forEach((l, i) => {
    if (l.kind === 'same') return;
    for (let k = Math.max(0, i - around); k <= Math.min(lines.length - 1, i + around); k++) near[k] = 1;
  });
  const parts: DiffPart[] = [];
  for (let i = 0; i < lines.length;) {
    let k = i;
    while (k < lines.length && near[k] === near[i]) k++;
    const run = lines.slice(i, k);
    const last = parts[parts.length - 1];
    // Folding one or two lines would not save any room.
    if (!near[i] && run.length > 2) parts.push({ hidden: run.length, lines: run });
    else if (last && last.hidden === 0) last.lines.push(...run);
    else parts.push({ hidden: 0, lines: run });
    i = k;
  }
  return parts;
}
