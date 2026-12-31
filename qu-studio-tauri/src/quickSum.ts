// Quick sums: `0.93*43` has its answer while it is being typed, in the
// terminal's prompt and in the command palette. The interpreter works them out
// (`quick` in qu-interp), with the variables of the session and without
// leaving a trace in it.
import { useEffect, useState } from 'react';

export interface Quick {
  /** As Qu prints it. */
  text: string;
  /** The same with all its digits. */
  copy: string;
}

/** One line that could be a sum; the interpreter decides. */
export const maySum = (text: string): boolean => text.trim() !== '' && text.length <= 300 && !text.includes('\n');
/** In the palette words are searched for, so only something with a digit counts. */
export const maySumInPalette = (text: string): boolean => maySum(text) && /\d/.test(text);

/** The answer to `text`, never that of an earlier text. */
export function useQuickSum(text: string, ask: (code: string) => Promise<Quick | null>): Quick | null {
  const [got, setGot] = useState<{ text: string; quick: Quick | null } | null>(null);
  useEffect(() => {
    if (!maySum(text)) return;
    let wanted = true;
    // While a script runs there is no answer, and nothing to report.
    ask(text).then((quick) => { if (wanted) setGot({ text, quick }); }, () => undefined);
    return () => { wanted = false; };
  }, [text, ask]);
  return got?.text === text ? got.quick : null;
}
