import React from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { AiController, AlreadyFast, Stopped, Suggester, againText, around, awayModel, fasterText, history, likeBefore, movedAway, newService, onThisPc, placeForCode, readLimit, suggestsHere, today, variableList, waitingFor, waitingText, type Model, type Task } from './ai';
import { AiQuestion, AiSettings, SentList, readable } from './AiSettings';
import { sent, settings, shown } from './ai.test-help';

const chat: Extract<Task, { task: 'chat' }> = { task: 'chat', turns: [{ role: 'user', text: 'hi' }], file: '', selection: '', error: '', variables: '' };
const tick = () => new Promise((r) => setTimeout(r, 0));

/** The other side: answers `ai_ask`, and lets a test send events. */
function backend(local: boolean) {
  const calls: { command: string; args: any }[] = [];
  let hear: (p: unknown) => void = () => undefined;
  const allowed = { yes: local };
  const b = { calls, allowed, changed: 0, seconds: 2, hold: null as Promise<void> | null, fail: null as string | null, say: (p: unknown) => hear(p) };
  const invoke = async (command: string, args?: any) => {
    calls.push({ command, args });
    if (command === 'ai_settings') return settings();
    if (command === 'ai_enable') return settings({ enabled: args.on });
    if (command === 'ai_measure') {
      if (b.hold) await b.hold;
      return { seconds: b.seconds, worth: b.seconds >= 0.1, times: 'line 3: 1.9 s' };
    }
    if (command === 'ai_ask') {
      if (b.hold) await b.hold;
      if (b.fail) throw b.fail; // Tauri rejects with a plain string
      if (!allowed.yes && !args.request.allow) return { state: 'confirm', sending: sent({ id: args.request.id }) };
      if (!allowed.yes && b.changed-- > 0) return { state: 'confirm', sending: sent({ id: args.request.id, body: { changed: true } }) };
      allowed.yes = true;
      return { state: 'started', service: 'Ollama', model: 'big', local };
    }
    return undefined;
  };
  const ai = new AiController(invoke as never, async (_n, f) => { hear = f; });
  return Object.assign(b, { ai, asks: () => calls.filter((c) => c.command === 'ai_ask') });
}
const end = (id: string, text: string) => ({ event: 'end', id, text, note: null, used: null, service: 'Ollama', model: 'big' });

