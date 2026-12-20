// The optional AI assistant: with the switch off none of its controls exist,
// with it on they do, the chip names the host, and the chip is a kill switch.
// Server-side render (this repo has no DOM test environment); Tauri `invoke`
// is replaced by a fake backend that mirrors the Rust commands.
import React from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import {
  AiAssistBar, AiAssistButton, AiController, AiEnableSwitch, AiMascot, AiStatusChip, FixWithAiButton, aiChipText,
  type AiStatus,
} from './aiGate';

type Cfg = { enabled: boolean; provider: 'local' | 'openai' | 'anthropic'; host: string | null };
function fakeBackend(initial: Cfg) {
  const cfg = { ...initial };
  const calls: string[] = [];
  const invoke = (async (cmd: string, args?: Record<string, any>) => {
    calls.push(cmd);
    if (cmd === 'get_llm_provider_config') return { ...cfg };
    if (cmd === 'set_ai_enabled') {
      cfg.enabled = !!args?.enabled;
      return { ...cfg };
    }
    throw new Error('unexpected ' + cmd);
  }) as never;
  return { invoke, calls, cfg };
}
const ANTHROPIC: Cfg = { enabled: true, provider: 'anthropic', host: 'api.anthropic.com' };
const noop = () => undefined;
const asyncNoop = async () => 'x';

function surfaces(enabled: boolean) {
  return renderToStaticMarkup(
    <div>
      <AiAssistButton enabled={enabled} hasSelection={false} pressed={false} onClick={noop} />
      <AiAssistBar enabled={enabled} open hasSelection={false} instruction="" onInstruction={noop} onSubmit={noop} onClose={noop} />
      <FixWithAiButton enabled={enabled} onClick={noop} />
      <AiMascot enabled={enabled} onAsk={asyncNoop} theme="dark" />
    </div>,
  );
}

describe('AI surfaces follow the master switch', () => {
  it('shows none of the AI controls while off', () => {
    const html = surfaces(false);
    expect(html).not.toContain('Fix with AI');
    expect(html).not.toContain('AI Assist');
    expect(html).not.toContain('Generate code');
    expect(html).not.toContain('Close AI assist bar');
    // the mascot's own markup is absent too: the whole output is an empty wrapper
    expect(html).toBe('<div></div>');
  });

  it('shows all of them while on (so the off assertions can fail)', () => {
    const html = surfaces(true);
    expect(html).toContain('Fix with AI');
    expect(html).toContain('AI Assist');
    expect(html).toContain('Close AI assist bar');
    expect(html).not.toBe('<div></div>');
    // the mascot contributes something beyond the three plain controls
    const without = renderToStaticMarkup(
      <div>
        <AiAssistButton enabled hasSelection={false} pressed={false} onClick={noop} />
        <AiAssistBar enabled open hasSelection={false} instruction="" onInstruction={noop} onSubmit={noop} onClose={noop} />
        <FixWithAiButton enabled onClick={noop} />
      </div>,
    );
    expect(html.length).toBeGreaterThan(without.length);
  });
});

describe('status chip', () => {
  it('names the provider and host, or just Local', () => {
    const s = (p: Partial<AiStatus>): AiStatus => ({ enabled: true, provider: 'local', host: null, ...p });
    expect(aiChipText(s({ provider: 'anthropic', host: 'api.anthropic.com' }))).toBe('AI: Anthropic -> api.anthropic.com');
    expect(aiChipText(s({ provider: 'openai', host: 'api.openai.com' }))).toBe('AI: OpenAI -> api.openai.com');
    expect(aiChipText(s({}))).toBe('AI: Local');
    expect(renderToStaticMarkup(<AiStatusChip status={s({ provider: 'anthropic', host: 'api.anthropic.com' })} onTurnOff={noop} />)).toContain(
      'AI: Anthropic -&gt; api.anthropic.com',
    );
  });

  it('is absent while AI is off', () => {
    expect(renderToStaticMarkup(<AiStatusChip status={{ enabled: false, provider: 'anthropic', host: 'api.anthropic.com' }} onTurnOff={noop} />)).toBe('');
  });

  it('clicking it turns AI off: status flips, the backend is told, the surfaces vanish', async () => {
    const be = fakeBackend(ANTHROPIC);
    const ai = new AiController(be.invoke);
    await ai.load();
    expect(ai.status).toEqual(ANTHROPIC);
    const chip = AiStatusChip({ status: ai.status, onTurnOff: () => void ai.setEnabled(false) }) as React.ReactElement<any>;
    expect(chip).not.toBeNull();
    const done = chip.props.onClick();
    expect(ai.status.enabled).toBe(false); // synchronous: no waiting on the backend
    await done;
    await new Promise((r) => setTimeout(r, 0));
    expect(be.calls).toContain('set_ai_enabled');
    expect(be.cfg.enabled).toBe(false);
    expect(surfaces(ai.status.enabled)).toBe('<div></div>');
    expect(renderToStaticMarkup(<AiStatusChip status={ai.status} onTurnOff={noop} />)).toBe('');
  });
});

describe('controller', () => {
  it('loads as off when the backend says off or cannot be reached', async () => {
    const off = new AiController(fakeBackend({ ...ANTHROPIC, enabled: false }).invoke);
    await off.load();
    expect(off.status.enabled).toBe(false);
    const broken = new AiController((async () => { throw new Error('no tauri'); }) as never);
    await broken.load();
    expect(broken.status.enabled).toBe(false);
  });

  it('discards a reply that arrives after AI was turned off, and passes one that does not', async () => {
    const be = fakeBackend(ANTHROPIC);
    const ai = new AiController(be.invoke);
    await ai.load();
    let release!: (v: string) => void;
    const pending = new Promise<string>((r) => (release = r));
    const guarded = ai.guard(pending);
    const settled = guarded.then(() => 'applied', (e) => String(e.message));
    await ai.setEnabled(false);
    release('late reply');
    expect(await settled).toMatch(/turned off/);
    // control: with AI left on, the same reply is applied
    await ai.setEnabled(true);
    expect(await ai.guard(Promise.resolve('fine'))).toBe('fine');
  });
});

describe('settings switch', () => {
  it('has the one clear switch and the privacy sentence, reflecting its state', () => {
    const off = renderToStaticMarkup(<AiEnableSwitch enabled={false} onChange={noop} />);
    expect(off).toContain('Enable AI assistant (off by default)');
    expect(off).toContain('leave this');
    expect(off).not.toContain('checked');
    expect(renderToStaticMarkup(<AiEnableSwitch enabled onChange={noop} />)).toContain('checked');
  });
});
