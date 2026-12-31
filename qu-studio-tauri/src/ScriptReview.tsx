// "Review this file": a list beside the script. A finding leads to its lines,
// a change opens in the review window, and nothing changes without Apply.
import React from 'react';
import { Check, Loader, X } from 'lucide-react';
// Deep import: the package index pulls in Monaco, which needs a browser window.
import { useSeconds } from '../../qu-ui-components/src/utils/useSeconds';

export interface Finding {
  /** Lines at the time of the review, counted from 1, and their text. */
  from: number;
  to: number;
  code: string;
  severity: 'error' | 'warning' | 'hint';
  why: string;
  /** Found by Qu, not by the model. */
  certain: boolean;
  fix: string | null;
  note: string | null;
}
export interface ReviewAnswer { findings: Finding[]; dropped: number }

export interface ScriptReviewState {
  id: string;
  /** The document (its model) that was reviewed. */
  file: string;
  /** Its text at that time. */
  text: string;
  name: string;
  model: string;
  /** `null` while the model is at work. */
  findings: Finding[] | null;
  dropped: number;
  /** How many findings have arrived so far. */
  soFar: number;
  waiting: (seconds: number) => string;
  note: string | null;
  error: string | null;
  /** Findings that the user has dealt with, by their place in the list. */
  closed: { [index: number]: 'changed' | 'dismissed' };
}

const linesOf = (text: string) => text.split(/\r\n|\r|\n/);

let last: { text: string; code: string; at: (number | null)[] } | null = null;

/** Where each line of the reviewed text is now, counted from 1; `null`: it has
 *  changed or is gone. */
function linesNow(text: string, code: string): (number | null)[] {
  if (last?.text === text && last.code === code) return last.at;
  const [x, y] = [linesOf(text), linesOf(code)];
  const at: (number | null)[] = x.map(() => null);
  let from = 0;
  while (from < x.length && from < y.length && x[from] === y[from]) { at[from] = from + 1; from++; }
  let [endX, endY] = [x.length, y.length];
  while (endX > from && endY > from && x[endX - 1] === y[endY - 1]) { endX--; endY--; at[endX] = endY + 1; }
  const [n, m] = [endX - from, endY - from];
  if (n * m <= 4_000_000) {
    // The longest row of lines that both have.
    const best = Array.from({ length: n + 1 }, () => new Uint32Array(m + 1));
    for (let i = n - 1; i >= 0; i--) for (let j = m - 1; j >= 0; j--) best[i][j] = x[from + i] === y[from + j] ? best[i + 1][j + 1] + 1 : Math.max(best[i + 1][j], best[i][j + 1]);
    for (let i = 0, j = 0; i < n && j < m;) {
      if (x[from + i] === y[from + j]) { at[from + i] = from + j + 1; i++; j++; }
      else if (best[i + 1][j] >= best[i][j + 1]) i++;
      else j++;
    }
  } else {
    // Too much has changed for that: the lines that stand in both only once.
    const once = (lines: string[], end: number) => {
      const places = new Map<string, number>();
      for (let i = from; i < end; i++) places.set(lines[i], places.has(lines[i]) ? -1 : i);
      return places;
    };
    const now = once(y, endY);
    for (const [line, i] of once(x, endX)) if (i >= 0 && (now.get(line) ?? -1) >= 0) at[i] = now.get(line)! + 1;
  }
  last = { text, code, at };
  return at;
}

/** Where the lines of a finding are now, after changes elsewhere in the file.
 *  `null`: they themselves have changed. */
export function placeOf(f: Finding, text: string, code: string): { from: number; to: number } | null {
  const at = linesNow(text, code);
  const from = at[f.from - 1];
  if (!from) return null;
  for (let i = f.from; i <= f.to; i++) if (at[i - 1] !== from + i - f.from) return null;
  return { from, to: from + f.to - f.from };
}

