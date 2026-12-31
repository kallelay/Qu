import React, { useEffect, useRef, useState } from 'react';
import { motion, AnimatePresence } from 'framer-motion';
import { Send, Settings, Square, PenSquare, X } from 'lucide-react';
import { cn } from '../utils/cn';
import { answerParts, inline } from '../utils/answerParts';
import { useSeconds } from '../utils/useSeconds';
import { takeRequest } from '../utils/oneShot';

export interface MascotMessage {
  role: 'user' | 'assistant' | 'error';
  text: string;
  /** Something to know about the answer, for example that it was cut off. */
  note?: string | null;
}

export interface MascotRun {
  done: Promise<{ text: string; note: string | null }>;
  stop: () => void;
}

export interface MascotProps {
  /** Asks `question` after the earlier `messages`. The host does the asking;
   *  this component shows the conversation. */
  onAsk: (messages: MascotMessage[], question: string, on: { text: (soFar: string) => void; thinking: () => void }) => MascotRun;
  /** Who answers, shown under the title: "qwen3 on this PC". */
  who?: string;
  /** One line while no word has arrived yet. */
  waiting?: (seconds: number, thinking: boolean) => string;
  /** Whether an error only says that the user stopped the answer. */
  wasStopped?: (error: unknown) => boolean;
  onInsert?: (code: string) => void;
  onSettings?: () => void;
  theme?: 'light' | 'dark';
  greeting?: string;
  className?: string;
  /** Change it to any new value to open the panel from outside. */
  openRequest?: number;
  /** A question from elsewhere in the window; a new `token` asks it. */
  question?: { text: string; token: number } | null;
}

const Answer: React.FC<{ text: string; onInsert?: (code: string) => void }> = ({ text, onInsert }) => (
  <>
    {answerParts(text).map((p, i) => (p.kind === 'code' ? (
      <div key={i} className="my-1.5 rounded border border-[var(--qu-border)] bg-[var(--qu-code-bg)]">
        <pre className="px-2 py-1.5 text-xs leading-5 overflow-x-auto">{p.text}</pre>
        <div className="flex justify-end gap-3 px-2 pb-1 text-[11px] text-[var(--qu-muted)]">
          <button type="button" className="hover:underline" onClick={() => void navigator.clipboard?.writeText(p.text)}>Copy</button>
          {onInsert && <button type="button" className="hover:underline" onClick={() => onInsert(p.text)}>Insert at the cursor</button>}
        </div>
      </div>
    ) : (
      <p key={i} className="whitespace-pre-wrap">
        {inline(p.text).map((t, k) => (t.look === 'code' ? <code key={k} className="text-[0.92em] px-1 rounded bg-[var(--qu-code-bg)]">{t.text}</code>
          : t.look === 'bold' ? <b key={k}>{t.text}</b> : <React.Fragment key={k}>{t.text}</React.Fragment>))}
      </p>
    )))}
  </>
);

/** The message for an answer that did not come to its end. What has arrived
 *  stays, with the reason why there is no more. */
export function endedEarly(got: string, error: unknown, stopped: boolean): MascotMessage {
  const why = error instanceof Error ? error.message : String(error);
  return got.trim() ? { role: 'assistant', text: got, note: stopped ? 'Stopped before the end.' : why } : { role: 'error', text: why || 'Stopped.' };
}

