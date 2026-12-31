import React from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';

// Monaco cannot load in a node test run.
vi.mock('@qu/ui-components', async () => ({
  ...(await vi.importActual<object>('../../qu-ui-components/src/utils/cn')),
  ...(await vi.importActual<object>('../../qu-ui-components/src/utils/scriptVars')),
  CodeEditor: () => null,
  FigureViewer: () => null,
}));
vi.mock('./FilterDesigner', () => ({ FilterDesigner: () => null }));

import { DspWorkbenchPanel, runSpectrum } from './DspWorkbenchPanel';
import { FigureViewer } from '../../qu-ui-components/src/components/FigureViewer';

describe('DSP Spectrum', () => {
  it('shows what the script printed, also after leaving the tab and coming back', async () => {
    const invoke = (async () => ({ success: true, error: null, output: 'Detected frequencies: 50 Hz\n', plots: [] })) as never;
    await runSpectrum(invoke, 'print("x")');
    const panel = () => renderToStaticMarkup(<DspWorkbenchPanel theme="dark" invoke={invoke} />);
    expect(panel()).toContain('Detected frequencies: 50 Hz');
    expect(panel()).toContain('Detected frequencies: 50 Hz');
  });

  it('is still running for someone who left the tab and came back', async () => {
    let finish: (r: object) => void = () => {};
    const invoke = (() => new Promise((resolve) => { finish = resolve; })) as never;
    const run = runSpectrum(invoke, 'sleep(9000)');
    const panel = () => renderToStaticMarkup(<DspWorkbenchPanel theme="dark" invoke={invoke} />);
    expect(panel()).toContain('Running…');
    expect(panel()).not.toContain('Detected frequencies');
    finish({ success: true, error: null, output: '', plots: [] });
    await run;
    expect(panel()).not.toContain('Running…');
  });
});

describe('Figures panel after a run', () => {
  const image = 'data:image/svg+xml;base64,PHN2Zy8+';

  it('lists each report with Open and Print', () => {
    const html = renderToStaticMarkup(
      <FigureViewer images={[]} reports={['C:\\work\\result.html']} onOpenReport={() => {}} onPrintReport={() => {}} />,
    );
    expect(html).toContain('>result.html<');
    expect(html).toContain('>Open</button>');
    expect(html).toContain('>Print</button>');
  });

  it('says to press Run after the look was changed, and only then', () => {
    const view = (lookHint: boolean) =>
      renderToStaticMarkup(<FigureViewer images={[image]} onLookChange={() => {}} lookHint={lookHint} />);
    expect(view(true)).toContain('Press Run to redraw with this look.');
    expect(view(false)).not.toContain('Press Run');
  });
});