describe('suggestions while typing', () => {
  const code = { prose: false, session: [] };
  const never = new AbortController().signal;
  const asked = (b: ReturnType<typeof backend>) => b.asks()[b.asks().length - 1].args.request;

  it('typing along a suggestion asks nobody again', async () => {
    const b = backend(true);
    const s = new Suggester(b.ai, () => undefined);
    const first = s.suggest('y = ', '\n', never, true, code);
    await tick();
    expect(asked(b)).toMatchObject({ task: 'complete', before: 'y = ', after: '\n', auto: true, prose: false });
    b.say(end(asked(b).id, 'sin(x)'));
    expect(await first).toBe('sin(x)');
    expect(await s.suggest('y = si', '\n', never, true, code)).toBe('n(x)');
    expect(await s.suggest('y = ', '\n', never, true, code)).toBe('sin(x)');
    expect(b.asks()).toHaveLength(1);
    void s.suggest('y = co', '\n', never, true, code);
    await tick();
    expect(b.asks()).toHaveLength(2);
  });

  it('the next key stops the request', async () => {
    const b = backend(true);
    const key = new AbortController();
    const errors: string[] = [];
    const run = new Suggester(b.ai, (e) => errors.push(e)).suggest('y = ', '', key.signal, true, code);
    await tick();
    key.abort();
    expect(await run).toBe('');
    expect(b.calls[b.calls.length - 1]).toEqual({ command: 'ai_stop', args: { id: asked(b).id } });
    expect(errors).toEqual([]);
  });

  it('a failure is said once and then left alone for a while; the keys still work', async () => {
    const b = backend(true);
    let now = 0;
    const errors: string[] = [];
    const s = new Suggester(b.ai, (e) => errors.push(e), () => now);
    b.fail = 'Ollama is not running.';
    expect(await s.suggest('a', '', never, true, code)).toBe('');
    expect(await s.suggest('ab', '', never, true, code)).toBe('');
    expect(errors).toEqual(['Ollama is not running. Suggestions while typing pause for 5 minutes.']);
    expect(b.asks()).toHaveLength(1);
    await s.suggest('abc', '', never, false, code);
    expect(errors[1]).toBe('Ollama is not running.');
    now = 6 * 60_000;
    await s.suggest('abcd', '', never, true, code);
    expect(b.asks()).toHaveLength(3);
  });

  it('the pause after a failure ends when the settings change', async () => {
    const b = backend(true);
    await b.ai.load();
    const s = new Suggester(b.ai, () => undefined, () => 0);
    b.fail = 'Ollama is not running.';
    await s.suggest('a', '', never, true, code);
    await s.suggest('ab', '', never, true, code);
    expect(b.asks()).toHaveLength(1);
    await b.ai.change('ai_save', {});
    await s.suggest('abc', '', never, true, code);
    expect(b.asks()).toHaveLength(2);
  });

  it('asked for with the keys, the question stays although it takes the keys from the editor', async () => {
    const b = backend(false);
    await b.ai.load();
    const editor = new AbortController();
    const s = new Suggester(b.ai, () => undefined);
    const first = s.suggest('y = ', '', editor.signal, false, code);
    await tick();
    expect(b.ai.getState().question).not.toBeNull();
    editor.abort();
    await tick();
    expect(b.ai.getState().question).not.toBeNull();
    b.ai.getState().question!.answer(true);
    await tick();
    b.say(end(asked(b).id, 'sin(x)'));
    expect(await first).toBe('sin(x)');
    const n = b.asks().length;
    expect(await s.suggest('y = ', '', never, false, code)).toBe('sin(x)');
    expect(b.asks()).toHaveLength(n);
  });

  it('says once how suggestions from a service elsewhere start', async () => {
    const b = backend(false);
    await b.ai.load();
    const said: string[] = [];
    const s = new Suggester(b.ai, (text, kind) => said.push(`${kind}: ${text}`));
    expect(await s.suggest('y = ', '', never, true, code)).toBe('');
    expect(await s.suggest('y = 1', '', never, true, code)).toBe('');
    expect(said).toHaveLength(1);
    expect(said[0]).toMatch(/^info: Suggestions from Ollama start when .*Ctrl\+Alt\+Space/);
  });

  it('never opens the question window by itself, and waits while the user waits for an answer', async () => {
    const other = backend(false);
    expect(await new Suggester(other.ai, () => undefined).suggest('a', '', never, true, code)).toBe('');
    expect(other.ai.getState().question).toBeNull();
    const b = backend(true);
    void b.ai.ask(chat).done.catch(() => undefined);
    await tick();
    expect(await new Suggester(b.ai, () => undefined).suggest('a', '', never, true, code)).toBe('');
    expect(b.asks()).toHaveLength(1);
  });

  it('knows which address is this PC', () => {
    expect(onThisPc({ kind: 'ollama', url: 'http://127.0.0.1:11434' })).toBe(true);
    expect(onThisPc({ kind: 'compatible', url: 'http://localhost:1234/v1' })).toBe(true);
    expect(onThisPc({ kind: 'compatible', url: 'https://localhost.example.com/v1' })).toBe(false);
    expect(onThisPc({ kind: 'openai', url: 'http://127.0.0.1' })).toBe(false);
    expect(onThisPc({ kind: 'ollama', url: 'nonsense' })).toBe(false);
  });
});

