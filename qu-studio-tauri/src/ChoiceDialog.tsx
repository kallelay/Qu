import React, { useEffect, useRef } from 'react';
import { AlertCircle } from 'lucide-react';

export interface Choice {
  value: string;
  label: string;
  look?: 'primary' | 'danger';
}

export interface ChoiceDialogProps {
  message: string;
  /** Left to right. */
  choices: Choice[];
  /** What Escape answers. Omit where every answer changes something. */
  escape?: string;
  /** Which button has the keyboard when the dialog opens. */
  focus: string;
  onChoose: (value: string) => void;
}

/** The app's own question box. It keeps the keyboard until it is answered, so
 *  typing can not go on in the editor behind it, and then gives it back. */
export const ChoiceDialog: React.FC<ChoiceDialogProps> = ({ message, choices, escape, focus, onChoose }) => {
  const boxRef = useRef<HTMLDivElement>(null);
  const focusRef = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    const before = document.activeElement;
    focusRef.current?.focus();
    return () => { if (before instanceof HTMLElement && before.isConnected) before.focus(); };
  }, []);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Tab' && !e.ctrlKey && !e.altKey) {
        e.preventDefault();
        e.stopPropagation();
        const buttons = [...(boxRef.current?.querySelectorAll('button') ?? [])];
        const at = buttons.findIndex((b) => b === document.activeElement);
        buttons[(at + (e.shiftKey ? -1 : 1) + buttons.length) % buttons.length]?.focus();
        return;
      }
      if (e.key !== 'Escape') return;
      e.preventDefault();
      e.stopPropagation();
      if (escape !== undefined) onChoose(escape);
    };
    window.addEventListener('keydown', onKey, { capture: true });
    return () => window.removeEventListener('keydown', onKey, { capture: true });
  }, [escape, onChoose]);

  return (
    <div className="qu-scrim fixed inset-0 z-[70] flex items-center justify-center">
      <div
        ref={boxRef}
        role="alertdialog"
        aria-modal="true"
        aria-label={message}
        className="w-[420px] rounded-xl border p-5"
        style={{
          background: 'var(--qu-shell-panel)',
          borderColor: 'var(--qu-border)',
          color: 'var(--qu-text)',
          boxShadow: '0 24px 64px rgb(0 0 0 / 35%)',
        }}
      >
        <div className="flex items-start gap-3 mb-4">
          <AlertCircle size={20} className="flex-shrink-0 mt-0.5" style={{ color: 'var(--qu-warning)' }} />
          <p className="text-sm leading-relaxed break-words min-w-0">{message}</p>
        </div>
        <div className="flex justify-end gap-2">
          {choices.map((c) => (
            <button
              key={c.value}
              ref={c.value === focus ? focusRef : undefined}
              data-choice={c.value}
              onClick={() => onChoose(c.value)}
              className={c.look ? `qu-bar-button is-${c.look}` : 'qu-bar-button'}
            >
              {c.label}
            </button>
          ))}
        </div>
      </div>
    </div>
  );
};
