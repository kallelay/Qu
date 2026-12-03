/**
 * Pure helpers for the AI Provider Settings model list. The list shown in
 * the Model box's datalist is DETECTED from the provider (Rust command
 * `list_llm_models`, which uses the saved key); the built-in suggestions are
 * the offline fallback.
 */

export interface ModelOption {
  id: string;
  /** Short description shown next to the id (display name or built-in blurb). */
  label?: string;
}

export const BUILTIN_OPENAI_MODELS: ModelOption[] = [
  { id: 'gpt-6-luna', label: 'efficient, high-volume' },
  { id: 'gpt-6.2-sol', label: 'everyday work' },
  { id: 'gpt-6.2-astra', label: 'most capable' },
];

export const BUILTIN_ANTHROPIC_MODELS: ModelOption[] = [
  { id: 'claude-haiku-5-5', label: 'fast and cheap' },
  { id: 'claude-sonnet-5-5', label: 'balanced' },
  { id: 'claude-opus-5-5', label: 'strong' },
  { id: 'claude-fable-5-2', label: 'most capable' },
];

/** Shape returned by the Rust `list_llm_models` command. */
export interface DetectedModel {
  id: string;
  displayName?: string | null;
}

/**
 * Options for the datalist: detected models in the order given (newest
 * first), with the model currently in the box added at the end if the
 * provider's list does not contain it, so a model the user typed (or saved
 * earlier) is never hidden. An empty detected list yields the built-ins.
 */
export function buildModelOptions(
  detected: DetectedModel[] | null,
  builtin: ModelOption[],
  current: string,
): ModelOption[] {
  let opts: ModelOption[];
  if (detected && detected.length > 0) {
    const seen = new Set<string>();
    opts = [];
    for (const m of detected) {
      if (!m.id || seen.has(m.id)) continue;
      seen.add(m.id);
      opts.push({ id: m.id, label: m.displayName || undefined });
    }
  } else {
    opts = [...builtin];
  }
  const cur = current.trim();
  if (cur && !opts.some((o) => o.id === cur)) {
    opts.push({ id: cur, label: 'current' });
  }
  return opts;
}

export type ModelFetchState =
  | { status: 'idle' }
  | { status: 'loading' }
  | { status: 'ok'; count: number }
  | { status: 'failed'; detail: string };

/** Honest one-line status for the Refresh button. */
export function modelStatusText(s: ModelFetchState): string {
  switch (s.status) {
    case 'idle':
      return 'Showing built-in suggestions';
    case 'loading':
      return 'Fetching models...';
    case 'ok':
      return s.count === 1 ? '1 model found' : `${s.count} models found`;
    case 'failed':
      return "Couldn't reach the provider - showing built-in suggestions";
  }
}