describe('asking', () => {
  it('collects the pieces and resolves with the final text', async () => {
    const b = backend(true);
    await b.ai.load();
    const seen: string[] = [];
    const run = b.ai.ask(chat, { onText: (t) => seen.push(t) });
    await tick();
    b.say({ event: 'text', id: run.id, text: 'one ' });
    b.say({ event: 'text', id: 'somebody else', text: 'NOT MINE' });
    b.say({ event: 'text', id: run.id, text: 'two' });
    b.say(end(run.id, 'one two'));
    expect(await run.done).toMatchObject({ text: 'one two', model: 'big' });
    expect(seen).toEqual(['one ', 'one two']);
    expect(b.asks()[0].args.request).toMatchObject({ id: run.id, task: 'chat', turns: chat.turns, allow: false, day: today() });
  });

  it('reports a failure as text, and a stop as a stop', async () => {
    const b = backend(true);
    const run = b.ai.ask(chat);
    await tick();
    b.say({ event: 'failed', id: run.id, error: 'No key.', stopped: false });
    await expect(run.done).rejects.toThrow('No key.');
    b.fail = 'AI is off - turn it on in Settings';
    await expect(b.ai.ask(chat).done).rejects.toThrow('AI is off');
    b.fail = null;
    const second = b.ai.ask(chat);
    await tick();
    second.stop();
    await expect(second.done).rejects.toBeInstanceOf(Stopped);
    expect(b.calls[b.calls.length - 1]).toEqual({ command: 'ai_stop', args: { id: second.id } });
    b.say(end(second.id, 'late')); // must not throw or resolve anything
  });

  it('a stop pressed before the request has started still stops it', async () => {
    const b = backend(true);
    let go!: () => void;
    b.hold = new Promise((r) => { go = r; });
    const run = b.ai.ask(chat);
    await tick();
    run.stop();
    await expect(run.done).rejects.toBeInstanceOf(Stopped);
    const stops = () => b.calls.filter((c) => c.command === 'ai_stop').length;
    const before = stops();
    go();
    await tick();
    expect(stops()).toBe(before + 1);
  });

  it('turning AI off ends everything at once', async () => {
    const b = backend(true);
    await b.ai.load();
    const run = b.ai.ask(chat);
    await tick();
    const off = b.ai.turn(false);
    expect(b.ai.on).toBe(false); // before the other side has answered
    await expect(run.done).rejects.toBeInstanceOf(Stopped);
    await off;
    expect(b.calls.some((c) => c.command === 'ai_enable' && c.args.on === false)).toBe(true);
  });
});

