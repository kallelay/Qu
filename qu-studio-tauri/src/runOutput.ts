/** What a run adds to the window: terminal lines and figures. Pure, so that
 *  what is shown (and what is left out) can be tested without the app. */

export const MAX_TERMINAL_LINES = 5000;

export interface TerminalState {
  lines: string[];
  /** How many older lines were removed to keep the terminal usable. */
  dropped: number;
}

export const EMPTY_TERMINAL: TerminalState = { lines: [], dropped: 0 };

/** Adds `more` and keeps the newest `max` lines, counting what goes. */
export function appendLines(state: TerminalState, more: string[], max = MAX_TERMINAL_LINES): TerminalState {
  const all = state.lines.concat(more);
  const over = Math.max(0, all.length - max);
  return { lines: over ? all.slice(over) : all, dropped: state.dropped + over };
}

export const droppedNotice = (dropped: number): string =>
  `… ${dropped} earlier line${dropped === 1 ? ' is' : 's are'} not shown`;

/** Cuts a stream of output into lines. Empty lines are output too; only the
 *  piece after the last newline is held back, for the next chunk. */
export function splitOutput(buffer: string, chunk: string): { lines: string[]; rest: string } {
  const parts = (buffer + chunk).split('\n');
  const rest = parts.pop() ?? '';
  return { lines: parts.map((l) => (l.endsWith('\r') ? l.slice(0, -1) : l)), rest };
}

export const countNewlines = (text: string): number => {
  let n = 0;
  for (let i = text.indexOf('\n'); i !== -1; i = text.indexOf('\n', i + 1)) n += 1;
  return n;
};

/** Puts `code`, cut from line `startLine` of a file, back on that line, so an
 *  error names the line the user sees. */
export const padToLine = (code: string, startLine: number): string =>
  '\n'.repeat(Math.max(0, startLine - 1)) + code;

export interface SessionFigures {
  /** Figures kept on screen whose interpreter has ended: they can still be
   *  saved as pictures, but not exported by the engine. */
  lost: string[];
  /** The figures the session's interpreter holds now. */
  live: string[];
}

export const NO_FIGURES: SessionFigures = { lost: [], live: [] };

/** `file` is a run of a whole script; a cell, a selection or a prompt line is
 *  `part`. */
export type RunKind = 'file' | 'part' | 'prompt';

export function nextFigures(
  previous: SessionFigures,
  run: { plots: string[]; ended?: boolean },
  kind: RunKind,
  keep: boolean,
): SessionFigures {
  const fresh = kind === 'file' && !keep;
  const lost = fresh ? [] : previous.lost;
  // An ended interpreter answers with no figures. That must not take away
  // those the user is looking at.
  if (run.ended) return { lost: fresh ? [] : lost.concat(previous.live), live: [] };
  return { lost, live: run.plots };
}

export const shownFigures = (f: SessionFigures): string[] => f.lost.concat(f.live);

/** What a run asks of the interpreter besides running the code. */
export function runOptions(kind: RunKind, keep: boolean) {
  return {
    figures: kind === 'file' ? (keep ? 'new' : 'clear') : null,
    freshImports: kind === 'file',
    echo: kind === 'prompt',
  };
}

/** What Export asks the interpreter, for the session whose figures are on
 *  screen (not whichever tab is in front), or why it cannot. */
export function exportRequest(
  shownSession: string,
  bySession: Map<string, SessionFigures>,
): { session: string; count: number; lost: number } | 'nothing' | 'ended' {
  const figures = bySession.get(shownSession) ?? NO_FIGURES;
  if (!shownFigures(figures).length) return 'nothing';
  if (!figures.live.length) return 'ended';
  return { session: shownSession, count: figures.live.length, lost: figures.lost.length };
}

/** A report's `<style>` element, limited to the printer. It goes into this
 *  page for printing and stays there, so without this its `body` rules would
 *  lay out the whole app on screen. */
export const printOnly = (style: string): string =>
  style.replace(/^<style\b([^>]*)>/i, (_, attrs: string) =>
    `<style media="print"${attrs.replace(/\smedia\s*=\s*("[^"]*"|'[^']*'|[^\s>]+)/i, '')}>`);