/** The assistant: a small button at the lower right that opens a conversation. */
export const Mascot: React.FC<MascotProps> = ({
  onAsk, who, waiting, wasStopped, onInsert, onSettings, className, openRequest, question: asked,
  greeting = 'Ask about Qu, your code, or why the last run failed. The open file, what is selected in it, the last error, and names and sizes of your variables go along with your question.',
}) => {
  const [open, setOpen] = useState(false);
  const [messages, setMessages] = useState<MascotMessage[]>([]);
  const [input, setInput] = useState('');
  const [run, setRun] = useState<MascotRun | null>(null);
  const [soFar, setSoFar] = useState('');
  const [thinking, setThinking] = useState(false);
  const seconds = useSeconds(run !== null);
  const scrollRef = useRef<HTMLDivElement>(null);
  const atEnd = useRef(true);
  const inputRef = useRef<HTMLTextAreaElement>(null);
  const lastOpenRequest = useRef<number | undefined>(undefined);
  const live = useRef<MascotRun | null>(null);

  useEffect(() => {
    if (openRequest === undefined || lastOpenRequest.current === openRequest) return;
    lastOpenRequest.current = openRequest;
    setOpen(true);
  }, [openRequest]);
  // Follows the answer, unless the user scrolled up to read.
  useEffect(() => {
    const s = scrollRef.current;
    if (s && atEnd.current) s.scrollTop = s.scrollHeight;
  }, [messages, soFar, open]);
  useEffect(() => { if (open) inputRef.current?.focus(); }, [open]);
  useEffect(() => () => live.current?.stop(), []);

  const send = async (from?: string) => {
    const question = (from ?? input).trim();
    if (!question) return;
    if (live.current) {
      if (from) setInput(from); // an answer is still coming: it waits for Enter
      return;
    }
    setInput('');
    setSoFar('');
    setThinking(false);
    atEnd.current = true;
    const before = messages;
    setMessages([...before, { role: 'user', text: question }]);
    let got = '';
    const r = onAsk(before, question, {
      text: (t) => { if (live.current === r) { got = t; setSoFar(t); } },
      thinking: () => { if (live.current === r) setThinking(true); },
    });
    live.current = r;
    setRun(r);
    let last: MascotMessage;
    try {
      const a = await r.done;
      last = { role: 'assistant', text: a.text, note: a.note };
    } catch (e) {
      last = endedEarly(got, e, !!wasStopped?.(e));
    }
    if (live.current !== r) return; // a new conversation was started meanwhile
    live.current = null;
    setRun(null);
    setSoFar('');
    setMessages((m) => [...m, last]);
  };
  const lastAsked = useRef<number | undefined>(undefined);
  useEffect(() => {
    if (!asked || lastAsked.current === asked.token) return;
    lastAsked.current = asked.token;
    // Asked once, also when this component is taken down and shown again.
    if (!takeRequest(asked, undefined)) return;
    setOpen(true);
    void send(asked.text);
  });
  const startAgain = () => {
    const r = live.current;
    live.current = null;
    r?.stop();
    setRun(null);
    setSoFar('');
    setMessages([]);
    inputRef.current?.focus();
  };

  return (
    <div className={cn('fixed bottom-5 right-5 z-50 flex flex-col items-end', className)}>
      <AnimatePresence>
        {open && (
          <motion.div
            initial={{ opacity: 0, y: 12, scale: 0.96 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, y: 12, scale: 0.96 }}
            transition={{ duration: 0.15 }}
            role="dialog"
            aria-label="Qu-bot"
            onKeyDown={(e) => { if (e.key === 'Escape') { e.stopPropagation(); setOpen(false); } }}
            className="mb-3 w-[26rem] h-[32rem] max-h-[calc(100vh-8rem)] rounded-xl shadow-2xl flex flex-col overflow-hidden border bg-[var(--qu-bg)] border-[var(--qu-border)] text-[var(--qu-text)]"
          >
            <div className="flex items-center gap-1 px-3 py-2 border-b flex-shrink-0 border-[var(--qu-border)]">
              <div className="flex-1 min-w-0">
                <div className="font-semibold text-sm">Qu-bot</div>
                {who && <div className="text-xs truncate text-[var(--qu-muted)]" title={who}>{who}</div>}
              </div>
              <button type="button" className="qu-bar-icon" title="New conversation" aria-label="New conversation" disabled={messages.length === 0} onClick={startAgain}><PenSquare size={14} /></button>
              {onSettings && <button type="button" className="qu-bar-icon" title="AI settings" aria-label="AI settings" onClick={onSettings}><Settings size={14} /></button>}
              <button type="button" className="qu-bar-icon" title="Close" aria-label="Close Qu-bot" onClick={() => setOpen(false)}><X size={14} /></button>
            </div>

            <div
              ref={scrollRef} tabIndex={0} className="flex-1 overflow-y-auto px-3 py-2 space-y-2 text-sm"
              onScroll={(e) => { const s = e.currentTarget; atEnd.current = s.scrollHeight - s.scrollTop - s.clientHeight < 30; }}
            >
              {messages.length === 0 && <div className="text-xs text-[var(--qu-muted)]">{greeting}</div>}
              {messages.map((m, i) => (
                <div
                  key={i} data-role={m.role}
                  className={cn('rounded-lg px-3 py-2 max-w-[94%] break-words',
                    m.role === 'user' ? 'ml-auto w-fit whitespace-pre-wrap bg-[var(--qu-accent-solid)] text-white'
                    : m.role === 'error' ? 'whitespace-pre-wrap text-[var(--qu-danger)] border border-current'
                    : 'bg-[var(--qu-surface)] border border-[var(--qu-border)]')}
                >
                  {m.role === 'assistant' ? <Answer text={m.text} onInsert={onInsert} /> : m.text}
                  {m.note && <p className="mt-1 text-xs text-[var(--qu-warning)]">{m.note}</p>}
                </div>
              ))}
              {run && (
                <div data-role="arriving" className="rounded-lg px-3 py-2 max-w-[94%] break-words bg-[var(--qu-surface)] border border-[var(--qu-border)]">
                  {soFar ? <Answer text={soFar} /> : <span role="status" className="text-xs text-[var(--qu-muted)]">{waiting?.(seconds, thinking) ?? 'Waiting'}</span>}
                </div>
              )}
            </div>

            <div className="p-2 border-t flex items-end gap-2 flex-shrink-0 border-[var(--qu-border)]">
              <textarea
                ref={inputRef} value={input} rows={2} placeholder="Ask Qu-bot" aria-label="Your question"
                onChange={(e) => setInput(e.target.value)}
                onKeyDown={(e) => { if (e.key === 'Enter' && !e.shiftKey && !e.nativeEvent.isComposing) { e.preventDefault(); void send(); } }}
                className="flex-1 resize-none rounded-lg px-2 py-1.5 text-sm outline-none max-h-24 bg-[var(--qu-surface)] border border-[var(--qu-border)] placeholder:text-[var(--qu-muted)]"
              />
              {run ? (
                <button type="button" onClick={() => run.stop()} aria-label="Stop" title="Stop" className="p-2 rounded-lg border border-[var(--qu-border)] hover:bg-[var(--qu-hover)]"><Square size={14} /></button>
              ) : (
                <button
                  type="button" onClick={() => void send()} disabled={!input.trim()} aria-label="Send" title="Send (Enter)"
                  className="p-2 rounded-lg transition-colors disabled:opacity-40 disabled:cursor-not-allowed bg-[var(--qu-accent-solid)] text-white hover:bg-[var(--qu-accent-solid-hover)]"
                ><Send size={14} /></button>
              )}
            </div>
          </motion.div>
        )}
      </AnimatePresence>

      <motion.button
        onClick={() => setOpen((o) => !o)}
        whileHover={{ scale: 1.08 }}
        whileTap={{ scale: 0.94 }}
        aria-label={open ? 'Hide Qu-bot' : 'Open Qu-bot'}
        className="w-14 h-14 rounded-2xl shadow-xl flex items-center justify-center bg-[var(--qu-accent-solid)]"
      >
        <MascotFace size={30} blink />
      </motion.button>
    </div>
  );
};

