import React, { useCallback, useEffect, useRef, useState } from 'react';
import { Check, ChevronRight, Loader, X } from 'lucide-react';
import {
  awayModel, errorText, movedAway, newService, onThisPc, place, readLimit, suggestsHere, today, useAi,
  type AiController, type FoundService, type Kind, type Model, type Sent, type Service, type ShownService, type UseRecord,
} from './ai';
import { Modal } from '../../qu-ui-components/src/components/Modal';

type Invoke = <T>(command: string, args?: Record<string, unknown>) => Promise<T>;

const muted = { color: 'var(--qu-muted)' } as const;
const box = { borderColor: 'var(--qu-border)', background: 'var(--qu-shell-sunken)' } as const;
const number = (n: number) => n.toLocaleString('en-US');

const Field: React.FC<{ label: string; hint?: React.ReactNode; children: React.ReactNode }> = ({ label, hint, children }) => (
  <label className="block text-xs">
    <span className="block mb-1 font-medium">{label}</span>
    {children}
    {hint && <span className="block mt-1" style={muted}>{hint}</span>}
  </label>
);

const Problem: React.FC<{ text: string | null }> = ({ text }) =>
  text ? <p role="alert" className="text-xs whitespace-pre-wrap break-words" style={{ color: 'var(--qu-danger)' }}>{text}</p> : null;

/** A whole number, or nothing for "the usual". */
const NumberField: React.FC<{ label: string; hint: string; value: number | null; onChange: (n: number | null) => void }> = ({ label, hint, value, onChange }) => (
  <Field label={label} hint={hint}>
    <input
      className="qu-field w-full text-sm" inputMode="numeric" value={value ?? ''} placeholder="usual"
      onChange={(e) => { const n = parseInt(e.target.value.replace(/\D/g, ''), 10); onChange(Number.isFinite(n) && n > 0 ? n : null); }}
    />
  </Field>
);

const ABOUT: Record<Kind, string> = {
  ollama: 'Models that run on this PC, or on another computer with Ollama.',
  openai: 'Models of OpenAI. Needs an API key from platform.openai.com; OpenAI bills you.',
  anthropic: 'Claude models of Anthropic. Needs an API key from platform.claude.com; Anthropic bills you.',
  compatible: 'Any server with an OpenAI-style address: LM Studio, llama.cpp, vLLM, a server of your institute.',
};

