import { describe, expect, it, vi } from 'vitest';

vi.mock('@tauri-apps/api/tauri', () => ({ invoke: vi.fn() }));
import { toDiagnostics } from './editorHelp';

const finding = (message: string, code: string | undefined, severity: number) => ({
  message, code, severity, range: { start: { line: 2, character: 4 }, end: { line: 2, character: 8 } },
});

describe('problems from the language server', () => {
  it('count from 1 and keep their kind', () => {
    expect(toDiagnostics([finding('unknown function `sinn`', 'unknown-function', 2), finding('expected `)`', undefined, 1)], new Set())).toEqual([
      { message: 'unknown function `sinn`', line: 3, column: 5, endColumn: 9, severity: 'warning' },
      { message: 'expected `)`', line: 3, column: 5, endColumn: 9, severity: 'error' },
    ]);
  });
  it('a name that an earlier run left in the session is not a problem', () => {
    const found = [finding('`gain` is not defined', 'unknown-name', 2), finding('`gian` is not defined -- did you mean `gain`?', 'unknown-name', 2)];
    expect(toDiagnostics(found, new Set(['gain'])).map((d) => d.message)).toEqual(['`gian` is not defined -- did you mean `gain`?']);
  });
  it('no answer is no problem', () => expect(toDiagnostics(null, new Set())).toEqual([]));
});