describe('before something goes to another computer', () => {
  it('asks, and sends only after the yes', async () => {
    const b = backend(false);
    const run = b.ai.ask(chat);
    await tick(); await tick();
    expect(b.ai.state.question?.sending.id).toBe(run.id);
    expect(b.asks().every((c) => c.args.request.allow === false)).toBe(true);
    b.ai.state.question!.answer(true);
    await tick();
    expect(b.asks()[b.asks().length - 1].args.request.allow).toBe(true);
    expect(b.ai.state.question).toBeNull();
    b.say(end(run.id, 'ok'));
    expect((await run.done).text).toBe('ok');
  });

  it('shows the new text when it has changed since the question, and sends only what was seen', async () => {
    const b = backend(false);
    b.changed = 1;
    const run = b.ai.ask(chat);
    await tick(); await tick();
    b.ai.state.question!.answer(true);
    await tick(); await tick();
    expect(b.ai.state.question?.sending.body).toEqual({ changed: true });
    expect(b.allowed.yes).toBe(false);
    b.ai.state.question!.answer(true);
    await tick(); await tick();
    expect([b.allowed.yes, b.ai.state.question]).toEqual([true, null]);
    b.say(end(run.id, 'ok'));
    await run.done;
  });

  it('sends nothing after a no, and closes the question on Stop or Off', async () => {
    for (const how of ['no', 'stop', 'off'] as const) {
      const b = backend(false);
      await b.ai.load();
      const run = b.ai.ask(chat);
      const ended = run.done.then(() => 'answered', (e) => (e instanceof Stopped ? 'stopped' : String(e)));
      await tick(); await tick();
      if (how === 'no') b.ai.state.question!.answer(false);
      if (how === 'stop') run.stop();
      if (how === 'off') void b.ai.turn(false);
      expect(await ended).toBe('stopped');
      await tick();
      expect(b.ai.state.question).toBeNull();
      expect(b.asks().some((c) => c.args.request.allow)).toBe(false);
    }
  });

  it('one question at a time, and one yes is enough for the service', async () => {
    const b = backend(false);
    const [x, y] = [b.ai.ask(chat), b.ai.ask(chat)];
    await tick(); await tick();
    expect(b.ai.state.question?.sending.id).toBe(x.id);
    b.ai.state.question!.answer(true);
    await tick(); await tick();
    expect(b.ai.state.question).toBeNull();
    b.say(end(x.id, '1')); b.say(end(y.id, '2'));
    expect([(await x.done).text, (await y.done).text]).toEqual(['1', '2']);
  });

  it('a quiet request never opens the window', async () => {
    const b = backend(false);
    await expect(b.ai.ask(chat, { quiet: true }).done).rejects.toBeInstanceOf(Stopped);
    expect(b.ai.state.question).toBeNull();
  });

  it('the window shows the address and the text with real line breaks', () => {
    const html = renderToStaticMarkup(<AiQuestion sending={sent({ leftOut: 1200 })} answer={() => undefined} />);
    expect(html).toContain('https://lab.example.com/v1/chat/completions');
    expect(html).toContain('x = 1\nprint');
    expect(html).toContain('1,200 lines');
    // a backslash the user wrote stays one
    expect(readable({ a: 'print "a\\n"\nx' })).toContain('print "a\\n"\nx');
  });
});

describe('small pieces', () => {
  it('sends the earlier turns that were answered', () => {
    const m = (role: 'user' | 'assistant' | 'error', text: string) => ({ role, text });
    expect(history([m('user', 'a'), m('assistant', 'b'), m('user', 'lost'), m('error', 'no net'), m('user', 'empty'), m('assistant', ' ')], 'now')).toEqual([
      { role: 'user', text: 'a' }, { role: 'assistant', text: 'b' }, { role: 'user', text: 'now' },
    ]);
  });
  it('a corrected file keeps its line ends', () => {
    expect(likeBefore('a\r\nb\r\n', 'a\nc')).toBe('a\r\nc\r\n');
    expect(likeBefore('a\nb', 'a\nc')).toBe('a\nc');
    expect(likeBefore('a\n', 'a\n')).toBe('a\n');
  });
  it('says why the first answer takes long, only for a model on this PC', () => {
    expect(waitingText({ model: 'm', local: true }, 3, false)).toBe('Waiting for m, 3 s.');
    expect(waitingText({ model: 'm', local: true }, 20, false)).toContain('being loaded');
    expect(waitingText({ model: 'm', local: false }, 20, false)).not.toContain('loaded');
    expect(waitingText({ model: 'm', local: true }, 20, true)).toBe('m is thinking, 20 s.');
  });
  it('a new service gets a free id', () => {
    expect(newService('openai', ['openai', 'openai-2']).id).toBe('openai-3');
    expect(newService('anthropic', [])).toMatchObject({ id: 'anthropic', chatModel: 'claude-opus-5-6', typingModel: 'claude-haiku-5-5' });
  });
  it('the day is the one on the wall', () => {
    expect(today(new Date(2026, 0, 5, 23, 59))).toBe('2026-01-05');
  });
});