/** One service: name, address, key, models. */
const ServiceForm: React.FC<{
  start: Service;
  shown: ShownService | null;
  models: Model[] | null;
  keyStore: string;
  invoke: Invoke;
  onSave: (s: Service, key: string | null) => Promise<void>;
  onCancel: () => void;
}> = ({ start, shown, models: known, keyStore, invoke, onSave, onCancel }) => {
  const [s, setS] = useState(start);
  const [key, setKey] = useState('');
  const [forget, setForget] = useState(false);
  const [models, setModels] = useState<Model[] | null>(known);
  const [busy, setBusy] = useState<'check' | 'save' | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const [newVariable, setNewVariable] = useState(false);
  const set = (part: Partial<Service>) => setS((x) => ({ ...x, ...part }));
  // A key, or the variable that holds it, belongs to the address it was entered for.
  const moved = !!shown && movedAway(start, s);
  const keyEnv = moved && !newVariable ? '' : s.keyEnv;
  const here = suggestsHere(s, models);
  const hosted = s.kind === 'openai' || s.kind === 'anthropic';
  const typedKey = forget ? '' : key.trim() ? key : null;

  const check = async () => {
    setBusy('check'); setProblem(null); setModels(null);
    try {
      const list = await invoke<Model[]>('ai_models', { connection: { ...s, keyEnv }, key: key.trim() ? key : null });
      setModels(list);
      if (list.length === 0) setProblem('The service answers, but it offers no model.');
      else setS((x) => ({
        ...x,
        // A model that runs elsewhere is chosen by the user, never by default.
        chatModel: x.chatModel || (list.find((m) => m.chats && !m.away)?.id ?? ''),
        typingModel: x.typingModel || ((list.find((m) => m.fills && !m.away) ?? list.find((m) => m.chats && !m.away))?.id ?? ''),
      }));
    } catch (e) { setProblem(errorText(e)); }
    setBusy(null);
  };
  const save = async () => {
    setBusy('save'); setProblem(null);
    try { await onSave({ ...s, keyEnv }, typedKey); } catch (e) { setProblem(errorText(e)); setBusy(null); }
  };
  const model = (label: string, hint: string, value: string, onChange: (v: string) => void) => {
    const m = models?.find((x) => x.id === value);
    return (
      <Field label={label} hint={models && value && !m ? 'Not in the list of this service.' : m?.label || hint}>
        <input className="qu-field w-full text-sm" list="qu-ai-models" value={value} spellCheck={false} onChange={(e) => onChange(e.target.value)} />
      </Field>
    );
  };

  return (
    <form className="space-y-3 rounded-lg border p-3" style={box} onSubmit={(e) => { e.preventDefault(); void save(); }}>
      <p className="text-xs" style={muted}>{ABOUT[s.kind]}</p>
      <div className={hosted ? '' : 'grid grid-cols-2 gap-3'}>
        <Field label="Name"><input className="qu-field w-full text-sm" value={s.name} data-focus onChange={(e) => set({ name: e.target.value })} /></Field>
        {!hosted && (
          <Field label="Address" hint={s.kind === 'ollama' ? 'Usually http://127.0.0.1:11434' : 'Usually ends with /v1'}>
            <input className="qu-field w-full text-sm" value={s.url} spellCheck={false} onChange={(e) => set({ url: e.target.value })} />
          </Field>
        )}
      </div>
      {s.kind !== 'ollama' && (
        <Field
          label={hosted ? 'API key' : 'API key (if the server asks for one)'}
          hint={
            forget ? 'The saved key is deleted when you save.'
            : moved && (shown?.key === 'saved' || start.keyEnv) && !key && !newVariable ? 'The address has changed. Enter the key for the new one: the old key is not sent there.'
            : shown?.key === 'saved' ? <>A key is saved in {keyStore}. Leave this empty to keep it. <button type="button" className="underline" onClick={() => { setForget(true); setKey(''); }}>Delete it</button></>
            : shown?.key === 'environment' && !key ? `Read from the variable ${shown.keyVariable}.`
            : `Is saved in ${keyStore}, not in a file.`
          }
        >
          <input
            className="qu-field w-full text-sm" type="password" autoComplete="off" value={key} spellCheck={false}
            onChange={(e) => { setKey(e.target.value); setForget(false); }}
          />
        </Field>
      )}
      <div className="flex items-center gap-3">
        <button type="button" className="qu-bar-button border" style={{ borderColor: 'var(--qu-border)' }} disabled={busy !== null} onClick={() => void check()}>
          {busy === 'check' && <Loader size={13} className="animate-spin" />} Check and list models
        </button>
        {models && models.length > 0 && !problem && (
          <span className="text-xs inline-flex items-center gap-1" style={{ color: 'var(--qu-ok)' }}>
            <Check size={13} /> {models.length === 1 ? '1 model' : `${models.length} models`}
          </span>
        )}
      </div>
      <datalist id="qu-ai-models">{models?.map((m) => <option key={m.id} value={m.id}>{m.label}</option>)}</datalist>
      <div className="grid grid-cols-2 gap-3">
        {model('Model for questions and code', 'The strongest one you like to wait for.', s.chatModel, (chatModel) => set({ chatModel }))}
        {model('Model for suggestions', 'A small, quick one.', s.typingModel, (typingModel) => set({ typingModel }))}
      </div>
      <label className="flex items-start gap-2 text-xs">
        <input type="checkbox" checked={s.whileTyping ?? here} onChange={(e) => set({ whileTyping: e.target.checked === here ? null : e.target.checked })} />
        <span>
          Suggest while typing{' '}
          <span style={muted}>
            {here
              ? '(a pause is enough, Tab takes the suggestion; nothing leaves this PC)'
              : '(every pause sends the text around the cursor to this service and uses tokens)'}
          </span>
        </span>
      </label>
      {onThisPc(s) && s.kind === 'ollama' && [...new Set([s.chatModel, s.typingModel])].filter((m) => awayModel(m, models)).map((m) => (
        <p key={m} className="text-xs">{m} does not run on this PC: Ollama sends the text on to {awayModel(m, models)}. Qu Studio treats it like any service that is not on this PC.</p>
      ))}
      <details className="text-xs">
        <summary className="cursor-pointer font-medium">More options</summary>
        <div className="grid grid-cols-2 gap-3 mt-2">
          <NumberField label="Longest answer (tokens)" hint="Usual: 4,096 on this PC, 16,000 elsewhere. A token is about three letters." value={s.longestAnswer} onChange={(longestAnswer) => set({ longestAnswer })} />
          <NumberField label="Give up after (seconds of silence)" hint="Usual: 600 on this PC, 180 elsewhere." value={s.waitSeconds} onChange={(waitSeconds) => set({ waitSeconds })} />
          {s.kind === 'ollama' && <NumberField label="Longest text to read (tokens)" hint="Usual: what the model can. Less needs less memory." value={s.context} onChange={(context) => set({ context })} />}
          {s.kind !== 'ollama' && (
            <Field label="Read the key from this variable" hint="Used when no key is saved.">
              <input className="qu-field w-full text-sm" value={keyEnv} spellCheck={false} placeholder={s.kind === 'openai' ? 'OPENAI_API_KEY' : s.kind === 'anthropic' ? 'ANTHROPIC_API_KEY' : 'none'} onChange={(e) => { setNewVariable(true); set({ keyEnv: e.target.value }); }} />
            </Field>
          )}
        </div>
        {s.kind === 'ollama' && (
          <label className="flex items-start gap-2 mt-3">
            <input type="checkbox" checked={s.think} onChange={(e) => set({ think: e.target.checked })} />
            <span>Let the model think before it answers <span style={muted}>(better for hard questions, much slower)</span></span>
          </label>
        )}
      </details>
      <Problem text={problem} />
      <div className="flex justify-end gap-2">
        <button type="button" className="qu-bar-button" onClick={onCancel}>Cancel</button>
        <button type="submit" className="qu-bar-button is-primary" disabled={busy !== null}>{busy === 'save' ? 'Saving' : 'Save'}</button>
      </div>
    </form>
  );
};

