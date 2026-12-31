import React from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { ChoiceDialog } from './ChoiceDialog';

describe('ChoiceDialog', () => {
  it('shows every choice in order, so closing a tab offers Save', () => {
    const html = renderToStaticMarkup(
      <ChoiceDialog
        message={'"a.qu" has unsaved changes.'}
        choices={[{ value: 'cancel', label: 'Cancel' }, { value: 'discard', label: 'Discard', look: 'danger' }, { value: 'save', label: 'Save', look: 'primary' }]}
        escape="cancel"
        focus="save"
        onChoose={() => undefined}
      />,
    );
    expect([...html.matchAll(/data-choice="(\w+)"/g)].map((m) => m[1])).toEqual(['cancel', 'discard', 'save']);
    expect(html).toContain('is-danger');
  });
});