describe('what stays on this PC', () => {
  const model = (id: string, away: string | null = null): Model => ({ id, label: '', context: null, fills: true, chats: true, thinks: false, away });
  it('a cloud model of Ollama does not, whatever its name', () => {
    const s = (typingModel: string) => ({ ...newService('ollama', []), url: 'http://127.0.0.1:11434', typingModel });
    expect(suggestsHere(s('qwen3:8b'), null)).toBe(true);
    expect(suggestsHere(s('gpt-oss:120b-cloud'), null)).toBe(false);
    expect(suggestsHere(s('mine'), [model('mine', 'ollama.com')])).toBe(false);
    expect(awayModel('glm-4.6:cloud', [])).toBe('ollama.com');
    // the name means nothing at another kind of server
    expect(suggestsHere({ ...s('my-cloud'), kind: 'compatible' }, null)).toBe(true);
  });
  it('a key and its variable belong to one address', () => {
    const s = (url: string) => ({ ...newService('compatible', []), url });
    expect(movedAway(s('https://one.example.com/v1'), s('https://two.example.com/v1'))).toBe(true);
    expect(movedAway(s('http://127.0.0.1:1/v1'), s('http://127.0.0.1:2/v1'))).toBe(true);
    expect(movedAway(s('https://one.example.com'), s('https://one.example.com/v1'))).toBe(false);
    expect(movedAway(newService('openai', []), newService('openai', []))).toBe(false);
  });
});

describe('settings window', () => {
  it('reads a limit as it is meant, or says that it does not', () => {
    expect(['', ' 100000 ', '100,000', '100.000', '1 500 000', '1’500’000'].map(readLimit)).toEqual([null, 100000, 100000, 100000, 1500000, 1500000]);
    // "1.5M" was once read as 15, and 0 as "no limit"
    for (const t of ['1.5M', '1.5', '100k', '0', '-5', '1,00', '1,000.000']) expect(readLimit(t), t).toBeUndefined();
  });
  it('a request and its correction are two entries', () => {
    const record = { tally: {}, today: 0, sent: [sent({ correction: 1, body: 'second' }), sent({ body: 'first' })] };
    const html = renderToStaticMarkup(<SentList record={record} first="x 1" />);
    expect(html.match(/aria-expanded="true"/g)).toHaveLength(1);
    expect(html).toContain('Question (correction 1)');
    expect(html).toContain('second');
    expect(html).not.toContain('first');
  });
  const render = async (s: ReturnType<typeof settings>) => {
    const ai = new AiController((async () => s) as never, async () => undefined);
    await ai.load();
    return renderToStaticMarkup(<AiSettings ai={ai} invoke={(async () => []) as never} onClose={() => undefined} />);
  };
  it('shows only the switch while AI is off', async () => {
    const html = await render(settings({ enabled: false }));
    expect(html).toContain('nothing is sent anywhere');
    for (const t of ['Services', 'Daily limit', 'What was sent']) expect(html).not.toContain(t);
  });
  it('shows the services, and a limit only when one is not on this PC', async () => {
    const local = await render(settings());
    expect(local).toContain('on this PC');
    expect(local).not.toContain('Daily limit');
    const both = await render(settings({ connections: [shown(), shown({ id: 'a', name: 'Anthropic', kind: 'anthropic', host: 'api.anthropic.com', local: false })] }));
    expect(both).toContain('Daily limit');
    expect(both).toContain('no key yet');
  });
});