/** Exactly what went out: the address and the body, as text to read. */
export const SentText: React.FC<{ sent: Sent }> = ({ sent }) => (
  <pre className="text-[11px] leading-4 whitespace-pre-wrap break-words rounded border p-2 overflow-auto max-h-72" style={box} tabIndex={0}>
    {`POST ${sent.url}\n\n${readable(sent.body)}`}
  </pre>
);

/** JSON with real line breaks, so a script in it can be read. */
export function readable(body: unknown): string {
  return JSON.stringify(body, null, 2).replace(/\\\\|\\n|\\t|\\"/g, (m) => (m === '\\n' ? '\n' : m === '\\t' ? '\t' : m === '\\"' ? '"' : '\\'));
}

/** A request and its corrections have one id between them. */
const entry = (s: Sent) => `${s.id} ${s.correction}`;

export const SentList: React.FC<{ record: UseRecord; first?: string | null }> = ({ record, first = null }) => {
  const [open, setOpen] = useState<string | null>(first);
  if (record.sent.length === 0) return <p className="text-xs" style={muted}>Nothing in this session.</p>;
  return (
    <ul className="text-xs space-y-1">
      {record.sent.map((s) => {
        const isOpen = open === entry(s);
        return (
          <li key={entry(s)}>
            <button type="button" className="flex items-center gap-2 w-full text-left py-0.5" aria-expanded={isOpen} onClick={() => setOpen(isOpen ? null : entry(s))}>
              <ChevronRight size={12} style={{ transform: isOpen ? 'rotate(90deg)' : undefined }} />
              <span className="tabular-nums" style={muted}>{new Date(s.at).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })}</span>
              <span className="flex-1 truncate">{s.task}{s.correction > 0 && ` (correction ${s.correction})`}, {s.model} <span style={muted}>{place(s)}</span></span>
              <span className="tabular-nums" style={muted}>{s.used ? `${number(s.used.input)} + ${number(s.used.output)} tokens` : ''}</span>
            </button>
            {isOpen && <SentText sent={s} />}
          </li>
        );
      })}
    </ul>
  );
};

