// The page's side of the AI layer (`src-tauri/src/ai/`): what is set, asking,
// the answer arriving in pieces, Stop, and the question before anything goes
// to a service that is not on this PC. The Rust side enforces all of it; this
// file only carries it to the screen.
import { useSyncExternalStore } from 'react';
// Deep import: the package index pulls in Monaco, which needs a browser window.
import { planSnippetInsert } from '../../qu-ui-components/src/utils/snippetInsert';

export type Kind = 'ollama' | 'openai' | 'anthropic' | 'compatible';

export interface Service {
  id: string;
  name: string;
  kind: Kind;
  url: string;
  chatModel: string;
  typingModel: string;
  keySaved: boolean;
  keyEnv: string;
  longestAnswer: number | null;
  context: number | null;
  waitSeconds: number | null;
  think: boolean;
  /** Suggest while typing; null: on this PC yes, elsewhere no. */
  whileTyping: boolean | null;
}
export interface ShownService extends Service {
  host: string;
  local: boolean;
  suggests: boolean;
  key: 'saved' | 'environment' | 'none';
  keyVariable: string;
}
export interface AiSettingsData {
  enabled: boolean;
  active: string;
  connections: ShownService[];
  dailyLimit: number | null;
  keyStore: string;
  problem: string | null;
}
export interface Model {
  id: string;
  label: string;
  context: number | null;
  fills: boolean;
  chats: boolean;
  thinks: boolean;
  /** Ollama hands the text for this model on to this computer. */
  away: string | null;
}
export interface FoundService {
  kind: Kind;
  name: string;
  url: string;
  models: Model[];
  chatModel: string;
  typingModel: string;
}
export interface Used { input: number; output: number }
export interface Sent {
  id: string;
  at: number;
  task: string;
  /** 0, or which correction of the first answer it asks for. */
  correction: number;
  service: string;
  host: string;
  url: string;
  model: string;
  local: boolean;
  body: unknown;
  leftOut: number;
  used: Used | null;
}
export interface UseRecord {
  sent: Sent[];
  tally: Record<string, { requests: number; input: number; output: number; estimated: boolean }>;
  today: number;
}

export interface Turn { role: 'user' | 'assistant'; text: string }
/** What Qu needs to check the text of a file. */
export interface About { prose?: boolean; path?: string; session?: string[] }
export type Task =
  | { task: 'chat'; turns: Turn[]; file: string; selection: string; error: string; variables: string; path?: string }
  | ({ task: 'fix'; file: string; error: string } & About)
  | ({ task: 'write'; instruction: string; before: string; after: string } & About)
  | ({ task: 'change'; instruction: string; selection: string; before: string; after: string; only_comments?: boolean } & About)
  | ({ task: 'review'; file: string } & About)
  /** `times`, `seconds` and `memory` are measured on the way. */
  | ({ task: 'optimise'; file: string; times?: string; seconds?: number; memory?: number } & About)
  | ({ task: 'complete'; before: string; after: string; auto?: boolean } & About);

/** A faster version of a script, checked by Qu. */
export interface Faster { text: string; old: number; new: number; same: string; open: string[]; gone: string[] }

export interface Answer { text: string; note: string | null; service: string; model: string }

/** Stopped by the user, or because AI was turned off: not a failure to report. */
export class Stopped extends Error {}
/** A suggestion for a service that the user has not agreed to yet in this session. */
export class NotAgreed extends Stopped {}
/** Nothing was sent: the script is fast enough. */
export class AlreadyFast extends Stopped {}

type AiEvent =
  | { event: 'text'; id: string; text: string }
  | { event: 'thinking'; id: string }
  | { event: 'comparing'; id: string }
  | { event: 'again'; id: string; round: number; of: number; problems: string[] }
  | { event: 'end'; id: string; text: string; note: string | null; used: Used | null; service: string; model: string }
  | { event: 'failed'; id: string; error: string; stopped: boolean };
type Reply = { state: 'started'; service: string; model: string; local: boolean } | { state: 'confirm'; sending: Sent };

export interface Running {
  id: string;
  done: Promise<Answer>;
  stop: () => void;
}
export type Step = 'measuring' | 'asking' | 'comparing';
export interface Watch {
  /** Everything of the answer so far. */
  onText?: (soFar: string) => void;
  onThinking?: () => void;
  /** "Make faster": Qu runs the script, the model is asked, Qu runs both versions. */
  onStep?: (step: Step) => void;
  /** Qu found something wrong with the answer; the model writes it again. */
  onAgain?: (round: number, of: number, problems: string[]) => void;
  /** Never open the question window: give up instead (suggestions while typing). */
  quiet?: boolean;
}

