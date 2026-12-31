import React, { useMemo, useState } from 'react';
import { Check, Loader, X } from 'lucide-react';
import { diffLines, foldSame, type DiffLine } from '../utils/lineDiff';
import { useSeconds } from '../utils/useSeconds';
import { Modal } from './Modal';

export interface AiDiffModalProps {
  title: string;
  /** What was asked for, or the path of the file. */
  subtitle?: string;
  /** The text as it is now. */
  original: string;
  /** The text that would replace it; `null` while it is on its way. */
  suggested: string | null;
  loading?: boolean;
  /** While loading: one line about what is happening after so many seconds. */
  waiting?: (seconds: number) => string;
  /** While loading: what has arrived so far. */
  soFar?: string;
  /** What the change brings, measured. */
  result?: string | null;
  /** Something to know before applying, for example that a part was not sent. */
  note?: string | null;
  error?: string | null;
  onApply: () => void;
  /** Also ends a request that is still running. */
  onDiscard: () => void;
  theme?: 'light' | 'dark';
}

const LOOK = {
  same: { mark: ' ', style: undefined },
  removed: { mark: '-', style: { color: 'var(--qu-danger)', background: 'color-mix(in srgb, var(--qu-danger) 10%, transparent)' } },
  added: { mark: '+', style: { color: 'var(--qu-ok)', background: 'color-mix(in srgb, var(--qu-ok) 12%, transparent)' } },
} as const;

const Line: React.FC<{ line: DiffLine }> = ({ line }) => (
  <div className="px-2 -mx-2" style={LOOK[line.kind].style}>
    <span className="select-none inline-block w-4 opacity-60">{LOOK[line.kind].mark}</span>
    {line.text || ' '}
  </div>
);

/** Before and after, side by side as lines. Nothing changes until "Apply":
 *  used for every suggestion of the AI and for a file that changed on disk. */
export const AiDiffModal: React.FC<AiDiffModalProps> = ({
  title, subtitle, original, suggested, loading = false, waiting, soFar, result, note, error, onApply, onDiscard,
}) => {
  const parts = useMemo(() => (suggested !== null ? foldSame(diffLines(original, suggested)) : []), [original, suggested]);
  const changed = parts.some((p) => p.lines.some((l) => l.kind !== 'same'));
  const [open, setOpen] = useState<ReadonlySet<number>>(new Set());
  const seconds = useSeconds(loading);
  const ready = !loading && !error && suggested !== null && changed;

  return (
    <Modal label={title} onEscape={onDiscard} width={760}>
      <div className="flex items-center justify-between gap-3 px-4 py-3 border-b flex-shrink-0" style={{ borderColor: 'var(--qu-border)' }}>
        <div className="min-w-0">
          <div className="font-semibold text-sm truncate">{title}</div>
          {subtitle && <div className="text-xs truncate" style={{ color: 'var(--qu-muted)' }}>{subtitle}</div>}
        </div>
        <button type="button" onClick={onDiscard} className="qu-bar-icon" aria-label="Close"><X size={14} /></button>
      </div>

      <div className="flex-1 overflow-auto px-4 py-3 font-mono text-xs min-h-[8rem]" data-diff-body>
        {error ? (
          <p role="alert" className="font-sans text-sm whitespace-pre-wrap break-words" style={{ color: 'var(--qu-danger)' }}>{error}</p>
        ) : loading || suggested === null ? (
          <>
            <p role="status" className="font-sans text-sm flex items-center gap-2 mb-3" style={{ color: 'var(--qu-muted)' }}>
              <Loader size={14} className="animate-spin flex-shrink-0" />
              {waiting ? waiting(seconds) : 'Loading'}
            </p>
            {/* The end is what is being written; the start would stand still. */}
            {soFar && <pre className="whitespace-pre-wrap break-words leading-5 opacity-70">{soFar.split('\n').slice(-20).join('\n')}</pre>}
          </>
        ) : !changed ? (
          <p className="font-sans text-sm text-center py-6" style={{ color: 'var(--qu-muted)' }}>The suggestion is the same as the text you have.</p>
        ) : (
          <>
            {result && <p className="font-sans text-sm mb-3" style={{ color: 'var(--qu-ok)' }}>{result}</p>}
            {note && <p className="font-sans text-xs mb-3" style={{ color: 'var(--qu-warning)' }}>{note}</p>}
            <pre className="whitespace-pre-wrap break-words leading-5">
              {parts.map((p, i) => (p.hidden > 0 && !open.has(i) ? (
                <button
                  key={i} type="button" className="font-sans block w-full text-left py-1 underline"
                  style={{ color: 'var(--qu-muted)' }} onClick={() => setOpen(new Set([...open, i]))}
                >
                  {p.hidden} lines without a change
                </button>
              ) : p.lines.map((l, k) => <Line key={`${i}.${k}`} line={l} />)))}
            </pre>
          </>
        )}
      </div>

      <div className="flex items-center justify-end gap-2 px-4 py-3 border-t flex-shrink-0" style={{ borderColor: 'var(--qu-border)' }}>
        <button type="button" data-focus onClick={onDiscard} className="qu-bar-button">{loading ? 'Stop' : ready ? 'Discard' : 'Close'}</button>
        {(ready || loading) && (
          <button type="button" onClick={onApply} disabled={!ready} className="qu-bar-button is-primary"><Check size={14} /> Apply</button>
        )}
      </div>
    </Modal>
  );
};

export default AiDiffModal;
