export type AnswerPart = { kind: 'text' | 'code'; text: string };

/** An answer split at its Markdown fences: running text and pieces of code. A
 *  fence that is not closed yet (the answer is still arriving) counts as code. */
export function answerParts(answer: string): AnswerPart[] {
  const parts: AnswerPart[] = [];
  let lines: string[] = [];
  let code = false;
  const put = () => {
    const text = code ? lines.join('\n') : lines.join('\n').trim();
    if (text) parts.push({ kind: code ? 'code' : 'text', text });
    lines = [];
  };
  for (const l of answer.split('\n')) {
    if (/^\s*```/.test(l)) { put(); code = !code; } else lines.push(l);
  }
  put();
  return parts;
}

export type Inline = { look: 'plain' | 'code' | 'bold'; text: string };

/** `code` and **bold** inside a line of text; everything else stays as written.
 *  `x**2` is a power, so bold needs a space (or the start) before it. */
export function inline(text: string): Inline[] {
  const out: Inline[] = [];
  const plain = (t: string) => {
    const last = out[out.length - 1];
    if (last?.look === 'plain') last.text += t;
    else if (t) out.push({ look: 'plain', text: t });
  };
  for (const t of text.split(/(`[^`\n]+`|(?:^|[\s(])\*\*[^\s*][^*\n]*\*\*(?![\w*]))/)) {
    const bold = /^([\s(]?)\*\*([^\s*][^*\n]*)\*\*$/.exec(t);
    if (/^`[^`]+`$/.test(t)) out.push({ look: 'code', text: t.slice(1, -1) });
    else if (bold) { plain(bold[1]); out.push({ look: 'bold', text: bold[2] }); } else plain(t);
  }
  return out;
}
