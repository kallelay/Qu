// Completion, hover text and argument hints for Qu, from the language server
// inside `qu` (the host app asks it), handed to Monaco in Monaco's shapes.

export type HelpKind = 'completion' | 'hover' | 'signature';

/** Asks for help at a place in a text; line and character count from 0. */
export type AskEditorHelp = (what: HelpKind, text: string, line: number, character: number) => Promise<any>;

/** A text longer than this is not sent on every key; the lines around the cursor are. */
export const WHOLE_TEXT = 400_000;
const LINES_AROUND = 1500;

/** The part of a text to send for a cursor on `line` (from 1), and how many lines were left out before it. */
export function partAround(model: { getValueLength(): number; getValue(): string; getLineCount(): number; getValueInRange(r: any): string; getLineMaxColumn(l: number): number }, line: number) {
  if (model.getValueLength() <= WHOLE_TEXT) return { text: model.getValue(), skipped: 0 };
  const from = Math.max(1, line - LINES_AROUND);
  const to = Math.min(model.getLineCount(), line + LINES_AROUND);
  const text = model.getValueInRange({ startLineNumber: from, startColumn: 1, endLineNumber: to, endColumn: model.getLineMaxColumn(to) });
  return { text, skipped: from - 1 };
}

const markdown = (d: any): { value: string } | undefined =>
  d == null ? undefined : { value: typeof d === 'string' ? d : String(d.value ?? '') };

/** The server's item kinds are numbered differently from Monaco's. */
export function toSuggestions(answer: any, kinds: Record<string, number>, range: any) {
  const items: any[] = Array.isArray(answer) ? answer : answer?.items ?? [];
  const kindOf: Record<number, number> = { 3: kinds.Function, 6: kinds.Variable, 14: kinds.Keyword, 21: kinds.Constant, 5: kinds.Field, 9: kinds.Module, 10: kinds.Property };
  return {
    suggestions: items.map((i) => ({
      label: i.label,
      kind: kindOf[i.kind] ?? kinds.Text,
      insertText: i.insertText ?? i.label,
      detail: i.detail,
      documentation: markdown(i.documentation),
      sortText: i.sortText,
      range,
    })),
    incomplete: !Array.isArray(answer) && answer?.isIncomplete === true,
  };
}

export function toHover(answer: any, skipped: number) {
  const value = markdown(answer?.contents)?.value;
  if (!value) return null;
  const r = answer.range;
  return {
    contents: [{ value }],
    ...(r
      ? {
          range: {
            startLineNumber: r.start.line + 1 + skipped,
            startColumn: r.start.character + 1,
            endLineNumber: r.end.line + 1 + skipped,
            endColumn: r.end.character + 1,
          },
        }
      : {}),
  };
}

export function toSignature(answer: any) {
  if (!answer?.signatures?.length) return null;
  return {
    value: {
      signatures: answer.signatures.map((s: any) => ({
        label: s.label,
        documentation: markdown(s.documentation),
        parameters: (s.parameters ?? []).map((p: any) => ({ label: p.label })),
      })),
      activeSignature: answer.activeSignature ?? 0,
      activeParameter: answer.activeParameter ?? 0,
    },
    dispose: () => {},
  };
}

/** Lines that can be folded: a line, and the deeper indented ones after it. */
export function foldableBlocks(lines: string[], tab = 4): Array<{ start: number; end: number }> {
  const out: Array<{ start: number; end: number }> = [];
  const open: Array<{ line: number; indent: number }> = [];
  let last = 0; // the last line with text, from 1
  const close = (indent: number) => {
    while (open.length > 0 && open[open.length - 1].indent >= indent) {
      const o = open.pop()!;
      if (last > o.line) out.push({ start: o.line, end: last });
    }
  };
  lines.forEach((l, i) => {
    if (l.trim() === '') return;
    let indent = 0;
    for (const c of l) {
      if (c === ' ') indent += 1;
      else if (c === '\t') indent += tab - (indent % tab);
      else break;
    }
    close(indent);
    open.push({ line: i + 1, indent });
    last = i + 1;
  });
  close(0);
  return out.sort((a, b) => a.start - b.start || b.end - a.end);
}

/** Whether something can be suggested at a place: not inside a word, and only closing signs after it. */
export function roomForSuggestion(line: string, column: number): boolean {
  return /^[\s)\]}"',;]*$/.test(line.slice(column - 1));
}

/** Registers the three kinds of help for one editor. `ask` gives the current asker, or none. */
export function registerEditorHelp(monaco: any, editor: any, ask: () => AskEditorHelp | undefined): Array<{ dispose(): void }> {
  // Monaco keeps providers per language, not per editor: each answers for its own.
  const mine = (model: any) => model === editor.getModel();
  const help = async (what: HelpKind, model: any, position: any, token: any) => {
    const asker = ask();
    if (!asker || !mine(model)) return null;
    const { text, skipped } = partAround(model, position.lineNumber);
    try {
      const answer = await asker(what, text, position.lineNumber - 1 - skipped, position.column - 1);
      return token?.isCancellationRequested ? null : { answer, skipped };
    } catch {
      return null; // Without help the editor still works.
    }
  };
  return [
    monaco.languages.registerCompletionItemProvider('qu', {
      triggerCharacters: ['.'],
      provideCompletionItems: async (model: any, position: any, _context: any, token: any) => {
        const got = await help('completion', model, position, token);
        if (!got) return { suggestions: [] };
        const word = model.getWordUntilPosition(position);
        const range = new monaco.Range(position.lineNumber, word.startColumn, position.lineNumber, word.endColumn);
        return toSuggestions(got.answer, monaco.languages.CompletionItemKind, range);
      },
    }),
    monaco.languages.registerHoverProvider('qu', {
      provideHover: async (model: any, position: any, token: any) => {
        const got = await help('hover', model, position, token);
        return got && toHover(got.answer, got.skipped);
      },
    }),
    monaco.languages.registerSignatureHelpProvider('qu', {
      signatureHelpTriggerCharacters: ['(', ','],
      signatureHelpRetriggerCharacters: [')', '='],
      provideSignatureHelp: async (model: any, position: any, token: any) => {
        const got = await help('signature', model, position, token);
        return got && toSignature(got.answer);
      },
    }),
  ];
}