describe('code for a place in the file', () => {
  const put = (file: string, line: number, column: number, answer: string) => {
    const p = placeForCode(file, line, column);
    expect(p.range.startLineNumber).toBe(line);
    // What Qu checks is what the file will be.
    const whole = p.before + answer + p.after;
    const lines = file.split('\n');
    const own = lines[line - 1];
    const cr = own.endsWith('\r') ? '\r' : '';
    lines[line - 1] = own.slice(0, p.range.startColumn - 1) + p.text(answer) + own.slice(p.range.startColumn - 1, own.length - cr.length) + cr;
    return { whole, inserted: lines.join('\n') };
  };
  it('goes into an empty line, and below a line with code', () => {
    expect(put('a = 1\n\nb = 2', 2, 1, 'c = 3')).toEqual({ whole: 'a = 1\nc = 3\nb = 2', inserted: 'a = 1\nc = 3\nb = 2' });
    expect(put('a = 1\nplot(a)\nb = 2', 2, 4, 'c = 3').whole).toBe('a = 1\nplot(a)\nc = 3\nb = 2');
    expect(put('if a\n    b = 1\nend', 2, 6, 'c = 3').inserted).toBe('if a\n    b = 1\n    c = 3\nend');
    expect(put('', 1, 1, 'c = 3').whole).toBe('c = 3');
  });
  it('is as deep as its place in every line, and not deeper', () => {
    const want = 'if a\n    b = 1\n    c = 2\nend';
    expect(put('if a\n    \nend', 2, 5, 'b = 1\nc = 2').inserted).toBe(want);
    expect(put('if a\n    \nend', 2, 5, '    b = 1\n    c = 2').inserted).toBe(want);
    expect(put('if a\n    b = 1\nend', 2, 3, '    c = 2').inserted).toBe(want);
  });
  it('counts lines as the editor does, whatever ends them', () => {
    const p = placeForCode('a = 1\rb = 2\rc = 3', 2, 1);
    expect([p.before, p.after]).toEqual(['a = 1\rb = 2\n', '\rc = 3']);
    expect(around('a\rb\r\nc\nd', { startLineNumber: 2, startColumn: 1, endLineNumber: 3, endColumn: 2 })).toEqual({ before: 'a\r', after: '\nd' });
  });
  it('keeps Windows line ends apart from the code', () => {
    const p = placeForCode('a = 1\r\nb = 2\r\n', 1, 3);
    expect([p.before, p.after, p.range.startColumn]).toEqual(['a = 1\n', '\r\nb = 2\r\n', 6]);
  });
  it('splits a file around a selection', () => {
    expect(around('ab\ncdef\ng', { startLineNumber: 2, startColumn: 2, endLineNumber: 3, endColumn: 1 })).toEqual({ before: 'ab\nc', after: 'g' });
  });
});

describe('what goes along with a question', () => {
  it('names and sizes of variables, never values', () => {
    const v = (name: string, system = false) => ({ name, type: 'vector', size: '3 x 1', value: '[1, 2, 3]', system });
    expect(variableList([v('x'), v('pi', true), { name: 'n', type: 'number' }])).toBe('x: vector, 3 x 1\nn: number');
    expect(variableList(Array.from({ length: 90 }, (_, i) => v(`v${i}`))).split('\n').slice(-1)).toEqual(['and 10 more']);
  });
});

describe('an answer that is corrected', () => {
  it('starts again from nothing and says why', async () => {
    const b = backend(true);
    const { ai } = b;
    await ai.load();
    const seen: unknown[] = [];
    const run = ai.ask(chat, { onText: (t) => seen.push(t), onAgain: (round, of, problems) => seen.push([round, of, problems]) });
    await tick();
    await tick();
    b.say({ event: 'text', id: run.id, text: 'wrong' });
    b.say({ event: 'again', id: run.id, round: 1, of: 2, problems: ['line 1: no'] });
    b.say({ event: 'text', id: run.id, text: 'right' });
    b.say({ event: 'end', id: run.id, text: 'right', note: null, used: null, service: 's', model: 'm' });
    expect((await run.done).text).toBe('right');
    expect(seen).toEqual(['wrong', [1, 2, ['line 1: no']], 'right']);
    expect(againText('qwen', 1, 2, ['x'], 4)).toBe('Qu found a mistake in the answer. qwen is correcting it (1 of 2), 4 s.');
    expect(againText('qwen', 2, 2, ['x', 'y'], 0)).toContain('found 2 mistakes');
  });
});