/** The line where a finding that has been dealt with was: below the nearest
 *  line above it that is still there. */
export function placeWas(f: Finding, text: string, code: string): number {
  const at = linesNow(text, code);
  for (let i = f.from - 1; i > 0; i--) if (at[i - 1]) return at[i - 1]! + 1;
  return 1;
}

/** How often a piece of whole lines stands in the text. */
function copies(piece: string, text: string): number {
  const [own, lines] = [linesOf(piece), linesOf(text)];
  return lines.filter((_, at) => own.every((l, i) => lines[at + i] === l)).length;
}

/** Whether the change of a finding is in the file: there is one copy less of the
 *  old lines, or one more of the new. After Ctrl+Z the finding is open again. */
export const isChanged = (f: Finding, closed: 'changed' | 'dismissed' | undefined, text: string, code: string): boolean =>
  closed === 'changed' && (f.fix === null || copies(f.code, code) < copies(f.code, text) || (f.fix !== '' && copies(f.fix, code) > copies(f.fix, text)));

/** What a change takes the place of. Without a new text the lines go with their line break. */
export function rangeOf(at: { from: number; to: number }, code: string, gone: boolean) {
  const lines = linesOf(code);
  const range = { startLineNumber: at.from, startColumn: 1, endLineNumber: at.to, endColumn: lines[at.to - 1].length + 1 };
  if (!gone) return range;
  if (at.to < lines.length) return { ...range, endLineNumber: at.to + 1, endColumn: 1 };
  return at.from > 1 ? { ...range, startLineNumber: at.from - 1, startColumn: lines[at.from - 2].length + 1 } : range;
}

export const countFindings = (soFar: string): number => soFar.split('</finding>').length - 1;

const many = (n: number, what: string) => `${n} ${what}${n === 1 ? '' : 's'}`;

/** The line above the list. */
export function headline(r: Pick<ScriptReviewState, 'findings' | 'closed' | 'text'>, code: string): string {
  if (!r.findings) return '';
  if (!r.findings.length) return 'Nothing found';
  const left = r.findings.filter((f, i) => r.closed[i] !== 'dismissed' && !isChanged(f, r.closed[i], r.text, code)).length;
  return left ? many(left, 'finding') : 'All findings dealt with';
}

const COLOUR = { error: 'var(--qu-danger)', warning: 'var(--qu-warning)', hint: 'var(--qu-muted)' } as const;
const WORD = { error: 'Mistake', warning: 'Risk', hint: 'Hint' } as const;

/** Names in backticks as code. The text is the model's: it stays text. */
const Said: React.FC<{ text: string }> = ({ text }) => (
  <>{text.split('`').map((part, i, all) => (i % 2 === 1 && i < all.length - 1 ? <code key={i} className="font-mono">{part}</code> : <React.Fragment key={i}>{i % 2 === 1 ? `\`${part}` : part}</React.Fragment>))}</>
);

