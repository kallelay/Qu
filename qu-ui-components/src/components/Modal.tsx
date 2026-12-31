import React, { useEffect, useRef } from 'react';

const STOPS = 'button:not(:disabled), input:not(:disabled), select:not(:disabled), textarea:not(:disabled), summary, a[href], [tabindex="0"]';

/** A window over the app. It keeps the keyboard until it is closed, so typing
 *  can not go on in the editor behind it, and then gives it back. */
export const Modal: React.FC<{
  label: string;
  onEscape: () => void;
  width?: number;
  /** Above the other windows (a question that comes from one of them). */
  top?: boolean;
  children: React.ReactNode;
}> = ({ label, onEscape, width = 640, top, children }) => {
  const box = useRef<HTMLDivElement>(null);
  const escape = useRef(onEscape);
  escape.current = onEscape;
  useEffect(() => {
    const before = document.activeElement;
    const first = box.current?.querySelector<HTMLElement>('[data-focus]') ?? box.current;
    first?.focus();
    return () => { if (before instanceof HTMLElement && before.isConnected) before.focus(); };
  }, []);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      // The lowest window waits while another one is open above it.
      const all = document.querySelectorAll('[data-qu-modal]');
      if (all[all.length - 1] !== box.current) return;
      // Still held down from before: it was not meant for a button in here.
      if (e.repeat && e.key === 'Enter' && document.activeElement instanceof HTMLButtonElement) { e.preventDefault(); return; }
      if (e.key === 'Escape') {
        e.preventDefault();
        e.stopPropagation();
        escape.current();
      } else if (e.key === 'Tab' && !e.ctrlKey && !e.altKey) {
        const stops = [...(box.current?.querySelectorAll<HTMLElement>(STOPS) ?? [])].filter((x) => x.offsetParent !== null);
        const at = stops.indexOf(document.activeElement as HTMLElement);
        const last = e.shiftKey ? 0 : stops.length - 1;
        if (at === -1 || at === last) {
          e.preventDefault();
          stops[e.shiftKey ? stops.length - 1 : 0]?.focus();
        }
        e.stopPropagation();
      } else if (!box.current?.contains(document.activeElement)) {
        e.preventDefault();
        e.stopPropagation();
        box.current?.focus();
      }
    };
    window.addEventListener('keydown', onKey, { capture: true });
    return () => window.removeEventListener('keydown', onKey, { capture: true });
  }, []);
  return (
    <div className={`qu-scrim fixed inset-0 flex items-center justify-center p-6 ${top ? 'z-[90]' : 'z-[70]'}`}>
      <div
        ref={box}
        data-qu-modal
        role="dialog"
        aria-modal="true"
        aria-label={label}
        tabIndex={-1}
        className="rounded-xl border flex flex-col overflow-hidden max-h-full outline-none"
        style={{
          width, maxWidth: '100%', background: 'var(--qu-shell-panel)', borderColor: 'var(--qu-border)', color: 'var(--qu-text)',
          boxShadow: '0 24px 64px rgb(0 0 0 / 35%)',
        }}
      >
        {children}
      </div>
    </div>
  );
};
