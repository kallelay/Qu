// The AI controls: none of them exists while AI is off.
import React from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { AiAssistBar, AiAssistButton, AiMascot, AiStatusChip, FixWithAiButton } from './aiGate';
import { shown } from './ai.test-help';

const noop = () => undefined;
const surfaces = (enabled: boolean) => renderToStaticMarkup(
  <div>
    <AiAssistButton enabled={enabled} hasSelection={false} pressed={false} onClick={noop} />
    <AiAssistBar enabled={enabled} open hasSelection={false} instruction="" onInstruction={noop} onSubmit={noop} onQuick={noop} onClose={noop} />
    <FixWithAiButton enabled={enabled} onClick={noop} />
    <AiMascot enabled={enabled} onAsk={() => ({ done: Promise.resolve({ text: '', note: null }), stop: noop })} />
    <AiStatusChip enabled={enabled} service={shown()} onTurnOff={noop} />
  </div>,
);

describe('AI controls follow the switch', () => {
  it('shows none of them while off', () => {
    expect(surfaces(false)).toBe('<div></div>');
  });
  it('shows all of them while on, so the check above can fail', () => {
    const html = surfaces(true);
    for (const text of ['Fix with AI', 'AI Assist', 'Close AI assist bar', 'Open Qu-bot', 'AI: Ollama (this PC)']) expect(html).toContain(text);
  });
  it('the bar offers what needs no description, for the file or the selection', () => {
    const bar = (hasSelection: boolean) => renderToStaticMarkup(<AiAssistBar enabled open hasSelection={hasSelection} instruction="" onInstruction={noop} onSubmit={noop} onQuick={noop} onClose={noop} />);
    for (const text of ['for the file', 'Explain', 'Add comments', 'Write tests']) expect(bar(false)).toContain(text);
    expect(bar(true)).toContain('Change the selection');
    expect(bar(true)).not.toContain('for the file');
  });
  it('the chip names where requests go', () => {
    const chip = (s: ReturnType<typeof shown> | null) => renderToStaticMarkup(<AiStatusChip enabled service={s} onTurnOff={noop} />);
    expect(chip(shown({ name: 'Anthropic', host: 'api.anthropic.com', local: false }))).toContain('AI: Anthropic (api.anthropic.com)');
    expect(chip(null)).toContain('no service yet');
  });
});