/**
 * The mascot's face: reuses the exact silhouette of the app's own "Q" glyph
 * (a rounded body with the Q's diagonal swash reinterpreted as a stubby
 * tail) plus two blinking eyes and a small smile -- Qu's own character, not
 * a reskin of any other assistant.
 */
const MascotFace: React.FC<{ size: number; blink?: boolean }> = ({ size, blink }) => {
  return (
    <svg width={size} height={size} viewBox="0 0 64 64" fill="none" xmlns="http://www.w3.org/2000/svg">
      {/* Body: rounded square, matching docs/favicon.svg's silhouette */}
      <rect x="4" y="4" width="56" height="56" rx="16" fill="#ffffff" fillOpacity="0.16" />
      <rect x="4" y="4" width="56" height="56" rx="16" fill="none" stroke="#ffffff" strokeOpacity="0.9" strokeWidth="2" />
      {/* Tail: the Q's diagonal swash, reused as a little wag */}
      <motion.path
        d="M40 40 L52 50"
        stroke="#ffffff"
        strokeWidth="4"
        strokeLinecap="round"
        animate={{ rotate: [0, 8, -8, 0] }}
        transition={{ duration: 1.6, repeat: Infinity, ease: 'easeInOut' }}
        style={{ transformOrigin: '40px 40px' }}
      />
      {/* Eyes */}
      <motion.circle
        cx="24"
        cy="27"
        r="4"
        fill="#ffffff"
        animate={blink ? { scaleY: [1, 1, 0.1, 1, 1] } : undefined}
        transition={{ duration: 3.2, repeat: Infinity, times: [0, 0.85, 0.9, 0.95, 1] }}
        style={{ transformOrigin: '24px 27px' }}
      />
      <motion.circle
        cx="40"
        cy="27"
        r="4"
        fill="#ffffff"
        animate={blink ? { scaleY: [1, 1, 0.1, 1, 1] } : undefined}
        transition={{ duration: 3.2, repeat: Infinity, times: [0, 0.85, 0.9, 0.95, 1] }}
        style={{ transformOrigin: '40px 27px' }}
      />
      {/* Smile */}
      <path d="M22 38 Q32 46 42 38" stroke="#ffffff" strokeWidth="3" strokeLinecap="round" fill="none" />
    </svg>
  );
};

export default Mascot;
