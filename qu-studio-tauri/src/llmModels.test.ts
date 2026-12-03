import { describe, expect, it } from 'vitest';
import { BUILTIN_OPENAI_MODELS, buildModelOptions, modelStatusText } from './llmModels';

describe('buildModelOptions', () => {
  it('falls back to the built-ins when nothing was detected', () => {
    expect(buildModelOptions(null, BUILTIN_OPENAI_MODELS, 'gpt-6-luna').map((o) => o.id)).toEqual([
      'gpt-6-luna', 'gpt-6.2-sol', 'gpt-6.2-astra',
    ]);
    expect(buildModelOptions([], BUILTIN_OPENAI_MODELS, 'gpt-6-luna')).toHaveLength(3);
  });

  it('uses the detected order and display names, dropping duplicates', () => {
    const o = buildModelOptions(
      [{ id: 'b', displayName: 'Bee' }, { id: 'a' }, { id: 'b' }],
      BUILTIN_OPENAI_MODELS,
      'a',
    );
    expect(o).toEqual([{ id: 'b', label: 'Bee' }, { id: 'a', label: undefined }]);
  });

  it('never hides a model the user typed', () => {
    const o = buildModelOptions([{ id: 'x' }], BUILTIN_OPENAI_MODELS, ' my-custom ');
    expect(o.map((m) => m.id)).toEqual(['x', 'my-custom']);
    const f = buildModelOptions(null, BUILTIN_OPENAI_MODELS, 'my-custom');
    expect(f.map((m) => m.id)).toContain('my-custom');
  });

  it('ignores an empty current value', () => {
    expect(buildModelOptions([{ id: 'x' }], [], '  ')).toHaveLength(1);
  });
});

describe('modelStatusText', () => {
  it('is honest per state', () => {
    expect(modelStatusText({ status: 'ok', count: 12 })).toBe('12 models found');
    expect(modelStatusText({ status: 'ok', count: 1 })).toBe('1 model found');
    expect(modelStatusText({ status: 'failed', detail: 'x' })).toContain('showing built-in suggestions');
    expect(modelStatusText({ status: 'idle' })).toContain('built-in');
  });
});