export const AiSettings: React.FC<{ ai: AiController; invoke: Invoke; onClose: () => void }> = ({ ai, invoke, onClose }) => {
  const { settings: set } = useAi(ai);
  const [problem, setProblem] = useState<string | null>(null);
  const [found, setFound] = useState<FoundService[] | null>(null);
  const [edit, setEdit] = useState<{ service: Service; shown: ShownService | null; models: Model[] | null } | null>(null);
  const [record, setRecord] = useState<UseRecord | null>(null);
  const [limit, setLimit] = useState<string | null>(null);
  const [badLimit, setBadLimit] = useState(false);
  const alive = useRef(true);
  useEffect(() => { alive.current = true; return () => { alive.current = false; }; }, []);
  const on = !!set?.enabled;

  const run = useCallback(async (f: () => Promise<void>) => {
    setProblem(null);
    try { await f(); } catch (e) { setProblem(errorText(e)); }
  }, []);
  const look = useCallback(async () => {
    setFound(null);
    const list = await invoke<FoundService[]>('ai_find').catch(() => []);
    if (alive.current) setFound(list);
  }, [invoke]);
  useEffect(() => { void ai.load(); }, [ai]);
  useEffect(() => {
    if (!on) { setEdit(null); return; }
    void look();
    void invoke<UseRecord>('ai_record', { day: today() }).then((r) => alive.current && setRecord(r)).catch(() => undefined);
  }, [on, look, invoke]);

  const saved = set?.connections ?? [];
  const taken = saved.map((c) => c.id);
  const fresh = found?.filter((f) => !saved.some((c) => c.url === f.url)) ?? [];
  const elsewhere = saved.some((c) => !c.local);
  const add = (kind: Kind, f?: FoundService) => setEdit({ service: newService(kind, taken, f), shown: null, models: f?.models ?? null });
  const saveLimit = () => {
    if (limit === null) return;
    const tokens = readLimit(limit);
    setBadLimit(tokens === undefined);
    if (tokens === undefined) return; // the field says why
    void run(() => ai.change('ai_limit', { tokens }));
    setLimit(null);
  };

  return (
    <Modal label="AI settings" onEscape={edit ? () => setEdit(null) : onClose}>
      <div className="flex items-center justify-between px-5 py-3 border-b" style={{ borderColor: 'var(--qu-border)' }}>
        <h2 className="text-sm font-semibold">AI settings</h2>
        <button type="button" className="qu-bar-icon" aria-label="Close" onClick={onClose}><X size={15} /></button>
      </div>
      <div className="px-5 py-4 space-y-5 overflow-y-auto text-sm">
        <div>
          <label className="flex items-center gap-2 font-medium cursor-pointer">
            <input type="checkbox" role="switch" checked={on} data-focus onChange={(e) => { const v = e.target.checked; void run(() => ai.turn(v)); }} />
            Use AI in Qu Studio
          </label>
          <p className="text-xs mt-1" style={muted}>
            {on
              ? 'Only what you ask for is sent, and only to the service chosen here. AI never changes a file by itself: you see every change first.'
              : 'AI is off. No AI button is shown and nothing is sent anywhere.'}
          </p>
        </div>
        <Problem text={problem ?? set?.problem ?? null} />

        {on && set && (
          <>
            <section className="space-y-2">
              <h3 className="text-xs font-semibold">Services</h3>
              {saved.length === 0 && <p className="text-xs" style={muted}>None yet. Add one below.</p>}
              {saved.map((c) => (edit?.service.id === c.id ? null : (
                <div key={c.id} className="flex items-center gap-3 rounded-lg border px-3 py-2" style={box}>
                  <label className="flex items-center gap-3 flex-1 min-w-0 cursor-pointer">
                    <input type="radio" name="qu-ai-service" checked={c.id === set.active} onChange={() => void run(() => ai.change('ai_choose', { id: c.id }))} />
                    <span className="min-w-0">
                      <span className="block truncate">{c.name} <span className="text-xs" style={muted}>{place(c)}</span></span>
                      <span className="block text-xs truncate" style={muted}>
                        {c.chatModel || 'no model chosen'}
                        {c.typingModel && c.typingModel !== c.chatModel ? `, suggestions: ${c.typingModel}` : ''}
                        {(c.kind === 'openai' || c.kind === 'anthropic') && c.key === 'none' ? ', no key yet' : ''}
                      </span>
                    </span>
                  </label>
                  <button type="button" className="qu-bar-button" onClick={() => setEdit({ service: c, shown: c, models: null })}>Change</button>
                  <button type="button" className="qu-bar-button" onClick={() => void run(() => ai.change('ai_remove', { id: c.id }))}>Remove</button>
                </div>
              )))}
              {edit ? (
                <ServiceForm
                  key={edit.service.id} start={edit.service} shown={edit.shown} models={edit.models} keyStore={set.keyStore} invoke={invoke}
                  onCancel={() => setEdit(null)}
                  onSave={async (s, key) => {
                    await ai.change('ai_save', { connection: s, key });
                    if (alive.current) setEdit(null);
                  }}
                />
              ) : (
                <>
                  {found === null && <p className="text-xs flex items-center gap-2" style={muted}><Loader size={12} className="animate-spin" /> Looking for Ollama and LM Studio on this PC</p>}
                  {fresh.map((f) => (
                    <div key={f.url} className="flex items-center gap-3 rounded-lg border border-dashed px-3 py-2" style={{ borderColor: 'var(--qu-border)' }}>
                      <span className="flex-1 min-w-0">
                        <span className="block">{f.name} <span className="text-xs" style={muted}>found on this PC</span></span>
                        <span className="block text-xs truncate" style={muted}>{f.models.length === 0 ? 'no models yet' : f.models.map((m) => m.id).join(', ')}</span>
                      </span>
                      <button type="button" className="qu-bar-button is-primary" onClick={() => add(f.kind, f)}>Add</button>
                    </div>
                  ))}
                  <div className="flex flex-wrap items-center gap-1 text-xs">
                    <span style={muted}>Add</span>
                    <button type="button" className="qu-bar-button" onClick={() => add('anthropic')}>Anthropic</button>
                    <button type="button" className="qu-bar-button" onClick={() => add('openai')}>OpenAI</button>
                    <button type="button" className="qu-bar-button" onClick={() => add('ollama')}>Ollama</button>
                    <button type="button" className="qu-bar-button" onClick={() => add('compatible')}>Other server</button>
                  </div>
                </>
              )}
            </section>

            {elsewhere && (
              <section>
                <Field
                  label="Daily limit (tokens)"
                  hint={badLimit
                    ? <span role="alert" style={{ color: 'var(--qu-danger)' }}>Not saved. Enter a whole number, for example 100,000, or nothing for no limit.</span>
                    : `For services that are not on this PC. ${record ? `Used today: ${number(record.today)}.` : ''} Empty: no limit.`}
                >
                  <input
                    className="qu-field w-48 text-sm" inputMode="numeric" value={limit ?? (set.dailyLimit === null ? '' : number(set.dailyLimit))} placeholder="no limit"
                    onChange={(e) => { setLimit(e.target.value); setBadLimit(false); }} onBlur={saveLimit} onKeyDown={(e) => { if (e.key === 'Enter') saveLimit(); }}
                  />
                </Field>
              </section>
            )}

            <section className="space-y-1">
              <h3 className="text-xs font-semibold">What was sent</h3>
              {record && <SentList record={record} />}
              {record && Object.entries(record.tally).map(([name, t]) => (
                <p key={name} className="text-xs tabular-nums" style={muted}>
                  {name}, this session: {t.requests === 1 ? '1 request' : `${number(t.requests)} requests`}, {t.estimated ? 'about ' : ''}{number(t.input + t.output)} tokens
                </p>
              ))}
            </section>
          </>
        )}
      </div>
    </Modal>
  );
};

