import React from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { beforeEach, describe, expect, it, vi } from 'vitest';

// The editor stands in as its text plus a handle on `onChange`: that is all a
// panel needs from it, and Monaco cannot load in a node test run.
const editor: { onChange?: (value: string) => void; value?: string } = {};
vi.mock('@qu/ui-components', async () => ({
  // The helpers the panels run on first render are the real ones.
  ...(await vi.importActual<object>('../../qu-ui-components/src/utils/cn')),
  ...(await vi.importActual<object>('../../qu-ui-components/src/utils/scriptVars')),
  CodeEditor: (props: { value: string; onChange: (v: string) => void }) => {
    editor.value = props.value;
    editor.onChange = props.onChange;
    return null;
  },
  GuiDesigner: () => null,
  PlotViewer: () => null,
  mergeGenScript: (code: string) => code,
  reconcileCodeQu: (code: string) => code,
  requiredHandlerNames: () => [],
}));
vi.mock('./GuiPanel', () => ({ GuiPanel: () => null }));

const invoke = (async () => ({ success: true, output: '', data: [] })) as never;

beforeEach(() => {
  editor.onChange = undefined;
  editor.value = undefined;
  vi.stubGlobal('localStorage', { getItem: () => null, setItem: () => {}, removeItem: () => {} });
});

/** Mount, type, unmount, mount again: the typed text must still be there. */
function survivesRemount(mount: () => React.ReactElement, typed: string) {
  renderToStaticMarkup(mount());
  expect(editor.onChange).toBeDefined();
  editor.onChange!(typed);
  editor.value = undefined;
  renderToStaticMarkup(mount());
  expect(editor.value).toBe(typed);
}

describe('scripts typed into a panel survive leaving it', () => {
  it('SeriPlot script plotter', async () => {
    const { ScriptPlotPanel } = await import('./LiveSerialPlotPanel');
    survivesRemount(() => <ScriptPlotPanel theme="dark" invoke={invoke} />, 'print(1)  # mine');
  });
  it('Interactive', async () => {
    const { InteractiveModePanel } = await import('./InteractiveModePanel');
    survivesRemount(() => <InteractiveModePanel theme="dark" invoke={invoke} />, 'x = 1  # mine');
  });
  it('GUI designer handler code, before the form has any file', async () => {
    const { GuiDesignerPanel } = await import('./GuiDesignerPanel');
    survivesRemount(
      () => <GuiDesignerPanel theme="dark" invoke={invoke} initialMode="code" />,
      'function on_click()\nend function',
    );
  });
});
