/** Whether two texts differ at most in how their lines end. */
export function sameText(a: string, b: string): boolean {
  // The plain comparison first: it is the usual case, on every key press.
  return a === b || a.replace(/\r\n?/g, '\n') === b.replace(/\r\n?/g, '\n');
}

/** `text` with one kind of line end, chosen as Monaco chooses it for a new
 *  model (the majority). Text that does not mix them is returned as it is. */
export function oneLineEnd(text: string): string {
  let crlf = 0, lf = 0, cr = 0;
  for (let i = text.search(/[\r\n]/); i >= 0 && i < text.length; i++) {
    const c = text.charCodeAt(i);
    if (c === 10) lf++;
    else if (c === 13) {
      if (text.charCodeAt(i + 1) === 10) { crlf++; i++; } else cr++;
    }
  }
  if (cr === 0 && (crlf === 0 || lf === 0)) return text;
  return text.replace(/\r\n?|\n/g, crlf + cr > (crlf + cr + lf) / 2 ? '\r\n' : '\n');
}
