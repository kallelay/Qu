// The optional, off-by-default AI assistant: the master switch's state, the
// pieces of UI that only exist while it is on, and the guard that throws away
// a reply that arrives after the user turned it off.
//
// Nothing here talks to a model. The Rust side (`llm_bridge.rs`) refuses every
// AI command while `ai.enabled` is false; this file makes the UI match, so an
// off assistant shows no AI controls at all.
import React, { useSyncExternalStore } from 'react';
import { Sparkles, Wand2, X } from 'lucide-react';
// Deep import: the package index pulls in Monaco, which needs a browser window.
import { Mascot } from '../../qu-ui-components/src/components/Mascot';

export type AiProvider = 'local' | 'openai' | 'anthropic';

export interface AiStatus {
  enabled: boolean;
  provider: AiProvider;
  /** Host requests go to; null for Local (nothing leaves the machine). */
  host: string | null;
}

export const AI_OFF_MESSAGE = 'AI is off - turn it on in Settings';
const OFF: AiStatus = { enabled: false, provider: 'local', host: null };

const PROVIDER_LABEL: Record<AiProvider, string> = { local: 'Local', openai: 'OpenAI', anthropic: 'Anthropic' };

/** Text of the status-bar chip, e.g. `AI: Anthropic -> api.anthropic.com` or `AI: Local`. */
export function aiChipText(s: AiStatus): string {
  const name = PROVIDER_LABEL[s.provider] ?? s.provider;
  return s.host ? `AI: ${name} -> ${s.host}` : `AI: ${name}`;
}

type Invoke = <T,>(command: string, args?: Record<string, any>) => Promise<T>;

/** What `get_llm_provider_config` / `set_ai_enabled` return (the fields used here). */
interface PublicConfig {
  enabled: boolean;
  provider: AiProvider;
  host?: string | null;
}

/**
 * One shared source of truth for the master switch. Turning it off is
 * synchronous for the UI (status flips and the epoch advances before the
 * backend call is even sent), so a reply still in flight is discarded by
 * `guard` and nothing it carries is applied.
 */
export class AiController {
  status: AiStatus = OFF;
  private epoch = 0;
  private listeners = new Set<() => void>();
  constructor(private invoke: Invoke) {}

  subscribe = (fn: () => void) => {
    this.listeners.add(fn);
    return () => {
      this.listeners.delete(fn);
    };
  };
  getSnapshot = () => this.status;

  private set(status: AiStatus) {
    this.status = status;
    this.listeners.forEach((l) => l());
  }

  /** Re-read the saved setting. Any failure leaves AI off. */
  async load(): Promise<void> {
    try {
      const cfg = await this.invoke<PublicConfig>('get_llm_provider_config');
      this.set({ enabled: !!cfg.enabled, provider: cfg.provider, host: cfg.host ?? null });
    } catch {
      this.set(OFF);
    }
  }

  async setEnabled(on: boolean): Promise<void> {
    if (!on) {
      this.epoch++;
      this.set({ ...this.status, enabled: false });
    }
    try {
      const cfg = await this.invoke<PublicConfig>('set_ai_enabled', { enabled: on });
      if (!on) this.epoch++;
      this.set({ enabled: !!cfg.enabled, provider: cfg.provider, host: cfg.host ?? null });
    } catch (err) {
      // Could not persist. Off must still mean off for this session; "on"
      // must not appear to have worked.
      if (!on) return;
      throw err;
    }
  }

  /** Resolve with `p`, or reject if AI was turned off while `p` was pending. */
  async guard<T>(p: Promise<T>): Promise<T> {
    const started = this.epoch;
    const out = await p;
    if (this.epoch !== started || !this.status.enabled) throw new Error('AI was turned off; the reply was discarded');
    return out;
  }
}

export function useAiStatus(ai: AiController): AiStatus {
  return useSyncExternalStore(ai.subscribe, ai.getSnapshot, ai.getSnapshot);
}

// ---- UI pieces. Each renders nothing at all while AI is off. ----

