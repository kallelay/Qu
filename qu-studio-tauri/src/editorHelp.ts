import { invoke } from '@tauri-apps/api/tauri';
import type { HelpKind, QuDiagnostic } from '@qu/ui-components';

/** Asks Qu's language server (`qu lsp`, kept running by the app). */
export function askQu(what: HelpKind | 'check', text: string, line: number, character: number, path?: string): Promise<any> {
  return invoke('editor_help', { question: { what, text, line, character, path } });
}

/**
 * The server's findings for the editor. A script may use what an earlier run
 * or the terminal left in the session, so those names are not reported.
 */
export function toDiagnostics(found: any, inSession: Set<string>): QuDiagnostic[] {
  return (Array.isArray(found) ? found : [])
    .filter((d) => !(d.code === 'unknown-name' && inSession.has(/^`([^`]+)`/.exec(d.message)?.[1] ?? '')))
    .map((d) => ({
      message: d.message,
      line: d.range.start.line + 1,
      column: d.range.start.character + 1,
      endColumn: d.range.end.line === d.range.start.line ? d.range.end.character + 1 : undefined,
      severity: d.severity === 2 ? ('warning' as const) : ('error' as const),
    }));
}