describe('make faster', () => {
  const task: Task = { task: 'optimise', file: 'x = 1', path: 'D:/a.qu' };

  it('measures first, asks with the times, and says each step', async () => {
    const b = backend(true);
    const seen: unknown[] = [];
    const run = b.ai.ask(task, { onStep: (s) => seen.push(s) });
    for (let i = 0; i < 4; i++) await tick();
    expect(b.calls.map((c) => c.command)).toEqual(['ai_measure', 'ai_ask']);
    expect(b.calls[0].args).toEqual({ id: run.id, file: 'x = 1', path: 'D:/a.qu' });
    expect(b.calls[1].args.request).toMatchObject({ id: run.id, task: 'optimise', times: 'line 3: 1.9 s', seconds: 2 });
    b.say({ event: 'comparing', id: run.id });
    b.say(end(run.id, 'y'));
    await run.done;
    expect(seen).toEqual(['measuring', 'asking', 'comparing']);
  });

  it('measures once, also when the user is asked before it is sent', async () => {
    const b = backend(false);
    const run = b.ai.ask(task);
    for (let i = 0; i < 6; i++) await tick();
    b.ai.getState().question!.answer(true);
    for (let i = 0; i < 4; i++) await tick();
    expect(b.calls.filter((c) => c.command === 'ai_measure')).toHaveLength(1);
    b.say(end(run.id, 'y'));
    await run.done;
  });

  it('sends nothing when there is nothing to gain, or after Stop', async () => {
    const b = backend(true);
    b.seconds = 0.04;
    const e = await b.ai.ask(task).done.catch((x) => x);
    expect(e).toBeInstanceOf(AlreadyFast);
    expect(e.message).toBe('The script takes 40 ms: there is nothing to gain.');

    let go = () => undefined as void;
    b.seconds = 2;
    b.hold = new Promise((r) => { go = r; });
    const run = b.ai.ask(task);
    const stopped = run.done.catch((x) => x);
    for (let i = 0; i < 3; i++) await tick();
    run.stop();
    go();
    for (let i = 0; i < 4; i++) await tick();
    expect(await stopped).toBeInstanceOf(Stopped);
    expect(b.calls.some((c) => c.command === 'ai_stop' && c.args.id === run.id)).toBe(true);
    expect(b.asks()).toHaveLength(0);
  });

  it('says what it waits for and what was gained', () => {
    const w = { step: 'measuring' as const, at: 1000, thinking: false, soFar: '', again: null };
    const s = { model: 'qwen', local: false };
    expect(waitingFor(w, s, 4000)).toBe('Measuring how long the script takes, 3 s.');
    expect(waitingFor({ ...w, step: 'comparing' }, s, 4000)).toBe('Running both versions to compare results and time, 3 s.');
    expect(waitingFor({ ...w, step: 'asking' }, s, 4000)).toBe('Waiting for qwen, 3 s.');
    const again = { round: 1, of: 2, problems: ['The model\'s version gives other results, so it is not offered. m: 2, was 1.'] };
    expect(waitingFor({ ...w, step: 'asking', again }, s, 4000)).toBe('The model\'s version gives other results, so it is not offered. m: 2, was 1. qwen is trying again (1 of 2), 3 s.');
    expect(fasterText({ text: '', old: 12.3, new: 0.41, same: '4 variables', open: [], gone: [] })).toEqual({ result: '410 ms instead of 12 s: 30 times faster, with the same results (4 variables).', note: null });
    expect(fasterText({ text: '', old: 0.255, new: 0.00164, same: '1 file', open: [], gone: [] }).result).toContain('1.6 ms instead of 255 ms: 155 times');
    expect(fasterText({ text: '', old: 1, new: 0.4, same: '1 file', open: ['t (it changes from run to run)'], gone: ['k'] }).note)
      .toBe('Not compared: t (it changes from run to run). No longer there: k.');
  });
});