type Invoke = <T>(command: string, args?: Record<string, unknown>) => Promise<T>;
type Listen = (event: string, f: (payload: unknown) => void) => Promise<unknown>;

export interface AiState {
  settings: AiSettingsData | null;
  /** Waiting for the user's yes before the first request to a service. */
  question: { sending: Sent; answer: (yes: boolean) => void } | null;
}

export const errorText = (e: unknown): string => (e instanceof Error ? e.message : String(e));
/** The user's own calendar day; the daily limit starts again at their midnight. */
export const today = (d = new Date()): string =>
  `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;

interface Open {
  text: string;
  watch: Watch;
  resolve: (a: Answer) => void;
  reject: (e: Error) => void;
}

export class AiController {
  state: AiState = { settings: null, question: null };
  private listeners = new Set<() => void>();
  private open = new Map<string, Open>();
  private listening: Promise<unknown> | null = null;
  private asked: Promise<unknown> = Promise.resolve();
  private n = 0;
  constructor(private invoke: Invoke, private listen: Listen) {}

  subscribe = (f: () => void) => {
    this.listeners.add(f);
    return () => { this.listeners.delete(f); };
  };
  getState = () => this.state;
  private set(part: Partial<AiState>) {
    this.state = { ...this.state, ...part };
    this.listeners.forEach((f) => f());
  }

  /** The user waits for an answer; suggestions that nobody asked for do not count. */
  get busy(): boolean { return [...this.open.values()].some((o) => !o.watch.quiet); }
  get on(): boolean { return !!this.state.settings?.enabled; }
  get service(): ShownService | null {
    const s = this.state.settings;
    return s?.connections.find((c) => c.id === s.active) ?? null;
  }

  /** Reads what is saved. Any failure leaves AI off. */
  async load() {
    try {
      this.set({ settings: await this.invoke<AiSettingsData>('ai_settings') });
    } catch {
      this.set({ settings: null });
    }
  }

  /** Any command that answers with the new settings. */
  async change(command: string, args: Record<string, unknown>) {
    this.set({ settings: await this.invoke<AiSettingsData>(command, args) });
  }

  /** Off counts at once, before the other side has even heard of it. */
  async turn(on: boolean) {
    if (!on) {
      if (this.state.settings) this.set({ settings: { ...this.state.settings, enabled: false } });
      this.state.question?.answer(false);
      for (const id of [...this.open.keys()]) this.end(id, new Stopped('AI was turned off.'));
    }
    await this.change('ai_enable', { on });
  }

  private end(id: string, how: Answer | Error) {
    const o = this.open.get(id);
    if (!o) return;
    this.open.delete(id);
    if (how instanceof Error) o.reject(how);
    else o.resolve(how);
  }

  private hear = (payload: unknown) => {
    const e = payload as AiEvent;
    const o = this.open.get(e.id);
    if (!o) return; // stopped meanwhile: the rest of its answer is not wanted
    if (e.event === 'text') {
      o.text += e.text;
      o.watch.onText?.(o.text);
    } else if (e.event === 'thinking') o.watch.onThinking?.();
    else if (e.event === 'comparing') o.watch.onStep?.('comparing');
    else if (e.event === 'again') {
      o.text = '';
      o.watch.onAgain?.(e.round, e.of, e.problems);
    }
    else if (e.event === 'end') this.end(e.id, { text: e.text, note: e.note, service: e.service, model: e.model });
    else this.end(e.id, e.stopped ? new Stopped(e.error) : new Error(e.error));
  };

  ask(task: Task, watch: Watch = {}): Running {
    const id = `ai-${Date.now().toString(36)}-${++this.n}`;
    const done = new Promise<Answer>((resolve, reject) => this.open.set(id, { text: '', watch, resolve, reject }));
    const stop = () => {
      if (!this.open.has(id)) return;
      if (this.state.question?.sending.id === id) this.state.question.answer(false);
      this.end(id, new Stopped('Stopped.'));
      void this.invoke('ai_stop', { id }).catch(() => undefined);
    };
    void this.start(id, task, watch).catch((e) => this.end(id, e instanceof Stopped ? e : new Error(errorText(e))));
    return { id, done, stop };
  }

  private async start(id: string, task: Task, watch: Watch) {
    this.listening ??= this.listen('ai', this.hear);
    try {
      await this.listening;
    } catch (e) {
      this.listening = null;
      throw e;
    }
    if (task.task === 'optimise') {
      watch.onStep?.('measuring');
      const m = await this.invoke<{ seconds: number; memory: number; worth: boolean; times: string }>('ai_measure', { id, file: task.file, path: task.path });
      if (!this.open.has(id)) return;
      if (!m.worth) throw new AlreadyFast(`The script takes ${shortTime(m.seconds)}: there is nothing to gain.`);
      task = { ...task, times: m.times, seconds: m.seconds, memory: m.memory };
      watch.onStep?.('asking');
    }
    const send = (allow: boolean) => this.invoke<Reply>('ai_ask', { request: { id, day: today(), allow, ...task } });
    const first = await send(false);
    if (first.state === 'started') return this.stopIfUnwanted(id);
    if (watch.quiet) throw new NotAgreed('Not agreed to yet.');
    // One question at a time; the yes to the first may answer the second too.
    const mine = this.asked.then(async () => {
      if (!this.open.has(id)) return;
      const again = await send(false);
      if (again.state === 'started') return this.stopIfUnwanted(id);
      let next: Reply = again;
      // A yes is for the text on the screen. If that is not what would go out
      // any more, the other side sends nothing and the new text is shown.
      while (next.state === 'confirm') {
        if (!this.open.has(id)) return;
        const { sending } = next;
        const yes = await new Promise<boolean>((answer) => this.set({ question: { sending, answer } }));
        this.set({ question: null });
        if (!yes) throw new Stopped('Not sent.');
        if (!this.open.has(id)) return;
        next = await send(true);
      }
      this.stopIfUnwanted(id);
    });
    this.asked = mine.catch(() => undefined);
    return mine;
  }

  /** Stop was pressed while the request was on its way to the other side. */
  private stopIfUnwanted(id: string) {
    if (!this.open.has(id)) void this.invoke('ai_stop', { id }).catch(() => undefined);
  }
}

export function useAi(ai: AiController): AiState {
  return useSyncExternalStore(ai.subscribe, ai.getState, ai.getState);
}

/** Suggestions at the cursor: asked for with the keys, or by a pause in typing. */
export class Suggester {
  private last: { before: string; after: string; text: string } | null = null;
  private quietUntil = 0;
  /** The service that failed: with other settings the pause is over. */
  private failed: ShownService | null = null;
  /** The service for which it was said how suggestions start. */
  private told = '';
  constructor(private ai: AiController, private report: (text: string, kind: 'error' | 'info') => void, private clock: () => number = Date.now) {}

  async suggest(before: string, after: string, stop: AbortSignal, automatic: boolean, about: About): Promise<string> {
    // Typing along a suggestion, or coming back to it, needs no new request.
    const l = this.last;
    if (l && l.after === after && before.startsWith(l.before)) {
      const typed = before.slice(l.before.length);
      if (l.text.startsWith(typed) && l.text.length > typed.length) return l.text.slice(typed.length);
    }
    if (automatic && (this.ai.busy || (this.clock() < this.quietUntil && this.failed === this.ai.service))) return '';
    const run = this.ai.ask({ task: 'complete', before, after, auto: automatic, ...about }, { quiet: automatic });
    // The question before a first request takes the keys from the editor, and the
    // editor then gives the suggestion up. The question stays all the same: the
    // user has asked for it, and the editor fetches the text when it has come.
    const giveUp = () => { if (automatic || this.ai.getState().question?.sending.id !== run.id) run.stop(); };
    if (stop.aborted) run.stop();
    stop.addEventListener('abort', giveUp);
    try {
      const { text } = await run.done;
      this.last = { before, after, text };
      this.quietUntil = 0;
      return text;
    } catch (e) {
      const s = this.ai.service;
      if (e instanceof NotAgreed && s && this.told !== s.id) {
        this.told = s.id;
        this.report(`Suggestions from ${s.name} start when you have agreed to send text to ${s.host}. Press Ctrl+Alt+Space to see it.`, 'info');
      }
      if (e instanceof Stopped) return '';
      if (automatic) {
        this.quietUntil = this.clock() + 5 * 60_000;
        this.failed = s;
      }
      this.report(automatic ? `${errorText(e)} Suggestions while typing pause for 5 minutes.` : errorText(e), 'error');
      return '';
    } finally {
      stop.removeEventListener('abort', giveUp);
    }
  }
}

/** Whether an address is this PC, as the Rust side sees it. */
export function onThisPc(s: { kind: Kind; url: string }): boolean {
  if (s.kind === 'openai' || s.kind === 'anthropic') return false;
  try {
    const h = new URL(s.url).hostname;
    return h === 'localhost' || h === '[::1]' || /^127\.\d+\.\d+\.\d+$/.test(h);
  } catch {
    return false;
  }
}

/** Where a model runs that an Ollama on this PC does not run itself. */
export const awayModel = (id: string, models: Model[] | null): string | null =>
  models?.find((m) => m.id === id.trim())?.away ?? (/[-:]cloud$/.test(id.trim()) ? 'ollama.com' : null);

/** Whether suggestions stay on this PC: the service is here, and so is the model. */
export const suggestsHere = (s: Service, models: Model[] | null): boolean =>
  onThisPc(s) && !(s.kind === 'ollama' && awayModel(s.typingModel, models));

/** Another computer than before: what was entered for the old address, a key or
 *  the variable that holds it, is not used for the new one. */
export function movedAway(before: Service, now: Service): boolean {
  const host = (s: Service) => { try { return new URL(s.url).host; } catch { return s.url; } };
  return before.kind !== 'openai' && before.kind !== 'anthropic' && host(before) !== host(now);
}

/** The daily limit as typed: a number, `null` for no limit, or `undefined` for
 *  anything that is not clearly a number ("1.5M" must not become 15). */
export function readLimit(text: string): number | null | undefined {
  const t = text.trim();
  if (t === '') return null;
  if (!/^\d+$/.test(t) && !/^\d{1,3}([., '\u00a0\u202f\u2019])\d{3}(\1\d{3})*$/.test(t)) return undefined;
  const n = Number(t.replace(/\D/g, ''));
  return n > 0 && Number.isSafeInteger(n) ? n : undefined;
}

/** "on this PC", or the name of the other computer. */
export const place = (s: { local: boolean; host: string }): string => (s.local ? 'on this PC' : s.host);

/** Text of the status-bar chip. */
export function chipText(s: ShownService | null): string {
  if (!s) return 'AI: no service yet';
  return s.local ? `AI: ${s.name} (this PC)` : `AI: ${s.name} (${s.host})`;
}

/** What to say while no word has arrived yet. */
export function waitingText(s: { model: string; local: boolean }, seconds: number, thinking: boolean): string {
  const what = thinking ? `${s.model} is thinking` : `Waiting for ${s.model}`;
  const why = !thinking && s.local && seconds >= 8 ? ' The first answer takes longer: the model is being loaded.' : '';
  return `${what}, ${seconds} s.${why}`;
}

/** While the model corrects its answer. */
export const againText = (model: string, round: number, of: number, problems: string[], seconds: number): string =>
  problems.length === 1 && problems[0].includes('not offered') ? `${problems[0]} ${model} is trying again (${round} of ${of}), ${seconds} s.` :
  `Qu found ${problems.length === 1 ? 'a mistake' : `${problems.length} mistakes`} in the answer. ${model} is correcting it (${round} of ${of}), ${seconds} s.`;

export function shortTime(s: number): string {
  if (s >= 10) return `${s.toFixed(0)} s`;
  if (s >= 1) return `${s.toFixed(1)} s`;
  if (s >= 0.01) return `${(s * 1000).toFixed(0)} ms`;
  return s >= 0.001 ? `${(s * 1000).toFixed(1)} ms` : 'less than 1 ms';
}

/** What the review window waits for. `at`: when the step began. */
export interface Wait { step: Step; at: number; thinking: boolean; soFar: string; again: { round: number; of: number; problems: string[] } | null }
export function waitingFor(w: Wait, s: { model: string; local: boolean }, now = Date.now()): string {
  const seconds = Math.max(0, Math.round((now - w.at) / 1000));
  if (w.step === 'measuring') return `Measuring how long the script takes, ${seconds} s.`;
  if (w.step === 'comparing') return `Running both versions to compare results and time, ${seconds} s.`;
  if (w.again) return againText(s.model, w.again.round, w.again.of, w.again.problems, seconds);
  return w.soFar ? `${s.model} is writing, ${seconds} s.` : waitingText(s, seconds, w.thinking);
}

/** The lines above a faster version: what was gained, and what to look at. */
export function fasterText(f: Faster): { result: string; note: string | null } {
  const n = f.old / Math.max(f.new, 1e-9);
  const times = n >= 10 ? n.toFixed(0) : n.toFixed(1);
  const notes = [
    f.open.length ? `Not compared: ${f.open.join(', ')}.` : '',
    f.gone.length ? `No longer there: ${f.gone.join(', ')}.` : '',
  ].filter(Boolean);
  return { result: `${shortTime(f.new)} instead of ${shortTime(f.old)}: ${times} times faster, with the same results (${f.same}).`, note: notes.join(' ') || null };
}

/** Names, types and sizes of the variables, one per line. Never the values:
 *  they are the user's data. */
export function variableList(all: { name: string; type: string; size?: string; system?: boolean }[]): string {
  const own = all.filter((v) => !v.system);
  const lines = own.slice(0, 80).map((v) => `${v.name}: ${v.type}${v.size ? `, ${v.size}` : ''}`);
  return own.length > 80 ? [...lines, `and ${own.length - 80} more`].join('\n') : lines.join('\n');
}

export interface Range { startLineNumber: number; startColumn: number; endLineNumber: number; endColumn: number }

/** Lines as the editor counts them, whatever ends them, and where each begins. */
function linesOf(file: string): { lines: string[]; starts: number[] } {
  const starts = [0];
  for (const m of file.matchAll(/\r\n|\r|\n/g)) starts.push(m.index! + m[0].length);
  return { lines: file.split(/\r\n|\r|\n/), starts };
}

/** Where new code goes: into the cursor's line when that is empty, else on a
 *  line of its own below it, as deep as it. `text` turns an answer into what is
 *  inserted at `range`. */
export function placeForCode(file: string, line: number, column: number): { before: string; after: string; range: Range; text: (answer: string) => string } {
  const { lines, starts } = linesOf(file);
  const n = Math.min(Math.max(line, 1), lines.length);
  const own = lines[n - 1];
  const empty = own.trim() === '';
  const col = empty ? Math.min(Math.max(column, 1), own.length + 1) : own.length + 1;
  const at = starts[n - 1] + col - 1;
  const indent = empty ? '' : /^[ \t]*/.exec(own)![0];
  return {
    before: file.slice(0, at) + (empty ? '' : `\n${indent}`),
    after: file.slice(at),
    range: { startLineNumber: n, startColumn: col, endLineNumber: n, endColumn: col },
    text: (answer) => planSnippetInsert(own, answer, col).text,
  };
}

/** The file before and after a selected piece. */
export function around(file: string, range: Range): { before: string; after: string } {
  const { starts } = linesOf(file);
  const offset = (l: number, c: number) => (starts[l - 1] ?? file.length) + c - 1;
  return { before: file.slice(0, offset(range.startLineNumber, range.startColumn)), after: file.slice(offset(range.endLineNumber, range.endColumn)) };
}

/** The turns to send with a new question: only those that got an answer. */
export function history(messages: { role: 'user' | 'assistant' | 'error'; text: string }[], question: string): Turn[] {
  const out: Turn[] = [];
  messages.forEach((m, i) => {
    const next = messages[i + 1];
    if (m.role === 'user' && next?.role === 'assistant' && next.text.trim()) {
      out.push({ role: 'user', text: m.text }, { role: 'assistant', text: next.text });
    }
  });
  return [...out, { role: 'user', text: question }];
}

/** A new entry for the list of services. The models are suggestions; "Check" lists the real ones. */
export function newService(kind: Kind, taken: string[], found?: FoundService): Service {
  const base = { ollama: 'ollama', openai: 'openai', anthropic: 'anthropic', compatible: 'service' }[kind];
  let id = base;
  for (let i = 2; taken.includes(id); i++) id = `${base}-${i}`;
  return {
    id,
    kind,
    name: found?.name ?? { ollama: 'Ollama', openai: 'OpenAI', anthropic: 'Anthropic', compatible: '' }[kind],
    url: found?.url ?? '',
    chatModel: found?.chatModel ?? { ollama: '', openai: 'gpt-6.2-sol', anthropic: 'claude-opus-5-6', compatible: '' }[kind],
    typingModel: found?.typingModel ?? { ollama: '', openai: 'gpt-6-luna', anthropic: 'claude-haiku-5-5', compatible: '' }[kind],
    keySaved: false, keyEnv: '', longestAnswer: null, context: null, waitSeconds: null, think: false, whileTyping: null,
  };
}

/** A corrected file with the line ends and the last empty line of the file
 *  before: a model answers with `\n` and without the end, whatever it got. */
export function likeBefore(before: string, after: string): string {
  let out = after.replace(/\r\n?/g, '\n');
  if (before.endsWith('\n') && !out.endsWith('\n')) out += '\n';
  return before.includes('\r\n') ? out.replace(/\n/g, '\r\n') : out;
}