const HOLDS: Record<string, string> = {
  Question: 'your question, the conversation so far, the open file with what is selected in it, names and sizes of your variables, and the last error',
  'Fix an error': 'the whole open file and the error message',
  'Write code': 'your instruction and the open file',
  'Change the selection': 'your instruction, the selected text and the open file',
  Suggestion: 'the text around the cursor',
};

/** Before the first request of a session to a service that is not on this PC. */
export const AiQuestion: React.FC<{ sending: Sent; answer: (yes: boolean) => void }> = ({ sending, answer }) => (
  <Modal label={`Send to ${sending.host}?`} onEscape={() => answer(false)} top>
    <div className="px-5 py-4 space-y-3 overflow-y-auto text-sm">
      <h2 className="font-semibold">Send this to {sending.service}?</h2>
      <p className="text-xs">
        It holds {HOLDS[sending.task] ?? 'the text below'}, and goes to <b>{sending.host}</b>, model {sending.model}. This is the exact text:
        {sending.leftOut > 0 && ` ${number(sending.leftOut)} lines in the middle of the file are left out.`}
      </p>
      <SentText sent={sending} />
      <p className="text-xs" style={muted}>
        If you agree, further requests to this service are sent without asking until you close Qu Studio. You can read each of them in the AI settings under "What was sent".
      </p>
      <div className="flex justify-end gap-2">
        <button type="button" data-focus className="qu-bar-button" onClick={() => answer(false)}>Don't send</button>
        <button type="button" className="qu-bar-button is-primary" onClick={() => answer(true)}>Send</button>
      </div>
    </div>
  </Modal>
);