/** Status-bar chip. Clicking it is the kill switch. */
export const AiStatusChip: React.FC<{ status: AiStatus; onTurnOff: () => void }> = ({ status, onTurnOff }) => {
  if (!status.enabled) return null;
  return (
    <button
      type="button"
      className="qu-ai-chip"
      onClick={onTurnOff}
      title={status.host ? `AI requests go to ${status.host}. Click to turn AI off.` : 'AI runs on this machine. Click to turn AI off.'}
      style={{ background: 'none', border: 'none', color: 'var(--qu-accent)', cursor: 'pointer', font: 'inherit', padding: 0 }}
    >
      {aiChipText(status)}
    </button>
  );
};

export const AiAssistButton: React.FC<{
  enabled: boolean;
  hasSelection: boolean;
  pressed: boolean;
  onClick: () => void;
}> = ({ enabled, hasSelection, pressed, onClick }) => {
  if (!enabled) return null;
  return (
    <button
      onClick={onClick}
      title={hasSelection ? 'Transform selected code with AI' : 'Generate code with AI'}
      aria-pressed={pressed}
      className="qu-bar-button"
    >
      <Wand2 size={16} />
      <span className="qu-bar-label">{hasSelection ? 'Transform' : 'AI Assist'}</span>
    </button>
  );
};

export const AiAssistBar: React.FC<{
  enabled: boolean;
  open: boolean;
  hasSelection: boolean;
  instruction: string;
  onInstruction: (v: string) => void;
  onSubmit: () => void;
  onClose: () => void;
}> = ({ enabled, open, hasSelection, instruction, onInstruction, onSubmit, onClose }) => {
  if (!enabled || !open) return null;
  return (
    <div
      className="flex items-center gap-2.5 px-4 py-2 border-b flex-shrink-0"
      style={{ background: 'var(--qu-shell-panel)', borderColor: 'var(--qu-border)' }}
    >
      <Sparkles size={14} style={{ color: 'var(--qu-accent)' }} />
      <span className="text-xs whitespace-nowrap" style={{ color: 'var(--qu-muted)' }}>
        {hasSelection ? 'Transform selection:' : 'Generate code:'}
      </span>
      <input
        autoFocus
        value={instruction}
        onChange={(e) => onInstruction(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === 'Enter') onSubmit();
          if (e.key === 'Escape') onClose();
        }}
        placeholder={hasSelection ? 'e.g. vectorize this loop' : 'e.g. plot a damped sine wave'}
        className="qu-field flex-1 text-sm"
      />
      <button onClick={onSubmit} disabled={!instruction.trim()} className="qu-bar-button is-primary">
        Go
      </button>
      <button onClick={onClose} className="qu-bar-icon" aria-label="Close AI assist bar">
        <X size={15} />
      </button>
    </div>
  );
};

export const FixWithAiButton: React.FC<{ enabled: boolean; onClick: () => void }> = ({ enabled, onClick }) => {
  if (!enabled) return null;
  return (
    <button onClick={onClick} className="qu-banner-action flex-shrink-0">
      <Sparkles size={12} />
      Fix with AI
    </button>
  );
};

export const AiMascot: React.FC<{
  enabled: boolean;
  onAsk: (q: string) => Promise<string>;
  theme: 'light' | 'dark';
  openRequest?: number;
}> = ({ enabled, onAsk, theme, openRequest }) => {
  if (!enabled) return null;
  return <Mascot onAsk={onAsk} theme={theme} openRequest={openRequest} />;
};

/** The one switch in the settings panel. */
export const AiEnableSwitch: React.FC<{ enabled: boolean; onChange: (on: boolean) => void; error?: string | null }> = ({
  enabled,
  onChange,
  error,
}) => (
  <div className="space-y-1">
    <label className="flex items-center gap-2 font-medium cursor-pointer">
      <input type="checkbox" role="switch" checked={enabled} onChange={(e) => onChange(e.target.checked)} />
      Enable AI assistant (off by default)
    </label>
    <p className="text-xs text-[#898781]">
      While this is off, no AI controls are shown and nothing is sent anywhere. With a hosted provider (OpenAI,
      Anthropic) on, your question plus up to 2000 characters of the current file and the last error leave this
      machine for that provider; the Local model sends nothing.
    </p>
    {error && <p className="text-xs text-red-400">{error}</p>}
  </div>
);