export const ScriptReview: React.FC<{
  review: ScriptReviewState;
  code: string;
  onJump: (line: number) => void;
  onShow: (index: number) => void;
  onDismiss: (index: number) => void;
  onAgain: () => void;
  /** Also ends a review that is still running. */
  onClose: () => void;
}> = ({ review, code, onJump, onShow, onDismiss, onAgain, onClose }) => {
  const { findings, error, closed } = review;
  const working = !findings && !error;
  const seconds = useSeconds(working);
  const open = (findings ?? []).map((f, index) => ({ f, index })).filter(({ index }) => closed[index] !== 'dismissed');
  const byModel = open.some(({ f }) => !f.certain);
  return (
    <section aria-label={`Review of ${review.name}`} className="border-t flex flex-col flex-shrink-0" style={{ borderColor: 'var(--qu-border)', background: 'var(--qu-shell-panel)', maxHeight: '45%' }}>
      <header className="flex items-center gap-3 px-4 py-2 flex-shrink-0">
        <span className="text-xs font-semibold truncate">Review of {review.name}</span>
        <span role="status" className="text-xs flex items-center gap-2 flex-1 min-w-0" style={{ color: 'var(--qu-muted)' }}>
          {working && <Loader size={12} className="animate-spin flex-shrink-0" />}
          <span className="truncate">{working ? `${review.waiting(seconds)}${review.soFar ? ` ${many(review.soFar, 'finding')} so far.` : ''}` : headline(review, code)}</span>
        </span>
        {working
          ? <button type="button" className="qu-bar-button" onClick={onClose}>Stop</button>
          : <button type="button" className="qu-bar-button" onClick={onAgain}>Review again</button>}
        <button type="button" className="qu-bar-icon" aria-label="Close the review" onClick={onClose}><X size={14} /></button>
      </header>
      {error && <p role="alert" className="text-xs px-4 pb-3 whitespace-pre-wrap break-words" style={{ color: 'var(--qu-danger)' }}>{error}</p>}
      {findings && (
        <div className="overflow-auto px-4 pb-3">
          {review.note && <p className="text-xs pb-2" style={{ color: 'var(--qu-warning)' }}>{review.note}</p>}
          {!findings.length && <p className="text-xs" style={{ color: 'var(--qu-muted)' }}>{review.model} found nothing. That is no proof that the script is right.</p>}
          <ol className="list-none m-0 p-0">
            {open.map(({ f, index }) => {
              const at = placeOf(f, review.text, code);
              const done = isChanged(f, closed[index], review.text, code);
              return (
                <li key={index} className="flex items-start gap-3 py-2 border-t text-xs" style={{ borderColor: 'var(--qu-border)', opacity: done ? 0.55 : 1 }}>
                  <button type="button" className="underline whitespace-nowrap font-mono leading-5" disabled={!at} onClick={() => at && onJump(at.from)} title={at ? 'Show these lines' : undefined}>
                    {at ? (at.from === at.to ? `Line ${at.from}` : `Lines ${at.from}-${at.to}`) : `Line ${done ? placeWas(f, review.text, code) : f.from}`}
                  </button>
                  <span className="whitespace-nowrap font-medium leading-5" style={{ color: COLOUR[f.severity] }}>{WORD[f.severity]}</span>
                  <span className="flex-1 min-w-0 break-words leading-5">
                    <Said text={f.why} />
                    {f.certain && <span style={{ color: 'var(--qu-muted)' }}> (found by Qu)</span>}
                    {f.note && <span className="block" style={{ color: 'var(--qu-muted)' }}><Said text={f.note} /></span>}
                    {!at && !done && <span className="block" style={{ color: 'var(--qu-muted)' }}>These lines have changed since the review.</span>}
                  </span>
                  {done
                    ? <span className="flex items-center gap-1 whitespace-nowrap" style={{ color: 'var(--qu-ok)' }}><Check size={12} /> Changed</span>
                    : (
                      <>
                        {f.fix !== null && at && <button type="button" className="qu-bar-button whitespace-nowrap" onClick={() => onShow(index)}>Show change</button>}
                        <button type="button" className="qu-bar-icon" aria-label={`Dismiss the finding in line ${at?.from ?? f.from}`} onClick={() => onDismiss(index)}><X size={12} /></button>
                      </>
                    )}
                </li>
              );
            })}
          </ol>
          {(byModel || review.dropped > 0) && (
            <p className="text-xs pt-2 border-t" style={{ color: 'var(--qu-muted)', borderColor: 'var(--qu-border)' }}>
              {byModel && `Findings of ${review.model} are suggestions and can be wrong. `}
              {review.dropped > 0 && `${many(review.dropped, 'more finding')} left out: ${review.dropped === 1 ? 'it quotes' : 'they quote'} lines that are not in the file, or Qu knows better.`}
            </p>
          )}
        </div>
      )}
    </section>
  );
};
