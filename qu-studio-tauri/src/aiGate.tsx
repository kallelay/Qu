// The AI controls in the main window. Each renders nothing at all while AI is
// off. What they do is in `ai.ts`.
import React from 'react';
import { Sparkles, Wand2, X } from 'lucide-react';
// Deep import: the package index pulls in Monaco, which needs a browser window.
import { Mascot, type MascotProps } from '../../qu-ui-components/src/components/Mascot';
import { chipText, type ShownService } from './ai';

/** Status-bar chip. Clicking it turns AI off. */
export const AiStatusChip: React.FC<{ enabled: boolean; service: ShownService | null; onTurnOff: () => void }> = ({ enabled, service, onTurnOff }) => {
  if (!enabled) return null;
  return (
    <button
      type="button"
      className="qu-ai-chip"
      onClick={onTurnOff}
      title={`${!service ? 'No service is chosen.' : service.local ? 'AI runs on this PC.' : `AI requests go to ${service.host}.`} Click to turn AI off.`}
      style={{ background: 'none', border: 'none', color: 'var(--qu-accent)', cursor: 'pointer', font: 'inherit', padding: 0 }}
    >
      {chipText(service)}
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
      title={`${hasSelection ? 'Change or explain the selected code with AI' : 'Write or explain code with AI'} (Ctrl+I)`}
      aria-pressed={pressed}
      className="qu-bar-button"
    >
      <Wand2 size={16} />
      <span className="qu-bar-label">AI Assist</span>
    </button>
  );
};

export type QuickTask = 'explain' | 'comments' | 'tests' | 'review' | 'faster';

export const AiAssistBar: React.FC<{
  enabled: boolean;
  open: boolean;
  hasSelection: boolean;
  instruction: string;
  onInstruction: (v: string) => void;
  onSubmit: () => void;
  /** Without a selection these are for the whole file. */
  onQuick: (what: QuickTask) => void;
  onClose: () => void;
}> = ({ enabled, open, hasSelection, instruction, onInstruction, onSubmit, onQuick, onClose }) => {
  if (!enabled || !open) return null;
  return (
    <div
      className="flex items-center gap-2.5 px-4 py-2 border-b flex-shrink-0"
      style={{ background: 'var(--qu-shell-panel)', borderColor: 'var(--qu-border)' }}
    >
      <Sparkles size={14} style={{ color: 'var(--qu-accent)' }} />
      <span className="text-xs whitespace-nowrap" style={{ color: 'var(--qu-muted)' }}>
        {hasSelection ? 'Change the selection:' : 'New code at the cursor:'}
      </span>
      <input
        autoFocus
        value={instruction}
        onChange={(e) => onInstruction(e.target.value)}
        onKeyDown={(e) => {
          // Without preventDefault the same key press goes on to the window that
          // opens now, and presses its button.
          if (e.key === 'Enter') { e.preventDefault(); onSubmit(); }
          if (e.key === 'Escape') onClose();
        }}
        aria-label={hasSelection ? 'How to change the selection' : 'What the new code should do'}
        placeholder={hasSelection ? 'for example: without the loop' : 'for example: a damped sine wave with a plot'}
        className="qu-field flex-1 min-w-0 text-sm"
      />
      <button onClick={onSubmit} disabled={!instruction.trim()} className="qu-bar-button is-primary">
        {hasSelection ? 'Change' : 'Write'}
      </button>
      <span className="text-xs whitespace-nowrap pl-2" style={{ color: 'var(--qu-muted)' }}>{hasSelection ? 'or' : 'or, for the file'}</span>
      <button onClick={() => onQuick('explain')} className="qu-bar-button">Explain</button>
      <button onClick={() => onQuick('comments')} className="qu-bar-button">Add comments</button>
      {!hasSelection && <button onClick={() => onQuick('tests')} className="qu-bar-button">Write tests</button>}
      {!hasSelection && <button onClick={() => onQuick('review')} className="qu-bar-button" title="A list of possible mistakes, each with its line">Review</button>}
      {!hasSelection && <button onClick={() => onQuick('faster')} className="qu-bar-button" title="The same results in less time, measured by Qu">Make faster</button>}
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

export const AiMascot: React.FC<{ enabled: boolean } & MascotProps> = ({ enabled, ...rest }) => (enabled ? <Mascot {...rest} /> : null);
