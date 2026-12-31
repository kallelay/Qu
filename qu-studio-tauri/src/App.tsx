import React, { useState, useEffect, useCallback, useMemo, useRef } from 'react';
import { CodeEditor, scanOutline, scanCallGraph, parseErrorLocation } from '@qu/ui-components';
import { disposeTabModels, newModelKey, samePath, decideReload } from '@qu/ui-components';
import { readRecovery, writeRecovery, recoveryKey, placeRecovered, claimWindow, liveWindows } from '@qu/ui-components';
import type { RecoveryRecord } from '@qu/ui-components';
import { FigureViewer, readFigureLook, setFigureLook, insertPlotCode, buildFigureFiles, exportFileName, loadFigureCall } from '@qu/ui-components';
import type { FigureLook, FigureExportFormat } from '@qu/ui-components';
import { FileTree } from '@qu/ui-components';
import type { FileNode, RunCellPayload, RunSelectionPayload } from '@qu/ui-components';
import { Terminal } from '@qu/ui-components';
import { VersionHistoryPanel } from '@qu/ui-components';
import { HelpBrowser } from '@qu/ui-components';
import { VariableExplorer } from '@qu/ui-components';
import { Panel } from '@qu/ui-components';
import { ThemeToggle } from '@qu/ui-components';
import { useTheme } from '@qu/ui-components';
import { AiDiffModal } from '@qu/ui-components';
import { TabBar } from '@qu/ui-components';
import { CommandPalette } from '@qu/ui-components';
import type { Command as PaletteCommand } from '@qu/ui-components';
import { useIDEStore } from '@qu/ui-components';
import type { FileTab } from '@qu/ui-components';
import { parseCells, getPrefixSource } from '@qu/ui-components';
import { classifyStat, confirmChange, hasLocalEdits } from '@qu/ui-components';
import type { DiskStat, DiskBaseline } from '@qu/ui-components';
import { SvgViewer, PdfViewer, DropOverlay, ToastStack } from '@qu/ui-components';
import type { ToastItem } from '@qu/ui-components';
import { normalizePath, baseName, classifyPath, routeDroppedPaths, sizeRefusal } from '@qu/ui-components';
import {
  Play, Square, Save, FolderOpen, FilePlus, Download, Upload,
  Bug, RotateCcw, Maximize2, Minimize2, ChevronRight, ChevronDown,
  X, Check, AlertCircle, Loader, BarChart3, Activity, Cpu,
  Database, Network, AudioWaveform, Binary, Settings, Search,
  GitBranch, Terminal as TerminalIcon, FileCode, Layers, Folder,
  Sparkles, Wand2, Command as CommandIcon, SlidersHorizontal, Box, ScatterChart, Radio, LayoutGrid,
  History, BookOpen, Repeat, Grid3x3, Copy
} from 'lucide-react';
import type { LucideIcon } from 'lucide-react';

import DOMPurify from 'dompurify';
import { cn } from '@qu/ui-components';

/** Resolves `catalogMeta`'s icon NAMES to real lucide components. Kept here
 *  rather than in `catalogMeta.ts` so that file stays plain data (no JSX,
 *  unit-testable on its own). */

/** A report a run wrote: the file, and its markup for printing. */
interface RunReport {
  path: string;
  html: string;
}

/** The printable innards of a report document: its `<head>` styles plus its
 *  `<body>`.
 *
 *  A report is a complete HTML document, so injecting it whole would nest
 *  `<html>`/`<head>` inside a div -- the browser discards those tags and
 *  the report prints unstyled, which looks like the report builder emitting
 *  no CSS rather than this function throwing it away. */
function reportBodyForPrint(html: string): string {
  try {
    const doc = new DOMParser().parseFromString(html, 'text/html');
    const styles = Array.from(doc.head.querySelectorAll('style'))
      .map((s) => printOnly(s.outerHTML))
      .join('\n');
    // The body goes in through dangerouslySetInnerHTML, where an event-handler
    // attribute (`<img onerror=...>`) would run. A report is built from script
    // data, which can come from an untrusted file, so it is sanitised first.
    return styles + DOMPurify.sanitize(doc.body.innerHTML);
  } catch {
    // Better to print the raw markup than nothing at all.
    return html;
  }
}
const CATEGORY_ICONS: Record<string, LucideIcon> = {
  AudioWaveform, Radio, Network, BarChart3, Layers, Binary, Activity, Cpu, Database, Sparkles, FileCode,
};
import { InteractiveModePanel } from './InteractiveModePanel';
import { ChoiceDialog, type Choice } from './ChoiceDialog';
import { missingFromTree } from './treeFiles';
import { resolveTabClose, resolveWindowClose, type UnsavedAnswer, type UnsavedHost } from './unsaved';
import { LiveSerialPlotPanel } from './LiveSerialPlotPanel';
import { GuiDesignerPanel } from './GuiDesignerPanel';
import { DspWorkbenchPanel } from './DspWorkbenchPanel';
import {
  appendLines, countNewlines, droppedNotice, EMPTY_TERMINAL, exportRequest, nextFigures, NO_FIGURES, padToLine,
  printOnly, runOptions, shownFigures, splitOutput,
} from './runOutput';
import type { RunKind, SessionFigures, TerminalState } from './runOutput';
import { LoopPanel } from './LoopPanel';
import { CurveFitPanel } from './CurveFitPanel';
import { Spline } from 'lucide-react';
import { LinAlgPanel } from './LinAlgPanel';
import { MlLabPanel } from './MlLabPanel';
import { signalVariables } from './filterDesign';
import { AiQuestion, AiSettings } from './AiSettings';
import { askQu, toDiagnostics } from './editorHelp';
import type { AskEditorHelp, QuDiagnostic } from '@qu/ui-components';
import { maySumInPalette, useQuickSum, type Quick } from './quickSum';
import { AiController, AlreadyFast, Stopped, Suggester, around, errorText, fasterText, history, likeBefore, place, placeForCode, useAi, variableList, waitingFor, waitingText, type Faster, type Running, type Step, type Task } from './ai';
import { ScriptReview, countFindings, placeOf, rangeOf, type ReviewAnswer, type ScriptReviewState } from './ScriptReview';
import { AiStatusChip, AiAssistButton, AiAssistBar, FixWithAiButton, AiMascot, type QuickTask } from './aiGate';
import { groupCatalog, catalogTitle, CATEGORY_ICON, type CatalogCategory } from './catalogMeta';
// MathJax is vendored under `public/vendor/mathjax/` and served from the
// app's own origin, never a CDN -- `report_builder`'s own MathJax option
// emits a jsdelivr tag whose doc comment reads "Needs the network", which
// is wrong for a desktop app and would print raw TeX offline.
//
// In `public/` rather than imported: Vite copies that directory verbatim,
// whereas importing the 1.2 MB minified bundle puts it through the dev
// transform pipeline and froze the page hard enough that `1+1` in the
// console timed out.
const MATHJAX_URL = '/vendor/mathjax/tex-mml-chtml.js';

// How often the active file is re-checked against disk while the Studio
// window has focus. Slow on purpose: the check that actually matters is
// the one fired by the `focus` event (you alt-tab back from the editor
// that just changed the file), and this interval only covers the case
// where the file changes while Studio is already the foreground window --
// a build step, a `git checkout` in a side terminal. A tighter loop would
// buy nothing a human could perceive and would stat on every tick.
const DISK_POLL_MS = 3000;
type EditRange = { startLineNumber: number; startColumn: number; endLineNumber: number; endColumn: number };
// Tauri invoke
const invoke = async <T,>(command: string, args: Record<string, any> = {}): Promise<T> => {
  try {
    const { invoke: tauriInvoke } = await import('@tauri-apps/api/tauri');
    return await tauriInvoke<T>(command, args);
  } catch (error) {
    console.error('Tauri invoke error:', error);
    throw error;
  }
};

// Native "open folder" dialog. Dynamically imported (mirrors `invoke` above)
// so this module still loads fine outside a real Tauri window (e.g. a plain
// browser tab during `npm run dev`), where `window.__TAURI_IPC__` is absent.
const openFolderDialog = async (): Promise<string | null> => {
  const { open } = await import('@tauri-apps/api/dialog');
  const selection = await open({ directory: true, multiple: false });
  if (Array.isArray(selection)) return selection[0] ?? null;
  return selection ?? null;
};

// Native "save as" dialog, for the unsaved/new-file case (no `currentFilePath`
// yet) -- mirrors `openFolderDialog` above (dynamic import so this module
// still loads in a plain browser tab during `npm run dev`).
const saveFileDialog = async (suggested = 'script.qu'): Promise<string | null> => {
  const { save } = await import('@tauri-apps/api/dialog');
  const selection = await save({
    filters: [{ name: 'Qu Script', extensions: ['qu'] }],
    defaultPath: suggested,
  });
  return selection ?? null;
};

// Mirrors the Rust `FileInfo` struct in src-tauri/src/main.rs.
interface FileInfo {
  name: string;
  is_dir: boolean;
  size: number | null;
  path: string;
}

// A real, on-disk example script from `catalog/` (see `get_examples_dir`
// in src-tauri/src/main.rs) -- distinct from the hardcoded in-app
// `SIGNAL_PROCESSING_EXAMPLES`/`ML_ALGORITHMS` template lists below.
// Clicking one REPLACES the whole editor buffer, same interaction as
// those hardcoded lists.
interface CatalogEntry {
  name: string;
  path: string;
}

// A short, reusable code fragment from `catalog/snippets/` -- named and
// described by its own `# @name: ...` / `# @desc: ...` header comment
// lines (stripped before insertion). Clicking one INSERTS at the cursor
// rather than replacing the buffer, since a snippet is meant to be
// dropped into code already being written.
interface SnippetEntry {
  name: string;
  desc: string;
  path: string;
}

const SNIPPET_NAME_RE = /^#\s*@name:\s*(.*)$/;
const SNIPPET_DESC_RE = /^#\s*@desc:\s*(.*)$/;

/** Strips a snippet file's `# @name:`/`# @desc:` header lines, returning
 *  the insertable body. Falls back to the raw text if the file has no
 *  such header (so a hand-added snippet without one still works). */
function stripSnippetHeader(source: string): string {
  const lines = source.split(/\r\n|\r|\n/);
  let start = 0;
  while (start < lines.length && (SNIPPET_NAME_RE.test(lines[start]) || SNIPPET_DESC_RE.test(lines[start]))) {
    start++;
  }
  return lines.slice(start).join('\n').replace(/^\n+/, '');
}

// Directory names to skip while recursively building the file tree --
// noisy/huge and never useful to browse from the IDE.
const SKIPPED_DIR_NAMES = new Set([
  'node_modules', 'target', '.git', 'dist', '.vscode', '.idea',
]);

// FileTree (from @qu/ui-components) expects the *entire* nested tree
// up front -- it has no lazy-loading hook of its own -- so "opening a
// folder" means walking it eagerly via repeated `list_directory` calls.
// Depth is capped defensively in case of unexpectedly deep/symlinked trees.
const MAX_TREE_DEPTH = 12;

/** Tab ids of catalog demos, which are copies without a file. */
const CATALOG_TAB = 'catalog:';

async function buildFileTree(dirPath: string, depth = 0): Promise<FileNode[]> {
  const entries = await invoke<FileInfo[]>('list_directory', { path: dirPath });

  const visible = entries.filter(e => !(e.is_dir && SKIPPED_DIR_NAMES.has(e.name)));
  visible.sort((a, b) => {
    if (a.is_dir !== b.is_dir) return a.is_dir ? -1 : 1;
    return a.name.localeCompare(b.name);
  });

  const nodes: FileNode[] = [];
  for (const entry of visible) {
    if (entry.is_dir) {
      const children = depth < MAX_TREE_DEPTH
        ? await buildFileTree(entry.path, depth + 1).catch(() => [])
        : [];
      nodes.push({
        id: entry.path,
        name: entry.name,
        type: 'folder',
        path: entry.path,
        children,
      });
    } else {
      nodes.push({
        id: entry.path,
        name: entry.name,
        type: 'file',
        path: entry.path,
      });
    }
  }
  return nodes;
}

// ============ Types ============

interface ExecutionState {
  isRunning: boolean;
  progress: number;
  error: string | null;
  elapsed_ms?: number;
}

// Mirrors the Rust ExecuteResponse struct in src-tauri/src/main.rs.
interface ExecuteResponse {
  success: boolean;
  output: string;
  error: string | null;
  elapsed_ms: number;
  // `data:image/svg+xml;base64,...` / `data:image/png;base64,...` URIs --
  // see `collect_plot_outputs` in src-tauri/src/main.rs for what produces
  // these (the auto-rendered final figure state, plus any files the script
  // itself wrote via explicit `savefig(...)` calls).
  plots: string[];
  // The script's final top-level variable bindings, from `--emit-vars` (see
  // `read_vars_output`/`VariableInfo` in src-tauri/src/main.rs). Empty when
  // the run produced none or the emitted file couldn't be read/parsed.
  variables: Variable[];
  // Raw HTML of any reports the run wrote, oldest first (see
  // `collect_report_outputs`). Markup rather than a data: URI because the
  // frontend injects its own BUNDLED MathJax before printing -- the report
  // builder's own MathJax option emits a CDN script tag whose doc comment
  // says "Needs the network", which is not a thing a desktop app can rely
  // on.
  reports: string[];
  // Only from `repl_run`: lines of output sent as events, the files behind
  // `reports`, and whether the interpreter ended with the run.
  output_lines?: number;
  report_paths?: string[];
  ended?: boolean;
  // The script's final `number`/`bool`/`vector`/`matrix` bindings as
  // UNTRUNCATED numeric data, from `--emit-data` (see
  // `read_data_output`/`PlotVar` in src-tauri/src/main.rs). This is what
  // Interactive Mode (`InteractiveModePanel.tsx`) actually plots -- the
  // `variables` field above is a display-only truncated preview, not real
  // data a chart could use.
  data: PlotVar[];
}

interface Variable {
  name: string;
  type: string;
  value: string;
  size?: string;
  system?: boolean;
}

// "Shared": one interpreter for the whole window -- Run in any file and
// the terminal prompt all see the same variables. "Per file": each file
// gets its own interpreter, and the prompt talks to the active file's.
type ReplMode = 'shared' | 'perFile';
const REPL_MODE_KEY = 'qu-studio.replMode';
function loadReplMode(): ReplMode {
  try {
    return localStorage.getItem(REPL_MODE_KEY) === 'perFile' ? 'perFile' : 'shared';
  } catch {
    return 'shared';
  }
}

// Mirrors the Rust `PlotVar` struct in src-tauri/src/main.rs. `shape` is
// `[rows, cols]`; `data` is that many numbers in qu-core's own column-major
// order for a `matrix`-typed binding (irrelevant for a `vector`, where
// `shape == [len, 1]`).
export interface PlotVar {
  name: string;
  type: string;
  shape: number[];
  /** `null` where a value is infinite or NaN -- JSON can't spell either, so
   *  `qu run --emit-data` writes them as null (and Qu's built-in `inf`/`nan`
   *  globals mean every run contains some). See `PlotVar.data`'s own comment
   *  in `src-tauri/src/main.rs`: typing this as plain `number[]` on the Rust
   *  side is what silently emptied every run's data and left Interactive Mode
   *  with nothing to plot. Plotly renders null as a gap, which is the honest
   *  rendering of a non-finite sample. */
  data: (number | null)[];
  /** A PREVIEW of a large variable: see `NumericVariable` in qu-ui-components. */
  truncated?: boolean;
  length?: number;
  stats?: { min: number | null; max: number | null; mean: number | null; count: number; missing: number };
  sample?: [number, number | null][];
}

interface Diagnostic {
  code: string;
  severity: 'error' | 'warning';
  message: string;
  line?: number;
  column?: number;
}

interface SignalProcessingTool {
  id: string;
  name: string;
  icon: React.ReactNode;
  description: string;
  template: string;
}

interface MLAlgorithm {
  id: string;
  name: string;
  category: 'supervised' | 'unsupervised' | 'neural';
  template: string;
}

// ============ Examples ============

const SIGNAL_PROCESSING_EXAMPLES: SignalProcessingTool[] = [
  {
    id: 'fft_analysis',
    name: 'FFT Analysis',
    icon: <AudioWaveform size={16} />,
    description: 'Frequency spectrum analysis',
    template: `# FFT Spectrum Analysis
Fs = 10000  # Sampling frequency
N = 4096    # Number of samples
t = 0 to (N-1)/Fs step 1/Fs

# Multi-tone signal
f1 = 50     # 50 Hz
f2 = 120    # 120 Hz
x = sin(2*pi*f1*t) + 0.5*sin(2*pi*f2*t)

# Compute FFT
X = abs(fft(x))
f = (0:length(X)-1) * Fs / N

# Plot time domain
subplot(2, 1, 1)
plot(t, x)
title('Time Domain Signal')
xlabel('Time (s)')

# Plot frequency domain. Indexing is 0-based and a slice includes both of
# its ends, so the one-sided spectrum (0 Hz up to just below Fs/2) is bins
# 0 to N/2-1 -- not 1 to N/2, which drops DC and runs one bin past Nyquist.
half = N/2 - 1
subplot(2, 1, 2)
plot(f[0:half], X[0:half])
title('Frequency Spectrum')
xlabel('Frequency (Hz)')
grid on

# The tones are the peaks of the one-sided spectrum (to the nearest bin,
# Fs/N = 2.44 Hz wide here).
pk = findpeaks(X[0:half], min_peak_height=max(X)*0.1)
print "FFT peaks at: {f[pk.locations]} Hz"`
  },
  {
    id: 'filter_design',
    name: 'Filter Design',
    icon: <Activity size={16} />,
    description: 'Butterworth lowpass filter',
    template: `# Butterworth Lowpass Filter Design
Fs = 1000    # Sampling rate
Fc = 100     # Cutoff frequency
N = 4        # Filter order

# Generate test signal (100 Hz + 300 Hz)
t = 0 to 1 step 1/Fs
x = sin(2*pi*100*t) + sin(2*pi*300*t)

# Design Butterworth filter
lp = butter(N, 'low', Fc, Fs)

# Apply filter
y = filtfilt(lp, x)

# Plot comparison
subplot(2, 1, 1)
plot(t[1:100], x[1:100])
title('Original Signal (100Hz + 300Hz)')

subplot(2, 1, 2)
plot(t[1:100], y[1:100])
title('Filtered Signal (100Hz only)')

# Frequency response
H = freqz(lp, 1024)
f = (0:1023) * (Fs/2) / 1023
figure()
plot(f, 20*log10(abs(H)))
title('Filter Frequency Response')
xlabel('Frequency (Hz)')
ylabel('Magnitude (dB)')
grid on`
  },
  {
    id: 'spectrogram',
    name: 'Spectrogram',
    icon: <Layers size={16} />,
    description: 'Time-frequency analysis',
    template: `# Spectrogram - Time-Frequency Analysis
Fs = 1000
t = 0 to 2 step 1/Fs

# Chirp signal (frequency increases over time). chirp's real signature is
# chirp(f0, f1, fs, n) -- NOT chirp(t, f0, t1, f1) -- so the sweep duration
# comes from the sample count (length(t)), not from a time vector argument.
# t[-1] (Python-style negative indexing) also isn't valid Qu; the last
# element of a vector is t[end] (or t[end-1], etc).
f0 = 10    # Start frequency
f1 = 200   # End frequency
x = chirp(f0, f1, Fs, length(t))

# Compute and plot the spectrogram. spectrogram(...) draws its own heatmap
# directly (there's no [S, f, time] = ... bracket-destructuring return --
# Qu doesn't support that syntax, and this builtin doesn't hand back S/f/time
# separately anyway), so just call it and label the axes.
#
# The arguments are spectrogram(x, nfft, hop, fs): the third is the HOP --
# how far the window advances per frame -- not the overlap. They are related
# by hop = nfft - overlap, so a 75% overlap of a 256-sample window is hop 64.
window_size = 256
hop = 64
s = spectrogram(x, window_size, hop, Fs)
title('Spectrogram')
xlabel('Time (s)')
ylabel('Frequency (Hz)')

# s.db is the frequency-by-time matrix in dB; s.freq and s.time are its axes.
print "Spectrogram computed: {length(x)} samples, chirp {f0}-{f1} Hz, {len(s.time)} frames x {len(s.freq)} bins"`
  },
  {
    id: 'convolution',
    name: 'Convolution',
    icon: <AudioWaveform size={16} />,
    description: 'Signal convolution & correlation',
    template: `# Convolution and Correlation
# Impulse response of a system
h = [1, 0.5, 0.25, 0.125, 0.0625]

# Input signal
n = 0 to 50
x = sin(2*pi*0.1*n) + 0.5*sin(2*pi*0.3*n)

# Convolution
y = conv(x, h)

# Plot
subplot(3, 1, 1)
stem(n, x)
title('Input Signal')

subplot(3, 1, 2)
stem(0:length(h)-1, h)
title('Impulse Response')

subplot(3, 1, 3)
stem(0:length(y)-1, y)
title('Output (Convolution)')

# Cross-correlation
r = xcorr(x, y)
figure()
plot(r)
title('Cross-Correlation')`
  }
];

const ML_ALGORITHMS: MLAlgorithm[] = [
  {
    id: 'linear_regression',
    name: 'Linear Regression',
    category: 'supervised',
    template: `# Linear Regression with Gradient Descent
# Generate synthetic data
N = 100
X = randn(N, 1) * 10
y = 2.5*X + 1.2 + randn(N, 1) * 2

# Add bias term. [ones(N,1), X] would just concatenate the two columns
# end-to-end into one length-2N vector (they're plain orientation-free
# vectors, not real (N,1) column matrices, until reshaped) -- reshape each
# explicitly first so hstack builds a genuine (N, 2) design matrix.
X_b = hstack(reshape(ones(N, 1), N, 1), reshape(X, N, 1))

# Gradient descent parameters
alpha = 0.01  # Learning rate
iterations = 1000
theta = zeros(2, 1)  # Parameters

# Cost function and gradient. Qu's mod is an infix operator ("i mod 100"),
# not a callable function -- mod(i, 100) is a parse error.
for i = 1:iterations
    predictions = X_b * theta
    errors = predictions - y
    gradient = (1/N) * X_b' * errors
    theta = theta - alpha * gradient

    if i mod 100 == 0
        cost = (1/(2*N)) * sum(errors.^2)
        print "Iteration {i}: Cost = {cost:.4f}"
    end
end

print "Final parameters: theta = {theta}"
# Qu indexing is 0-based: theta[0] is the intercept, theta[1] the slope.
print "Hypothesis: y = {theta[1]:.3f}*x + {theta[0]:.3f}"

# Plot results
scatter(X, y)
hold on
X_plot = min(X) to max(X) step 0.1
y_plot = theta[0] + theta[1] * X_plot
plot(X_plot, y_plot, color="red", linewidth=2)
legend('Data', 'Linear Fit')`
  },
  {
    id: 'kmeans',
    name: 'K-Means Clustering',
    category: 'unsupervised',
    template: `# K-Means Clustering
# Generate clustered data
N = 300
k = 3  # Number of clusters

# Create 3 clusters. Qu's matrix-literal grammar requires [...; ...] to sit
# on one line, so a multi-line literal here is a parse error -- build the
# stacked blocks with vstack instead (each randn(100,2)+[...] block is
# already a genuine (100,2) 2-D matrix, so vstack concatenates rows cleanly).
X = vstack(randn(100, 2) + [2, 2], randn(100, 2) + [-2, -2], randn(100, 2) + [2, -2])

# K-means algorithm. randi's real signature is randi(lo, hi, rows, cols)
# (both bounds inclusive) -- not randi(range, rows, cols) -- and indices
# are 0-based, so valid row indices into X run 0..N-1.
max_iters = 50
centroids = X[randi(0, N-1, k, 1), :]
# labels is a plain vector (zeros(N)), not an N-by-1 matrix (zeros(N, 1)):
# \`labels == j\` has to produce a mask that where() accepts.
labels = zeros(N)

for iter = 1:max_iters
    # Assign points to nearest centroid. min(x, [], dim) with a MATLAB-style
    # ignored-output ([~, labels] = ...) doesn't exist in Qu, and there's no
    # axis-aware argmin either -- so find each row's nearest centroid with a
    # plain per-row argmin loop (0-based row/column indices throughout).
    distances = zeros(N, k)
    for j = 0:k-1
        distances[:, j] = sqrt(sum((X - centroids[j, :]).^2, axis=1))
    end
    for i = 0:N-1
        labels[i] = argmin(distances[i, :])
    end

    # Update centroids. mean(m, dim) also only binds via the named axis=
    # keyword -- a positional second argument is silently ignored.
    new_centroids = zeros(k, 2)
    for j = 0:k-1
        cluster_points = X[where(labels == j), :]
        if size(cluster_points)[0] > 0
            new_centroids[j, :] = mean(cluster_points, axis=0)
        end
    end

    # Check convergence. Matrix == matrix comparison isn't supported yet,
    # so compare the total centroid shift instead of an elementwise mask.
    shift = sum(abs(centroids - new_centroids))
    if shift < 1e-9
        print "Converged at iteration {iter}"
        break
    end

    centroids = new_centroids
end

# Plot clusters. Each scatter call picks up the next color in the automatic
# per-series color cycle; label= names it for the legend.
for j = 0:k-1
    cluster = X[where(labels == j), :]
    scatter(cluster[:, 0], cluster[:, 1], label="Cluster {j+1}")
    hold on
    print "Cluster {j+1}: {size(cluster)[0]} points, centroid ({centroids[j, 0]:.2f}, {centroids[j, 1]:.2f})"
end

# Plot centroids
scatter(centroids[:, 0], centroids[:, 1], marker='x', color='black', markersize=15, label='Centroids')
title("K-Means Clustering (k={k})")
legend()`
  },
  {
    id: 'pca',
    name: 'Principal Component Analysis',
    category: 'unsupervised',
    template: `# Principal Component Analysis (PCA)
# Generate correlated data
N = 200
X1 = randn(N, 1)
X2 = 0.8*X1 + randn(N, 1) * 0.5
# X1/X2 are plain (orientation-free) vectors here, so [X1, X2]/hstack would
# just concatenate them end-to-end into one length-400 vector. reshape each
# into an explicit (N, 1) column matrix first so hstack builds a real (N, 2)
# data matrix instead.
X = hstack(reshape(X1, N, 1), reshape(X2, N, 1))

# Mean center. mean(X, axis=0) averages down each column, giving one mean
# per feature (mean(X, 1) would silently be ignored: axis only binds to the
# named axis=/dim= keyword, not a positional argument).
X_mean = mean(X, axis=0)
X_centered = X - X_mean

# Covariance matrix (Qu's cov(x, y) is pairwise-scalar only, so build the
# (d, d) covariance matrix directly: X_centered' * X_centered / (N - 1))
C = (X_centered' * X_centered) / (N - 1)

# Eigen decomposition
ed = eig(C)
eigvec = ed.vectors
eigval = ed.values

# Sort by eigenvalue (descending). Qu indexing is 0-based throughout, and
# argsort's returned permutation is already 0-based, so it feeds straight
# into fancy indexing with no offset.
idx = argsort(eigval, true)
sorted_vals = sort(eigval, true)
sorted_vecs = eigvec[:, idx]

# Principal components
PC1 = X_centered * sorted_vecs[:, 0]
PC2 = X_centered * sorted_vecs[:, 1]

# Explained variance
total_var = sum(sorted_vals)
explained = sorted_vals / total_var * 100

print "PCA Results:"
print "  PC1 explains: {explained[0]:.2f}%"
print "  PC2 explains: {explained[1]:.2f}%"
print "  Total: {sum(explained[0:2]):.2f}%"

# Plot
subplot(1, 2, 1)
scatter(X[:, 0], X[:, 1])
title('Original Data')
xlabel('X1')
ylabel('X2')
axis equal

subplot(1, 2, 2)
scatter(PC1, PC2)
title('PCA Transformed Data')
xlabel('PC1')
ylabel('PC2')
axis equal`
  },
  {
    id: 'neural_network',
    name: 'Neural Network',
    category: 'neural',
    template: `# Simple Neural Network for Classification
# Generate XOR-quadrant dataset. Qu's matrix-literal grammar needs [...; ...]
# on one line, so build the 4 stacked blocks with vstack instead (each
# randn(N/4,2)+[...] block is already a genuine 2-D matrix, so it stacks
# cleanly); the label blocks need an explicit reshape first since a plain
# ones(n,1)/zeros(n,1) is an orientation-free vector until reshaped, and
# vstack of those otherwise just concatenates them end-to-end.
N = 200
q = N/4
X = vstack(randn(q, 2) + [1, 1], randn(q, 2) + [-1, -1], randn(q, 2) + [1, -1], randn(q, 2) + [-1, 1])
y = vstack(reshape(ones(q, 1), q, 1), reshape(ones(q, 1), q, 1), reshape(zeros(q, 1), q, 1), reshape(zeros(q, 1), q, 1))

# Neural network parameters
input_size = 2
hidden_size = 8
output_size = 1

# Initialize weights (Xavier initialization). W2 is reshaped for the same
# orientation-free-vector reason as above: with output_size=1 it would
# otherwise silently fail to transpose (W2' below).
W1 = randn(input_size, hidden_size) * sqrt(2/input_size)
b1 = zeros(1, hidden_size)
W2 = reshape(randn(hidden_size, output_size), hidden_size, output_size) * sqrt(2/hidden_size)
b2 = zeros(1, output_size)

# Sigmoid activation. Qu has no anonymous-lambda syntax ("(x) -> expr" is
# reserved for the reshape operator) -- the real one-line function form is
# "name(x) := expr".
sigmoid(x) := 1 ./ (1 + exp(-x))
sigmoid_grad(x) := x .* (1 - x)

# Training parameters
alpha = 0.5
epochs = 5000

# Forward and backward pass
for epoch = 1:epochs
    # Forward pass
    z2 = X * W1 + b1
    a2 = sigmoid(z2)
    z3 = a2 * W2 + b2
    a3 = sigmoid(z3)

    # Backward pass. For a sigmoid output with binary cross-entropy loss,
    # dL/dz3 simplifies exactly to (a3 - y) -- the extra sigmoid_grad(a3)
    # factor the MSE-style formula would need doesn't belong here, and left
    # in it makes the gradient vanish badly on saturated units, so training
    # barely moves the loss at all.
    delta3 = (a3 - y)
    delta2 = (delta3 * W2') .* sigmoid_grad(a2)

    # Gradient descent. mean(m, dim) only binds via the named axis= keyword.
    W2 = W2 - alpha * (a2' * delta3) / N
    b2 = b2 - alpha * mean(delta3, axis=0)
    W1 = W1 - alpha * (X' * delta2) / N
    b1 = b1 - alpha * mean(delta2, axis=0)

    if epoch mod 500 == 0
        loss = -mean(y .* log(a3 + 1e-15) + (1-y) .* log(1-a3 + 1e-15))
        print "Epoch {epoch}: Loss = {loss:.4f}"
    end
end

# Predictions. A matrix built through matrix multiplication doesn't support
# comparison operators directly -- pull out the lone column as a plain
# vector first, and cast the resulting true/false mask back to 0/1 numbers
# before summing/averaging it.
z2 = X * W1 + b1
a2 = sigmoid(z2)
z3 = a2 * W2 + b2
y_pred = sigmoid(z3)
pred_class = cast(y_pred[:, 0] > 0.5, "vec")
matches = cast(abs(pred_class - y) < 0.5, "vec")
accuracy = mean(matches) * 100

print "Training complete! Accuracy: {accuracy:.2f}%"

# Plot the points coloured by the class the network predicts. scatter has
# no c= (colour-by-value) keyword, so draw one series per class instead.
is_one = where(pred_class > 0.5)
is_zero = where(pred_class < 0.5)
scatter(X[is_one, 0], X[is_one, 1], label='Predicted class 1')
hold on
scatter(X[is_zero, 0], X[is_zero, 1], label='Predicted class 0')
title("Neural Network Classification ({accuracy:.1f}% correct)")
xlabel('x1')
ylabel('x2')
legend()`
  }
];

// ============ Workspace modes ============

/** The top bar's mode row, as data. Seven near-identical buttons were
 *  written out by hand here as each tab landed, and they had already
 *  drifted apart in their hover/active colours -- a list is the cheapest
 *  guarantee that the eighth one matches. ORDER IS THE INFORMATION
 *  HIERARCHY of this bar, so it is deliberate rather than chronological:
 *  Code first (the thing you open the app to do), then the three
 *  authoring surfaces that generate Qu for you (DSP, Designer,
 *  Interactive), then ML's template library, then the two
 *  data-in/data-out tabs (SeriPlot, Files). It was previously the order
 *  the tabs happened to be built in. */
type ModeId = 'code' | 'dsp' | 'loop' | 'fit' | 'linalg' | 'ml' | 'files' | 'interactive' | 'seriplot' | 'designer';

const MODE_TABS: Array<{ id: ModeId; label: string; icon: LucideIcon }> = [
  { id: 'code', label: 'Code', icon: FileCode },
  { id: 'dsp', label: 'DSP', icon: AudioWaveform },
  { id: 'loop', label: 'Loop', icon: Repeat },
  { id: 'fit', label: 'Fit', icon: Spline },
  { id: 'linalg', label: 'Linear Algebra', icon: Grid3x3 },
  { id: 'designer', label: 'Designer', icon: LayoutGrid },
  { id: 'interactive', label: 'Interactive', icon: SlidersHorizontal },
  { id: 'ml', label: 'ML', icon: Network },
  { id: 'seriplot', label: 'SeriPlot', icon: Radio },
  { id: 'files', label: 'Files', icon: Folder },
];

// ============ Main App Component ============

function App() {
  const { resolvedTheme, toggleTheme } = useTheme();

  // State
  const [activeTab, setActiveTab] = useState<ModeId>('code');
  const [showVersionHistory, setShowVersionHistory] = useState(false);
  const [showHelpBrowser, setShowHelpBrowser] = useState(false);

  // ---- Multi-tab file model (ideStore, from @qu/ui-components) ----
  // Replaces the old single `code`/`currentFilePath` useState pair. `code`/
  // `currentFilePath` below are DERIVED from the active tab, not their own
  // state -- every former `setCode`/`setCurrentFilePath` call site now goes
  // through one of the store actions (`updateFileContent`, `openFile`,
  // `markFileSaved`, `newUntitledFile`) instead, so "which buffer am I
  // editing" has exactly one source of truth.
  const tabs = useIDEStore((s) => s.tabs);
  const activeFileId = useIDEStore((s) => s.activeFileId);
  const storeOpenFile = useIDEStore((s) => s.openFile);
  const storeCloseFile = useIDEStore((s) => s.closeFile);
  const updateFileContent = useIDEStore((s) => s.updateFileContent);
  const markFileSaved = useIDEStore((s) => s.markFileSaved);
  const newUntitledFile = useIDEStore((s) => s.newUntitledFile);
  const cycleActiveFile = useIDEStore((s) => s.cycleActiveFile);
  const setActiveFileId = useIDEStore((s) => s.setActiveFile);

  const currentTab: FileTab | null = tabs.find((t) => t.id === activeFileId) ?? null;
  // A viewer tab (svg/pdf) has no editable program text: `code` stays empty
  // so Run/Save/format paths can never treat a drawing as a script.
  const isViewerTab = currentTab?.kind === 'svg' || currentTab?.kind === 'pdf';
  const code = isViewerTab ? '' : currentTab?.content ?? '';
  // Sidebar outline: the same scan the editor's Ctrl+Shift+O list uses.
  const outline = useMemo(() => scanOutline(code), [code]);
  // Sidebar call graph: which of the file's functions each one calls.
  const callGraph = useMemo(() => scanCallGraph(code), [code]);
  const [revealLineRequest, setRevealLineRequest] = useState<{ line: number; token: number } | null>(null);
  // The line the last run failed on. Pinned to the exact text that was run
  // (`content`): one edit and the line number may no longer mean that line,
  // so the marker is simply not shown for any other text -- no separate
  // "clear on change" path to forget.
  const [runtimeError, setRuntimeError] = useState<{ fileId: string | null; content: string; line: number; message: string } | null>(null);
  const runtimeMarkers = useMemo(
    () =>
      runtimeError && runtimeError.fileId === activeFileId && runtimeError.content === code
        ? [{ line: runtimeError.line, message: runtimeError.message }]
        : [],
    [runtimeError, activeFileId, code]
  );
  // Problems and help as you type, from Qu's language server. Only for Qu
  // text -- the editor also shows .txt/.csv/.md tabs, where every line would
  // be a "syntax error".
  const helpPath = currentTab?.path ?? undefined;
  const sessionNames = useRef(new Set<string>());
  const checkSyntax = useCallback(
    async (source: string) => {
      try {
        const found = await askQu('check', source, 0, 0, helpPath);
        return toDiagnostics(found, sessionNames.current);
      } catch {
        // No language server: the parser that is part of Studio still answers.
        return invoke<QuDiagnostic[]>('check_syntax', { code: source });
      }
    },
    [helpPath]
  );
  const editorHelp = useCallback<AskEditorHelp>(
    (what, text, line, character) => askQu(what, text, line, character, helpPath),
    [helpPath]
  );
  // The Loop tab offers the active Qu buffer as a plant or controller.
  const loopEditorFile = useMemo(
    () => (currentTab && !isViewerTab && (!/\.[A-Za-z0-9]+$/.test(currentTab.name) || /\.qu$/i.test(currentTab.name)) ? { name: currentTab.name, code } : null),
    [currentTab, isViewerTab, code]
  );
  const isQuSource =!isViewerTab && (!currentTab || !/\.[A-Za-z0-9]+$/.test(currentTab.name) || /\.qu$/i.test(currentTab.name));

  const [replMode, setReplMode] = useState<ReplMode>(loadReplMode);
  useEffect(() => {
    try { localStorage.setItem(REPL_MODE_KEY, replMode); } catch { /* per-viewer convenience only */ }
  }, [replMode]);
  // Not by path or id: both change when an untitled tab is saved, and its
  // variables and figures must stay with it.
  const sessionOf = (tab: FileTab | null) => tab?.modelKey ?? 'shared';
  const sessionFor = (tab: FileTab | null) => (replMode === 'shared' ? 'shared' : sessionOf(tab));
  const replSession = sessionFor(currentTab);
  const replSessionRef = useRef(replSession);
  replSessionRef.current = replSession;
  // The session of the last run started: its output, Stop and "Save full
  // output" belong to it, also after another file's tab has been chosen.
  const runSessionRef = useRef('shared');

  // The figure LOOK is a property of the SCRIPT, not of the viewer:
  // the engine draws the figure, so the toggle reads and writes the code's
  // own `theme(...)` line. That also means the choice is saved with the
  // file and survives a re-run, which a panel-local setting would not.
  const figureLook = useMemo(() => readFigureLook(code), [code]);
  const [lookChangedIn, setLookChangedIn] = useState<string | null>(null);
  const setFigureLookInCode = useCallback(
    (next: FigureLook) => {
      if (!activeFileId) return;
      const updated = setFigureLook(code, next);
      // `setFigureLook` returns the input unchanged for a no-op, so this
      // avoids marking a file dirty for a click that changed nothing.
      if (updated === code) return;
      updateFileContent(activeFileId, updated);
      // The picture is the engine's, so it changes only with a run. Saying so
      // beats running by itself: a script may be slow or write files.
      setLookChangedIn(activeFileId);
    },
    [activeFileId, code, updateFileContent],
  );

  // Lines the figure editor generated, inserted where they will actually
  // take effect -- see `insertPlotCode` for why the end of the file is the
  // wrong place.
  const insertFigureCode = useCallback(
    (lines: string[]) => {
      if (!activeFileId || !lines.length) return;
      updateFileContent(activeFileId, insertPlotCode(code, lines));
    },
    [activeFileId, code, updateFileContent],
  );


  // Seed the very first tab on mount (the store starts empty) -- matches
  // the old default of opening with the first signal-processing template
  // already loaded. Guarded on `tabs.length` so this is a true one-time
  // seed, not a re-seed on every render or a Fast Refresh remount that
  // finds the store already populated.
  useEffect(() => {
    if (useIDEStore.getState().tabs.length === 0) {
      const first = SIGNAL_PROCESSING_EXAMPLES[0];
      storeOpenFile({
        id: `template:${first.id}`,
        name: `${first.name}.qu`,
        path: null,
        content: first.template,
        isDirty: false,
        language: 'qu',
      });
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // Opens a file/template/catalog-entry in its own tab, or focuses the
  // existing tab for the same `id` (a real path for on-disk files, or a
  // synthetic `template:...` id for the hardcoded template lists) rather
  // than ever overwriting the current buffer -- the core fix for the
  // "clicking a template silently discards your edits" problem.
  const openOrFocusTab = useCallback((tab: { id: string; name: string; path: string | null; content: string }) => {
    storeOpenFile({ id: tab.id, name: tab.name, path: tab.path, content: tab.content, isDirty: false, language: 'qu' });
  }, [storeOpenFile]);

  // ---- In-app questions (unsaved changes, reload, recovery) ----
  // A native `window.confirm`/Tauri `dialog.confirm()` blocking dialog would
  // work too, but this stays visually consistent with the app's other
  // review surfaces (AiDiffModal) and behaves identically in and out of a
  // real Tauri window (e.g. during `npm run dev` in a plain browser tab).
  // A queue, not one slot: a second question must not replace the first, whose
  // caller would then wait for ever.
  type Question = {
    /** Asking again while this one is open is answered with `escape`. */
    key: string;
    message: string;
    choices: Choice[];
    escape?: string;
    focus: string;
    resolve: (value: string) => void;
  };
  const [questions, setQuestions] = useState<Question[]>([]);
  const openQuestions = useRef(new Set<string>());
  const askChoice = useCallback((q: Omit<Question, 'resolve'>, first = false): Promise<string> => {
    if (openQuestions.current.has(q.key)) return Promise.resolve(q.escape ?? '');
    openQuestions.current.add(q.key);
    return new Promise((resolve) => {
      const question = { ...q, resolve };
      setQuestions((queue) => (first ? [question, ...queue] : [...queue, question]));
    });
  }, []);
  const question = questions[0] ?? null;
  const answerQuestion = useCallback((value: string) => {
    if (!question) return;
    openQuestions.current.delete(question.key);
    setQuestions((queue) => queue.filter((q) => q !== question));
    question.resolve(value);
  }, [question]);

  const askUnsaved = useCallback((key: string, message: string, saveLabel: string, first = false) => askChoice({
    key,
    message,
    choices: [
      { value: 'cancel', label: 'Cancel' },
      { value: 'discard', label: 'Discard', look: 'danger' },
      { value: 'save', label: saveLabel, look: 'primary' },
    ],
    escape: 'cancel',
    focus: 'save',
  }, first) as Promise<UnsavedAnswer>, [askChoice]);

  // ---- Saving one tab ----
  // Every save goes through here: Ctrl+S, Save As, and the Save button of the
  // close questions. Reads the store rather than a render's closure, so the
  // text written is the text on screen.
  const workspaceRef = useRef<string | null>(null);
  // Set further down, where what they need is defined.
  const afterSaveRef = useRef<(path: string, content: string) => void>(() => {});
  const savingAs = useRef(false);
  const saveTab = useCallback(async (id: string, forceDialog = false): Promise<string | null> => {
    const find = () => useIDEStore.getState().tabs.find((t) => t.id === id);
    const tab = find();
    // Viewer tabs are read-only; saving one would write an empty buffer
    // over the user's drawing/document.
    if (!tab || tab.kind === 'svg' || tab.kind === 'pdf') return null;
    let path = forceDialog ? null : tab.path;
    if (!path) {
      // Ctrl+S held down, or pressed again before the dialog is up.
      if (savingAs.current) return null;
      savingAs.current = true;
      try {
        // Save As starts in the file's own folder.
        path = await saveFileDialog(tab.path ?? tab.name);
      } catch (error: any) {
        addTerminalLine(`❌ Save dialog failed: ${error.message ?? error}`, 'error');
        return null;
      } finally {
        savingAs.current = false;
      }
      if (!path) return null; // user cancelled
    }
    const target = path;
    const other = useIDEStore.getState().tabs.find((t) => t.id !== id && t.isDirty && t.path !== null && samePath(t.path, target));
    if (other) {
      addTerminalLine(`❌ Not saved: ${other.name} is open with unsaved changes. Close that tab first, or choose another name.`, 'error');
      return null;
    }
    const content = find()?.content;
    if (content === undefined) return null;
    try {
      await invoke<void>('save_file', { path: target, content });
    } catch (error: any) {
      addTerminalLine(`❌ Save failed: ${error.message ?? error}`, 'error');
      return null;
    }
    // Saved in place, a tab keeps its name: "p.svg (source)" stands beside p.svg.
    const name = target === tab.path ? tab.name : target.split(/[\\/]/).pop() || tab.name;
    useIDEStore.getState().markFileSaved(id, { path: target, name }, content);
    addTerminalLine(`✓ Saved: ${target}`, 'success');
    afterSaveRef.current(target, content);
    // The save may have given the tab another id.
    return useIDEStore.getState().tabs.find((t) => t.modelKey === tab.modelKey)?.id ?? null;
  }, []);

  const unsavedHost = useCallback((ask: () => Promise<UnsavedAnswer>): UnsavedHost => ({
    ask,
    find: (id) => useIDEStore.getState().tabs.find((t) => t.id === id),
    dirty: () => useIDEStore.getState().tabs.filter((t) => t.isDirty),
    save: async (id) => {
      // Shown when a Save As dialog needs an obvious subject, or when the save
      // failed. 'files' shows the editor too: leave it, or the tree unmounts
      // and collapses.
      const show = () => {
        setActiveFileId(id);
        setActiveTab((mode) => (mode === 'files' ? mode : 'code'));
      };
      if (!useIDEStore.getState().tabs.find((t) => t.id === id)?.path) show();
      const saved = await saveTab(id);
      if (saved === null) show();
      return saved;
    },
  }), [saveTab, setActiveFileId]);

  // Closing a tab is the one place multi-tab editing can still genuinely
  // discard work (unlike opening, which always adds/focuses a tab instead
  // of overwriting one) -- guard it on `isDirty`.
  const closeTabWithGuard = useCallback(async (id: string) => {
    const tab = useIDEStore.getState().tabs.find((t) => t.id === id);
    if (!tab) return;
    const closeId = await resolveTabClose(tab, unsavedHost(
      () => askUnsaved(`close:${id}`, `"${tab.name}" has unsaved changes.`, 'Save'),
    ));
    if (closeId !== null) storeCloseFile(closeId);
  }, [askUnsaved, unsavedHost, storeCloseFile]);

  // A closed tab's editor model (and its undo history) goes with it.
  // `freeModel` is the one shown while no tab is open.
  const [freeModel, setFreeModel] = useState(newModelKey);
  const modelKeys = [...tabs.map((t) => t.modelKey ?? ''), freeModel].join(' ');
  useEffect(() => {
    disposeTabModels(modelKeys.split(' ').filter(Boolean));
  }, [modelKeys]);

  // By model, not by tab id: a first save gives the tab another id, and a key
  // pressed before the next render would be written to the old one.
  const editorModel = currentTab?.modelKey ?? freeModel;
  const onEditorChange = useCallback((text: string) => {
    const owner = useIDEStore.getState().tabs.find((t) => t.modelKey === editorModel);
    if (owner) {
      updateFileContent(owner.id, text);
    } else if (editorModel === freeModel && text !== '') {
      // Typed with every tab closed: that text needs a tab, or it could
      // neither be saved nor asked about.
      updateFileContent(newUntitledFile(editorModel), text);
      setFreeModel(newModelKey());
    }
  }, [editorModel, freeModel, updateFileContent, newUntitledFile]);

  const [workspacePath, setWorkspacePath] = useState<string | null>(null);
  const [fileTree, setFileTree] = useState<FileNode[]>([]);
  const [isLoadingWorkspace, setIsLoadingWorkspace] = useState(false);
  const [executionState, setExecutionState] = useState<ExecutionState>({
    isRunning: false,
    progress: 0,
    error: null,
  });
  const [terminal, setTerminal] = useState<TerminalState>(EMPTY_TERMINAL);
  const [variables, setVariables] = useState<Variable[]>([]);
  sessionNames.current = new Set(variables.map((v) => v.name));
  const [numericVariables, setNumericVariables] = useState<PlotVar[]>([]);
  // `data:` URIs of figures produced by the most recent run (see
  // `ExecuteResponse.plots` / `collect_plot_outputs`). Replaced wholesale on
  // every run rather than accumulated, matching how the Terminal/Variables
  // panels already treat each Run as showing that run's own fresh state.
  const [figureImages, setFigureImages] = useState<string[]>([]);
  const [runReports, setRunReports] = useState<RunReport[]>([]);
  /** Keep figures from earlier runs instead of replacing them.
   *
   *  Off by default, because the common case is iterating on one figure and
   *  a pile of near-identical drafts is noise. On, it is how you compare a
   *  change against what you had -- which is otherwise impossible without
   *  saving files by hand. */
  const [keepFigures, setKeepFigures] = useState(false);
  /** Set while a run is on its way. A ref, because a second key press can
   *  come before `executionState` has reached the screen: that run would
   *  find the interpreter gone and start another one without the variables. */
  const runInFlight = useRef(false);
  // Starts closed in a narrow window: sidebar + inspector would otherwise
  // leave the editor a ~190 px sliver at the 800 px minimum width.
  const [sidebarOpen, setSidebarOpen] = useState(() => typeof window === 'undefined' || window.innerWidth >= 1000);
  const [rightPanelOpen, setRightPanelOpen] = useState(true);
  const [cursorPosition, setCursorPosition] = useState({ line: 1, column: 1 });
  // The most recent run's error output, kept around even after a LATER run
  // succeeds -- unlike `executionState.error` (which a fresh successful run
  // resets to null), this is what the mascot's "why did that fail?" context
  // reads, so the answer stays available after the user has already moved
  // on to fixing/re-running the script.
  const [lastError, setLastError] = useState<string | null>(null);
  /** The document whose run ended with `executionState.error`; null for a line
   *  typed at the prompt. The AI may only correct the script that failed. */
  const [errorIn, setErrorIn] = useState<string | null>(null);

  // ---- AI assist state (fix-error / generate / transform) ----
  // The editor's current selection, kept live via CodeEditor's
  // `onSelectionChange` (see that component's own doc comment) -- read at
  // the moment the "AI Assist" button is clicked, not re-read afterward,
  // since the user may click around the review modal (losing the Monaco
  // selection) before deciding whether to apply the suggestion.
  const [selection, setSelection] = useState<{
    text: string;
    range: { startLineNumber: number; startColumn: number; endLineNumber: number; endColumn: number };
  } | null>(null);
  // The instruction prompt bar for "AI Assist" (generate/transform, Task 3).
  const [aiPromptOpen, setAiPromptOpen] = useState(false);
  // Command Palette (Ctrl+Shift+P). `mascotOpenToken` is bumped by its
  // "Open Qu-bot" command to pop the mascot chat panel open externally
  // (see Mascot's own `openRequest` prop doc comment).
  const [commandPaletteOpen, setCommandPaletteOpen] = useState(false);
  const [aiSettingsOpen, setAiSettingsOpen] = useState(false);
  // Everything AI goes through this one controller (see `ai.ts`). It is off
  // by default, and the Rust side refuses every request while it is off.
  const ai = useMemo(() => new AiController(invoke, async (name, hear) => {
    const { listen } = await import('@tauri-apps/api/event');
    return listen(name, (e) => hear(e.payload));
  }), []);
  const aiState = useAi(ai);
  const aiOn = ai.on;
  const aiOnRef = useRef(aiOn);
  aiOnRef.current = aiOn;
  const aiService = ai.service;
  useEffect(() => { void ai.load(); }, [ai]);
  // `undefined` (not e.g. 0) until the first real request -- Mascot's own
  // `openRequest` prop treats `undefined` as "no request yet" and any
  // defined value as one, so starting at a concrete number would pop the
  // panel open the instant the app mounts.
  const [mascotOpenToken, setMascotOpenToken] = useState<number | undefined>(undefined);
  const [botQuestion, setBotQuestion] = useState<{ text: string; token: number } | null>(null);
  const [aiInstruction, setAiInstruction] = useState('');
  // The review window: a suggestion, before the user applies it. `file` and
  // `before` are the document (its model) and its whole text at the time of asking.
  const [aiReview, setAiReview] = useState<{
    id: string;
    kind: 'fix' | 'change' | 'write' | 'review' | 'faster';
    subtitle: string;
    file: string;
    before: string;
    original: string;
    suggested: string | null;
    soFar: string;
    thinking: boolean;
    /** What it waits for, since `at`. */
    step: Step;
    at: number;
    /** Qu found mistakes, and the model is correcting them. */
    again: { round: number; of: number; problems: string[] } | null;
    /** What a faster version brings. */
    result?: string | null;
    note: string | null;
    error: string | null;
    /** The place it is for; `null`: the whole file. */
    range: EditRange | null;
    /** The finding of `scriptReview` that it belongs to. */
    finding?: number;
  } | null>(null);
  // "Review this file": the list of findings below the script it is about.
  const [scriptReview, setScriptReview] = useState<ScriptReviewState | null>(null);
  const scriptReviewRun = useRef<Running | null>(null);
  const aiRun = useRef<Running | null>(null);
  useEffect(() => {
    if (!aiOn) {
      setAiPromptOpen(false);
      setAiReview(null);
      setScriptReview(null);
      // Turning AI on again must not ask the last question again.
      setBotQuestion(null);
      setMascotOpenToken(undefined);
    }
  }, [aiOn]);
  const [replaceRangeRequest, setReplaceRangeRequest] = useState<{
    text: string;
    range: { startLineNumber: number; startColumn: number; endLineNumber: number; endColumn: number };
    token: number;
    document: string;
  } | null>(null);

  // Real, on-disk catalog examples and snippets (see `get_examples_dir` /
  // `list_directory` in src-tauri/src/main.rs). Both start empty and load
  // once on mount; outside a real Tauri window (e.g. `npm run dev` in a
  // plain browser tab) `invoke` rejects and both stay empty -- the
  // sections below render nothing rather than an error, same tolerance
  // `openFolderDialog`/`saveFileDialog` already have for that environment.
  const [catalogEntries, setCatalogEntries] = useState<CatalogEntry[]>([]);
  /** Which catalog category groups are expanded. Absent means "use the
   *  default": the first group open, the rest collapsed. */
  const [openCategories, setOpenCategories] = useState<Partial<Record<CatalogCategory, boolean>>>({});
  const [snippetEntries, setSnippetEntries] = useState<SnippetEntry[]>([]);
  const [snippetInsertRequest, setSnippetInsertRequest] = useState<{ text: string; token: number; document: string } | null>(null);

  useEffect(() => {
    let cancelled = false;
    (async () => {
      try {
        const catalogDir = await invoke<string>('get_examples_dir');
        const entries = await invoke<FileInfo[]>('list_directory', { path: catalogDir });
        if (cancelled) return;

        const scripts = entries
          .filter(e => !e.is_dir && e.name.toLowerCase().endsWith('.qu'))
          .map(e => ({ name: e.name, path: e.path }))
          .sort((a, b) => a.name.localeCompare(b.name));
        setCatalogEntries(scripts);

        const snippetsDir = entries.find(e => e.is_dir && e.name === 'snippets');
        if (!snippetsDir) return;
        const snippetFiles = await invoke<FileInfo[]>('list_directory', { path: snippetsDir.path });
        if (cancelled) return;

        const snippets = await Promise.all(
          snippetFiles
            .filter(e => !e.is_dir && e.name.toLowerCase().endsWith('.qu'))
            .map(async (e): Promise<SnippetEntry> => {
              let name = e.name.replace(/\.qu$/i, '');
              let desc = '';
              try {
                const content = await invoke<string>('open_file', { path: e.path });
                for (const line of content.split(/\r\n|\r|\n/).slice(0, 5)) {
                  const nameMatch = line.match(SNIPPET_NAME_RE);
                  const descMatch = line.match(SNIPPET_DESC_RE);
                  if (nameMatch) name = nameMatch[1].trim();
                  if (descMatch) desc = descMatch[1].trim();
                }
              } catch {
                // Fall back to the filename-derived name with no description.
              }
              return { name, desc, path: e.path };
            })
        );
        if (!cancelled) {
          snippets.sort((a, b) => a.name.localeCompare(b.name));
          setSnippetEntries(snippets);
        }
      } catch {
        // No real Tauri backend (e.g. a plain browser preview) -- leave
        // both lists empty rather than surfacing an error in the terminal.
      }
    })();
    return () => {
      cancelled = true;
    };
  }, []);

  // Clicking a Catalog entry opens a copy of it in its own tab (or focuses
  // that tab). No path: the entry is a file of the installation, so Save asks
  // for a place of the user's own, and a run writes its files into the user's
  // folder (see `executeCode`).
  const loadCatalogFile = async (entry: CatalogEntry) => {
    try {
      const content = await invoke<string>('open_file', { path: entry.path });
      openOrFocusTab({ id: `${CATALOG_TAB}${entry.name}`, name: entry.name, path: null, content });
      addTerminalLine(`Catalog: loaded ${entry.name}`);
    } catch (error: any) {
      addTerminalLine(`❌ Failed to load ${entry.name}: ${error.message ?? error}`, 'error');
    }
  };

  // Clicking a Snippet inserts its body at the current cursor position
  // instead (via CodeEditor's `insertRequest` prop) -- it's a fragment
  // meant to drop into code already being written, not a whole script.
  const insertSnippet = async (entry: SnippetEntry) => {
    try {
      const content = await invoke<string>('open_file', { path: entry.path });
      if (insertAtCursorRef.current(stripSnippetHeader(content))) addTerminalLine(`Snippet: inserted ${entry.name}`);
    } catch (error: any) {
      addTerminalLine(`❌ Failed to insert ${entry.name}: ${error.message ?? error}`, 'error');
    }
  };

  const terminalRef = useRef<HTMLDivElement>(null);

  // Auto-scroll terminal
  useEffect(() => {
    if (terminalRef.current) {
      terminalRef.current.scrollTop = terminalRef.current.scrollHeight;
    }
  }, [terminal]);

  // What every REPL session last showed, so switching file in per-file mode
  // shows THAT file's variables and figures, not the previous one's.
  const sessionResults = useRef(new Map<string, ExecuteResponse>());
  const sessionFigures = useRef(new Map<string, SessionFigures>());
  const sessionReports = useRef(new Map<string, RunReport[]>());
  // The session whose figures are on screen, which is the one Export asks.
  const shownSession = useRef('shared');
  const showSession = useCallback((key: string) => {
    shownSession.current = key;
    const r = sessionResults.current.get(key);
    setFigureImages(shownFigures(sessionFigures.current.get(key) ?? NO_FIGURES));
    setRunReports(sessionReports.current.get(key) ?? []);
    setVariables(r?.variables ?? []);
    setNumericVariables(r?.data ?? []);
  }, []);
  useEffect(() => { showSession(replSession); }, [replSession, showSession]);

  // Before anything can run: the page before a reload may have left
  // interpreters under the names this page gives its tabs.
  useEffect(() => { invoke('repl_page_started').catch(() => {}); }, []);

  // A closed file's interpreter is ended with it (per-file mode only; the
  // shared one lives as long as the window).
  const openSessions = useRef(new Set<string>());
  useEffect(() => {
    const now = new Set(tabs.map((t) => sessionOf(t)));
    for (const key of openSessions.current) {
      if (!now.has(key) && key !== 'shared') {
        sessionResults.current.delete(key);
        sessionFigures.current.delete(key);
        sessionReports.current.delete(key);
        invoke('repl_close', { session: key }).catch(() => {});
      }
    }
    openSessions.current = now;
  }, [tabs]);

  const [promptInput, setPromptInput] = useState('');
  const promptHistory = useRef<string[]>([]);
  const promptHistoryPos = useRef(-1);

  // Execute code
  // `fromPrompt`: a line typed at the terminal's `qu>` prompt. It runs in
  // the same session as Run (so it sees the file's variables) and is echoed
  // like a REPL line instead of announced as a run.
  // `tab`: run this tab instead of the one in front (a tab opened a moment
  // ago is not in front yet).
  const executeCode = useCallback(async (codeToRun: string = code, opts?: { kind?: RunKind; tab?: FileTab }) => {
    const kind = opts?.kind ?? 'file';
    const fromPrompt = kind === 'prompt';
    // The Run button is off during a run, but the keys, the cells and the
    // command palette are not.
    if (runInFlight.current) {
      addTerminalLine('A script is still running. Press Stop first, or wait until it has finished.');
      return;
    }
    const runTab = opts?.tab ?? currentTab;
    if (kind === 'file' && (runTab?.kind === 'svg' || runTab?.kind === 'pdf')) {
      addTerminalLine('This tab shows a drawing. Choose the tab of a script, then press Run.');
      return;
    }
    runInFlight.current = true;
    if (!fromPrompt) setRuntimeError(null);
    // Only a run of the whole script draws its figures with the new look.
    if (kind === 'file') setLookChangedIn((id) => (id === runTab?.id ? null : id));
    const session = sessionFor(runTab);
    runSessionRef.current = session;
    setExecutionState({ isRunning: true, progress: 0, error: null });
    liveLineBuf.current = '';
    liveReceived.current = 0;
    setLinesMissing(false);
    if (fromPrompt) {
      codeToRun.split('\n').forEach((l, i) => addTerminalLine(`${i === 0 ? 'qu>' : '...'} ${l}`));
    } else {
      addTerminalLine(`> Executing...`);
    }
    
    try {
      const start = performance.now();
      
      // `repl_run` (not `execute_code`): the Code editor Run button drives
      // this session's persistent `qu kernel` interpreter (see
      // `repl_bridge.rs`) instead of a fresh one-shot `qu run` process, so
      // variables/functions defined by an earlier Run are still in scope.
      // `variables`/`data`/`plots` in the response are therefore the whole
      // session's ACCUMULATED state so far, not just this call's delta --
      // see `kernel_run_response`'s doc comment on the Rust side.
      // The interpreter works in the folder of the file being run: a script
      // that reads `projects/` or imports a sibling file means the folder it
      // lives in, not wherever Studio happened to be started from.
      const filePath = runTab?.path ?? null;
      // What a trace calls the code. A prompt line is not in the file.
      const file = fromPrompt ? null : filePath ?? runTab?.name ?? null;
      const cut = filePath ? Math.max(filePath.lastIndexOf('/'), filePath.lastIndexOf(String.fromCharCode(92))) : -1;
      let cwd = filePath && cut > 0 ? filePath.slice(0, cut) : null;
      // A catalog demo has no folder of its own: without one, its savefig
      // and write calls land wherever Studio was started (the install folder).
      if (!cwd && runTab?.id.startsWith(CATALOG_TAB)) {
        cwd = workspaceRef.current
          ?? await import('@tauri-apps/api/path').then((p) => p.documentDir()).catch(() => null);
      }
      const response = await invoke<ExecuteResponse>('repl_run', {
        code: codeToRun,
        session,
        cwd,
        file,
        ...runOptions(kind, keepFigures),
      });

      const elapsed = performance.now() - start;
      sessionResults.current.set(session, response);
      sessionFigures.current.set(session, nextFigures(
        sessionFigures.current.get(session) ?? NO_FIGURES,
        { plots: response.plots ?? [], ended: response.ended },
        kind,
        keepFigures,
      ));
      const written = (response.reports ?? []).map((html, i) => ({ path: response.report_paths?.[i] ?? '', html }));
      sessionReports.current.set(session, kind === 'file'
        ? written
        : (sessionReports.current.get(session) ?? []).filter((r) => !written.some((w) => w.path === r.path)).concat(written));

      // Figures land in the response regardless of whether the script also
      // hit a runtime error partway through (e.g. `plot(x, y)` followed by
      // an unrelated later error still produced a figure) -- set this
      // unconditionally, matching `output`'s own "show whatever we got"
      // handling below rather than gating it on success.
      // In per-file mode another file may be in front by now. The figures wait
      // for the trip back; what was printed and how the run ended do not.
      const inFront = session === replSessionRef.current;
      if (inFront) showSession(session);
      // "The report this run produced" -- the LAST one, matching how a
      // script that writes several ends with the one it means. Kept from
      // the previous run when this run wrote none, so Ctrl+Alt+P after an
      // unrelated re-run still prints the report you were looking at.
      const producedReports = response.reports ?? [];
      if (producedReports.length > 0) setReportHtml(producedReports[producedReports.length - 1]);

      // Whatever the live stream still holds, then its partial last line (no
      // newline yet).
      flushLive();
      if (liveLineBuf.current) addTerminalLine(liveLineBuf.current);
      liveLineBuf.current = '';
      noteMissingLines(response.output_lines ?? 0);

      // Output that did not come as events (none does, when streaming).
      if (response.output) {
        const { lines, rest } = splitOutput('', response.output);
        lines.forEach((line) => addTerminalLine(line));
        if (rest) addTerminalLine(rest);
      }
      
      if (response.error && String(response.error).startsWith('Stopped.')) {
        // The user ended the run with Stop: not a failure.
        setExecutionState({ isRunning: false, progress: 100, error: null, elapsed_ms: elapsed });
        addTerminalLine(`⏹ ${response.error}`);
      } else if (response.error) {
        setExecutionState({
          isRunning: false,
          progress: 100,
          error: response.error,
          elapsed_ms: elapsed,
        });
        setLastError(response.error);
        setErrorIn(fromPrompt ? null : runTab?.modelKey ?? null);
        // The error now carries its location (`  at file:LINE in f()` /
        // `  called from ...` lines): one terminal line each, so the trace
        // keeps its shape instead of collapsing into one wrapped line.
        const errorLines = String(response.error).split(/\r?\n/).filter((l) => l.trim() !== '');
        errorLines.forEach((l, i) => (i === 0 ? addTerminalLine(`❌ Error: ${l}`, 'error') : addTerminalLine(l)));
        // ...and that location becomes a squiggle on the line. Not for the
        // terminal prompt: its line 1 is not the file's line 1.
        if (!fromPrompt) {
          const loc = parseErrorLocation(String(response.error), file);
          if (loc) {
            setRuntimeError({
              fileId: runTab?.id ?? null,
              content: runTab?.content ?? '',
              line: loc.line,
              message: loc.message,
            });
          }
        }
      } else {
        setExecutionState({ 
          isRunning: false, 
          progress: 100, 
          error: null,
          elapsed_ms: elapsed,
        });
        if (!fromPrompt) addTerminalLine(`✓ Completed in ${elapsed.toFixed(2)} ms`, 'success');
      }
      
    } catch (error: any) {
      // The desktop side rejects with a plain string.
      const message = String(error?.message ?? error);
      setExecutionState({ isRunning: false, progress: 100, error: message });
      setLastError(message);
      setErrorIn(null); // the interpreter failed, not the script
      addTerminalLine(`❌ Execution failed: ${message}`, 'error');
    } finally {
      runInFlight.current = false;
    }
  }, [code, keepFigures, currentTab, replMode, showSession]);

  const quickSum = useCallback((sum: string) => invoke<Quick | null>('repl_quick', { code: sum, session: replSessionRef.current }), []);
  const promptAnswer = useQuickSum(promptInput, quickSum);

  const submitPrompt = useCallback(() => {
    const line = promptInput;
    if (!line.trim() || executionState.isRunning) return;
    promptHistory.current = [...promptHistory.current.filter((h) => h !== line), line].slice(-200);
    promptHistoryPos.current = -1;
    setPromptInput('');
    void executeCode(line, { kind: 'prompt' });
  }, [promptInput, executionState.isRunning, executeCode]);

  const onPromptKey = useCallback((e: React.KeyboardEvent<HTMLTextAreaElement>) => {
    const hist = promptHistory.current;
    if (e.key === 'Enter' && !e.shiftKey) {
      e.preventDefault();
      submitPrompt();
    } else if (e.key === 'ArrowUp' && !promptInput.includes('\n') && hist.length) {
      e.preventDefault();
      const pos = promptHistoryPos.current === -1 ? hist.length - 1 : Math.max(0, promptHistoryPos.current - 1);
      promptHistoryPos.current = pos;
      setPromptInput(hist[pos]);
    } else if (e.key === 'ArrowDown' && promptHistoryPos.current !== -1) {
      e.preventDefault();
      const pos = promptHistoryPos.current + 1;
      promptHistoryPos.current = pos >= hist.length ? -1 : pos;
      setPromptInput(pos >= hist.length ? '' : hist[pos]);
    }
  }, [promptInput, submitPrompt]);

  // Live output of the run in flight. The kernel sends each chunk as it is
  // produced (`qu-run-output`), so a script that runs for a long time -- or
  // forever, like a monitor loop -- shows its prints as they happen instead
  // of nothing until it ends. Only whole lines are shown; a trailing partial
  // line waits for its newline (or for the run to end).
  const liveLineBuf = useRef('');
  const liveQueue = useRef<string[]>([]);
  const liveFlushTimer = useRef<number | null>(null);
  // Adds everything queued so far in ONE state update (a fast script queues
  // thousands of lines a second; one update each would freeze the window).
  const flushLive = () => {
    if (liveFlushTimer.current !== null) {
      window.clearTimeout(liveFlushTimer.current);
      liveFlushTimer.current = null;
    }
    const lines = liveQueue.current;
    if (lines.length === 0) return;
    liveQueue.current = [];
    setTerminal((prev) => appendLines(prev, lines));
  };
  // Lines of this run received as events, against the count the interpreter
  // sends: output that goes missing on the way must not do so silently.
  const liveReceived = useRef(0);
  const [linesMissing, setLinesMissing] = useState(false);
  const noteMissingLines = (sent: number) => {
    const missing = sent - liveReceived.current;
    if (missing <= 0) return;
    liveReceived.current = sent;
    setLinesMissing(true);
    flushLive();
    addTerminalLine(`${missing} line${missing === 1 ? ' was' : 's were'} not received: use "Save full output of the last run"`, 'error');
  };
  useEffect(() => {
    if (typeof (window as any).__TAURI_IPC__ === 'undefined') return;
    let dead = false;
    let un: (() => void) | null = null;
    (async () => {
      try {
        const { listen } = await import('@tauri-apps/api/event');
        const u = await listen<{ session: string; text: string; lines: number }>('qu-run-output', (e) => {
          if (e.payload?.session !== runSessionRef.current) return;
          const text = String(e.payload.text ?? '');
          const { lines, rest } = splitOutput(liveLineBuf.current, text);
          liveLineBuf.current = rest;
          liveReceived.current += countNewlines(text);
          for (const l of lines) liveQueue.current.push(l);
          noteMissingLines(Number(e.payload.lines ?? 0));
          if (liveFlushTimer.current === null) {
            liveFlushTimer.current = window.setTimeout(flushLive, 100);
          }
        });
        if (dead) u(); else un = u;
      } catch (err) {
        console.error('live-output wiring failed:', err);
      }
    })();
    return () => { dead = true; un?.(); };
  }, []);

  // Ends the run in flight (the kernel process is ended; the pending run
  // returns "Stopped" and the next Run starts a fresh interpreter).
  const stopRun = useCallback(async () => {
    try {
      await invoke('repl_stop', { session: runSessionRef.current });
    } catch (error: any) {
      addTerminalLine(`❌ Could not stop the script: ${error?.message ?? error}`, 'error');
    }
  }, []);

  // Restarts the Code editor Run button's persistent `qu kernel` (see
  // `repl_bridge.rs`'s `repl_restart`): kills the live interpreter and
  // clears everything this session's UI was showing FROM it, so the next
  // Run starts from a genuinely empty interpreter, not a merely-visually-
  // cleared one. Blocked while a run is in flight for the same reason the
  // Run button itself is disabled then -- restarting out from under a
  // request that's mid-flight would leave that request's eventual response
  // describing a kernel that no longer exists.
  const restartKernel = useCallback(async () => {
    if (executionState.isRunning) return;
    try {
      await invoke('repl_restart', { session: replSession });
      sessionResults.current.delete(replSession);
      sessionFigures.current.delete(replSession);
      sessionReports.current.delete(replSession);
      showSession(replSession);
      setLastError(null);
      setExecutionState({ isRunning: false, progress: 0, error: null });
      addTerminalLine('↻ Kernel restarted -- session state cleared', 'success');
    } catch (error: any) {
      addTerminalLine(`❌ Restart failed: ${error.message ?? error}`, 'error');
    }
  }, [executionState.isRunning, replSession, showSession]);

  // Short messages in the corner (see `ToastStack`).
  const [toasts, setToasts] = useState<ToastItem[]>([]);
  const toastSeq = useRef(0);
  const pushToast = useCallback((kind: ToastItem['kind'], text: string) => {
    const id = ++toastSeq.current;
    setToasts((prev) => [...prev.slice(-3), { id, kind, text }]);
  }, []);
  const dismissToast = useCallback((id: number) => setToasts((prev) => prev.filter((t) => t.id !== id)), []);

  const copyAnswer = useCallback((q: Quick) => {
    navigator.clipboard.writeText(q.copy).then(
      () => pushToast('info', `Copied ${q.copy}`),
      (e) => pushToast('error', `Could not copy: ${errorText(e)}`),
    );
  }, [pushToast]);
  const paletteAnswers = useCallback(async (search: string): Promise<PaletteCommand[]> => {
    const q = maySumInPalette(search) ? await quickSum(search) : null;
    if (!q) return [];
    return [{ id: 'quick-sum', label: `= ${q.text}`, description: `Copy ${q.copy}`, icon: <Copy size={16} />, action: () => copyAnswer(q) }];
  }, [quickSum, copyAnswer]);

  /** For something that goes into the open file: shows the editor. A picture or
   *  PDF tab has no text; says so, and answers false. */
  const toEditor = useCallback((): boolean => {
    if (isViewerTab) {
      pushToast('info', 'This tab shows a picture. Open a script first.');
      return false;
    }
    setActiveTab((mode) => (mode === 'files' ? mode : 'code'));
    return true;
  }, [isViewerTab, pushToast]);
  const insertAtCursor = useCallback((text: string): boolean => {
    if (!toEditor()) return false;
    setSnippetInsertRequest({ text, token: Date.now(), document: editorModel });
    return true;
  }, [toEditor, editorModel]);
  const insertAtCursorRef = useRef(insertAtCursor);
  insertAtCursorRef.current = insertAtCursor;
  const toggleAiBar = useCallback(() => {
    if (aiPromptOpen) setAiPromptOpen(false);
    else if (toEditor()) setAiPromptOpen(true);
  }, [aiPromptOpen, toEditor]);

  const turnAiOff = useCallback(() => {
    // It is off at once in any case; the settings may still say something else.
    ai.turn(false).catch((e) => pushToast('error', `AI is off now, but this could not be saved. ${errorText(e)}`));
  }, [ai, pushToast]);

  /** Opens the settings instead when there is no service to ask yet. */
  const aiReady = useCallback(() => {
    if (ai.service) return true;
    setAiSettingsOpen(true);
    return false;
  }, [ai]);

  const askQuBot = useCallback<React.ComponentProps<typeof AiMascot>['onAsk']>((messages, question, on) => {
    // Its settings window is opened by the button; the reason shows in the panel.
    return ai.ask({
      task: 'chat', turns: history(messages, question), file: code, selection: (!isViewerTab && selection?.text) || '', error: lastError ?? '',
      variables: variableList(variables), path: helpPath,
    }, { onText: on.text, onThinking: on.thinking });
  }, [ai, code, isViewerTab, lastError, selection, variables, helpPath]);

  // Suggestions are asked for with Ctrl+Alt+Space, so a failure is told.
  const suggester = useMemo(() => new Suggester(ai, (text, kind) => pushToast(kind, text)), [ai, pushToast]);
  const suggest = useCallback(async (before: string, after: string, stop: AbortSignal, automatic: boolean): Promise<string> => {
    if (automatic ? !ai.service?.suggests : !aiReady()) return '';
    return suggester.suggest(before, after, stop, automatic, { prose: !isQuSource, path: helpPath, session: [...sessionNames.current] });
  }, [ai, aiReady, suggester, isQuSource, helpPath]);

  /** Asks for code and shows it in the review window, where it waits for Apply. */
  const askForCode = useCallback((
    kind: 'fix' | 'change' | 'write' | 'faster', subtitle: string, task: Task, original: string, range: EditRange | null,
    finish: (text: string) => string | { suggested: string; result: string; note: string | null } = (text) => text,
  ) => {
    if (!aiReady()) return;
    aiRun.current?.stop();
    const run: Running = ai.ask(task, {
      onText: (soFar) => setAiReview((r) => (r?.id === run.id ? { ...r, soFar } : r)),
      onThinking: () => setAiReview((r) => (r?.id === run.id ? { ...r, thinking: true } : r)),
      onAgain: (round, of, problems) => setAiReview((r) => (r?.id === run.id ? { ...r, soFar: '', thinking: false, step: 'asking', at: Date.now(), again: { round, of, problems } } : r)),
      onStep: (step) => setAiReview((r) => (r?.id === run.id ? { ...r, step, at: Date.now(), soFar: step === 'comparing' ? '' : r.soFar } : r)),
    });
    aiRun.current = run;
    setAiReview({ id: run.id, kind, subtitle, file: editorModel, before: code, original, suggested: null, soFar: '', thinking: false, step: kind === 'faster' ? 'measuring' : 'asking', at: Date.now(), again: null, note: null, error: null, range });
    run.done.then(
      (a) => {
        const f = finish(a.text);
        const got = typeof f === 'string' ? { suggested: f, note: a.note } : { ...f, note: [a.note, f.note].filter(Boolean).join(' ') || null };
        setAiReview((r) => (r?.id === run.id ? { ...r, ...got } : r));
      },
      (e) => {
        if (e instanceof AlreadyFast) pushToast('info', e.message);
        setAiReview((r) => (r?.id !== run.id ? r : e instanceof Stopped ? null : { ...r, error: errorText(e) }));
      },
    );
  }, [ai, aiReady, editorModel, code, pushToast]);

  /** What Qu needs to check an answer for the open file. */
  const aboutFile = useCallback(() => ({ prose: !isQuSource, path: helpPath, session: [...sessionNames.current] }), [isQuSource, helpPath]);

  // The error of the run that is on the screen (`lastError` may be older), and
  // only while the script that failed is in front.
  const canFixError = !!executionState.error && errorIn !== null && errorIn === currentTab?.modelKey;
  const handleFixError = useCallback(() => {
    if (!executionState.error || !canFixError) return;
    askForCode('fix', executionState.error, { task: 'fix', file: code, error: executionState.error, ...aboutFile() }, code, null, (t) => likeBefore(code, t));
  }, [askForCode, aboutFile, canFixError, code, executionState.error]);

  // With a selection: rewrite it. Without: new code for the place of the cursor.
  const submitAiInstruction = useCallback(() => {
    const instruction = aiInstruction.trim();
    // Otherwise the instruction stays in the bar.
    if (!instruction || !aiReady() || !toEditor()) return;
    setAiPromptOpen(false);
    setAiInstruction('');
    if (selection) {
      askForCode('change', instruction, { task: 'change', instruction, selection: selection.text, ...around(code, selection.range), ...aboutFile() }, selection.text, selection.range);
    } else {
      const at = placeForCode(code, cursorPosition.line, cursorPosition.column);
      askForCode('write', instruction, { task: 'write', instruction, before: at.before, after: at.after, ...aboutFile() }, '', at.range, at.text);
    }
  }, [aiInstruction, aiReady, toEditor, askForCode, aboutFile, selection, code, cursorPosition]);

  const reviewFile = useCallback(() => {
    if (!aiReady() || !toEditor()) return;
    if (!isQuSource || !code.trim()) {
      pushToast('info', isQuSource ? 'The file is empty.' : 'Only Qu scripts can be reviewed.');
      return;
    }
    scriptReviewRun.current?.stop();
    const model = { model: ai.service?.chatModel ?? 'the model', local: !!ai.service?.local };
    let thinking = false;
    let wrote = false;
    const run: Running = ai.ask({ task: 'review', file: code, path: helpPath }, {
      onText: (soFar) => { wrote = true; setScriptReview((r) => (r?.id === run.id ? { ...r, soFar: countFindings(soFar) } : r)); },
      onThinking: () => { thinking = true; },
      onAgain: () => setScriptReview((r) => (r?.id === run.id ? { ...r, soFar: 0 } : r)),
    });
    scriptReviewRun.current = run;
    setScriptReview({
      id: run.id, file: editorModel, text: code, name: currentTab?.name ?? 'the script', model: model.model, findings: null, dropped: 0, soFar: 0,
      waiting: (seconds) => (wrote ? `${model.model} is writing, ${seconds} s.` : waitingText(model, seconds, thinking)), note: null, error: null, closed: {},
    });
    run.done.then(
      (a) => setScriptReview((r) => (r?.id === run.id ? { ...r, ...(JSON.parse(a.text) as ReviewAnswer), model: a.model, note: a.note } : r)),
      (e) => setScriptReview((r) => (r?.id !== run.id ? r : e instanceof Stopped ? null : { ...r, error: errorText(e) })),
    );
  }, [ai, aiReady, toEditor, isQuSource, code, helpPath, editorModel, currentTab?.name, pushToast]);

  /** One finding's change in the review window; Apply puts it into the file. */
  const showFinding = useCallback((index: number) => {
    const f = scriptReview?.findings?.[index];
    const at = f && scriptReview && placeOf(f, scriptReview.text, code);
    if (!scriptReview || !f || f.fix === null || !at) return;
    setAiReview({
      id: `${scriptReview.id}-${index}`, kind: 'review', subtitle: f.why.replace(/`/g, ''), file: editorModel, before: code, original: f.code, suggested: f.fix,
      soFar: '', thinking: false, step: 'asking', at: 0, again: null, note: null, error: null, finding: index,
      range: rangeOf(at, code, f.fix === ''),
    });
  }, [scriptReview, code, editorModel]);
  const closeFinding = useCallback((index: number, how: 'changed' | 'dismissed') => {
    setScriptReview((r) => r && { ...r, closed: { ...r.closed, [index]: how } });
  }, []);

  /** The same results in less time: Qu measures, the model rewrites, Qu compares. */
  const makeFaster = useCallback(() => {
    if (!aiReady() || !toEditor()) return;
    if (!isQuSource || !code.trim()) {
      pushToast('info', isQuSource ? 'The file is empty.' : 'Only Qu scripts can be made faster.');
      return;
    }
    askForCode('faster', currentTab?.name ?? 'the script', { task: 'optimise', file: code, path: helpPath }, code, null, (t) => {
      const f = JSON.parse(t) as Faster;
      return { suggested: likeBefore(code, f.text), ...fasterText(f) };
    });
  }, [aiReady, toEditor, isQuSource, code, helpPath, currentTab?.name, askForCode, pushToast]);

  /** The buttons beside the instruction: for the selection, else for the file. */
  const quickAiTask = useCallback((what: QuickTask) => {
    if (!aiReady() || !toEditor()) return;
    if (!code.trim()) {
      pushToast('info', 'The file is empty.');
      return;
    }
    if (what !== 'explain' && !isQuSource) {
      pushToast('info', 'This works for Qu scripts. For other text, write into the box what you want.');
      return;
    }
    setAiPromptOpen(false);
    if (what === 'review') {
      reviewFile();
    } else if (what === 'faster') {
      makeFaster();
    } else if (what === 'explain') {
      setBotQuestion({ text: selection ? 'Explain the selected code step by step.' : 'Explain what this file does, step by step.', token: Date.now() });
    } else if (what === 'comments') {
      const old = selection?.text ?? code;
      const instruction = 'Add short comments that say what each part does and why, where the code does not say it by itself. Keep the comments that are there. Do not change the code itself.';
      const place = selection ? around(code, selection.range) : { before: '', after: '' };
      askForCode('change', 'Add comments', { task: 'change', instruction, selection: old, ...place, only_comments: true, ...aboutFile() }, old, selection?.range ?? null, selection ? undefined : (t) => likeBefore(code, t));
    } else {
      const lines = code.split('\n');
      const at = placeForCode(code, lines.length, lines[lines.length - 1].length + 1);
      const instruction = 'Write tests for the functions of this file: one function test_...() without arguments per case, with assert_equal(a, b) for exact values and assert_close(a, b, rtol=1e-9) for calculated ones. Use only expected values that are certain, also cover the edges. Do not call the test functions; `qu test` runs them.';
      const gap = /\S[ \t]*\n?$/.test(code) ? '\n' : '';
      askForCode('write', 'Write tests', { task: 'write', instruction, before: at.before, after: at.after, ...aboutFile() }, '', at.range, (t) => gap + at.text(t));
    }
  }, [aiReady, toEditor, aboutFile, askForCode, reviewFile, makeFaster, code, selection, isQuSource, pushToast]);

  const applyAiReview = useCallback(() => {
    if (!aiReview || aiReview.suggested === null) return;
    // An answer can take minutes. It was made for the text of that moment.
    if (aiReview.file !== editorModel) {
      setAiReview({ ...aiReview, error: 'Another file is open now. Go back to the file you asked about and ask again.' });
      return;
    }
    if (aiReview.before !== code) {
      setAiReview({ ...aiReview, error: 'The file has changed since you asked, so the suggestion does not fit any more. Ask again.' });
      return;
    }
    if (!toEditor()) return;
    if (aiReview.range) setReplaceRangeRequest({ text: aiReview.suggested, range: aiReview.range, token: Date.now(), document: editorModel });
    else if (activeFileId) updateFileContent(activeFileId, aiReview.suggested);
    addTerminalLine(`✓ AI suggestion applied (${aiReview.subtitle.split('\n')[0]})`, 'success');
    if (aiReview.finding !== undefined) closeFinding(aiReview.finding, 'changed');
    setAiReview(null);
  }, [aiReview, activeFileId, editorModel, code, toEditor, updateFileContent, closeFinding]);

  const discardAiReview = useCallback(() => {
    // The change of a finding is there already; a request of another kind may run.
    if (aiReview?.kind !== 'review') aiRun.current?.stop();
    setAiReview(null);
  }, [aiReview?.kind]);

  // Run a single `#%%` cell in the session's persistent kernel (`repl_run`),
  // which already holds the variables earlier cells and runs defined -- so only
  // THIS cell's lines are sent. (Re-sending every earlier cell, as was needed
  // when each run was a fresh process, would fire their prints and plots again
  // and re-apply things like `x = x + 1`.) The earlier lines are blanked, not
  // dropped, so an error's `at file:LINE` still points at the right line. If
  // nothing has run in this session yet, run the cells above first.
  const handleRunCell = useCallback((payload: RunCellPayload) => {
    const label = payload.cell.title || `#${payload.cell.index + 1}`;
    if (!runInFlight.current) addTerminalLine(`> Running cell ${label}`);
    const own = payload.prefixCode.split('\n').slice(payload.cell.startLine - 1).join('\n');
    executeCode(padToLine(own, payload.cell.startLine), { kind: 'part' });
  }, [executeCode]);

  // Alt+Enter: run the selection (or the caret's line) in the file's
  // session. It is padded to its own line, so an error names that line.
  const handleRunSelection = useCallback((payload: RunSelectionPayload) => {
    executeCode(padToLine(payload.code, payload.startLine), { kind: 'part' });
  }, [executeCode]);

  // The terminal keeps only the newest lines (see `appendLines`): every added
  // line copies the list, so an endless, chatty script would otherwise make
  // each print slower than the one before until the window stopped responding.
  const addTerminalLine = (line: string, type: 'info' | 'error' | 'success' = 'info') => {
    // Many callers already start the line with the glyph; don't double it.
    const glyph = type === 'error' ? '❌ ' : type === 'success' ? '✓ ' : '';
    const prefix = line.startsWith(glyph.trim()) ? '' : glyph;
    setTerminal((prev) => appendLines(prev, [`${prefix}${line}`]));
  };

  const clearTerminal = () => {
    setTerminal(EMPTY_TERMINAL);
    setLinesMissing(false);
  };

  const saveFullOutput = useCallback(async () => {
    try {
      const { save } = await import('@tauri-apps/api/dialog');
      const path = await save({ title: 'Save the output of the last run', defaultPath: 'output.txt' });
      if (typeof path !== 'string') return;
      const cut = await invoke<boolean>('repl_save_output', { session: runSessionRef.current, path });
      addTerminalLine(cut
        ? `saved the first 50 MB of the output to ${path}; the rest was too much to keep`
        : `saved the output to ${path}`);
    } catch (err) {
      addTerminalLine(`could not save the output: ${err}`, 'error');
    }
  }, []);

  // Write the whole figure collection somewhere durable. Until this
  // existed the collection lived only in memory -- each run's directory is
  // deleted as soon as its figures are read -- so "Keep" kept them only
  // until the app closed.
  const saveFigureCollection = useCallback(
    async (format: 'svg' | 'png') => {
      if (!figureImages.length) return;
      try {
        // A directory, not a file: the collection is many figures, and
        // naming each one in turn would be the worst part of using this.
        const { open } = await import('@tauri-apps/api/dialog');
        const dir = await open({
          directory: true,
          multiple: false,
          title: `Choose a folder for ${figureImages.length} ${format.toUpperCase()} figure(s)`,
        });
        if (typeof dir !== 'string') return;
        const files = await buildFigureFiles(figureImages, format);
        const written = await invoke<string[]>('save_figures', { dir, files });
        // By name: an existing figure-01 is not replaced, so the new file may
        // be figure-01-2.
        addTerminalLine(`saved ${written.length} figure(s) to ${dir}: ${written.map(baseName).join(', ')}`);
      } catch (err) {
        addTerminalLine(`could not save figures: ${err}`, 'error');
      }
    },
    [figureImages, addTerminalLine],
  );
  // "Export as": SVG and PNG are made from the pictures on screen. The other
  // formats only the engine can write, so it writes the figures its session
  // holds -- the ones shown -- without running the script again.
  const exportFigures = useCallback(
    async (format: FigureExportFormat) => {
      if (format === 'svg' || format === 'png') {
        await saveFigureCollection(format);
        return;
      }
      const request = exportRequest(shownSession.current, sessionFigures.current);
      if (request === 'nothing') return;
      if (request === 'ended') {
        addTerminalLine('could not export: the interpreter that drew these figures has ended. Run the script again, or save them as SVG or PNG.', 'error');
        return;
      }
      try {
        const { save } = await import('@tauri-apps/api/dialog');
        const target = await save({
          title: `Export figure(s) as ${{ tikz: 'LaTeX (TikZ)', html: 'an HTML page', qufig: 'an editable Qu figure file', pdf: 'PDF' }[format]}`,
          defaultPath: exportFileName(format, 0, 1),
          filters: [{ name: format === 'qufig' ? 'Qu figure' : format.toUpperCase(), extensions: [format] }],
        });
        if (typeof target !== 'string') return;
        const written = await invoke<string[]>('repl_export', {
          session: request.session, format, path: target, count: request.count,
        });
        addTerminalLine(`exported ${written.length} figure(s): ${written.join(', ')}`);
        if (request.lost) {
          addTerminalLine(`${request.lost} kept figure(s) from an ended interpreter were not exported: save them as SVG or PNG`);
        }
      } catch (err) {
        addTerminalLine(`could not export figures: ${err}`, 'error');
      }
    },
    [saveFigureCollection, addTerminalLine],
  );
  // "Open figure": pick a saved `.qufig` and show it. The figure is not
  // parsed here -- a new tab holding `load_figure("<path>")` is opened and
  // run, so the ENGINE restores it, and from then on it is a script like
  // any other: the Look menu writes `theme(...)` below the load line, and
  // Export writes what it drew. A new tab (never the current one) so an
  // unsaved script is not overwritten.
  const openFigureFile = useCallback(async () => {
    try {
      const { open } = await import('@tauri-apps/api/dialog');
      const picked = await open({
        multiple: false,
        directory: false,
        title: 'Open a Qu figure',
        filters: [{ name: 'Qu figure', extensions: ['qufig'] }],
      });
      if (typeof picked !== 'string') return;
      const content = loadFigureCall(picked) + '\n';
      const name = (picked.split(/[\\/]/).pop() ?? 'figure.qufig').replace(/\.qufig$/i, '') + '.qu';
      openOrFocusTab({ id: `figure:${picked}`, name, path: null, content });
      const tab = useIDEStore.getState().tabs.find((t) => t.id === `figure:${picked}`);
      await executeCode(tab?.content ?? content, { tab });
    } catch (err) {
      addTerminalLine(`could not open the figure: ${err}`);
    }
  }, [openOrFocusTab, executeCode, addTerminalLine]);
  const currentFilePath = currentTab?.path ?? null;

  // Opens (or focuses) a tab for one of the hardcoded template lists
  // (Signal Processing / DSP / ML) -- keyed by a synthetic `template:...`
  // id since these have no on-disk path.
  const loadTemplate = (id: string, name: string, template: string) => {
    openOrFocusTab({ id: `template:${id}`, name: `${name}.qu`, path: null, content: template });
    addTerminalLine(`Template loaded: ${name}`);
  };

  // If the active tab has a real path (from a workspace folder, a catalog
  // open, or a prior save-as), save it in place via the native `save_file`
  // command. Otherwise there's no path to write to yet, so prompt a native
  // "Save As" dialog first -- this is the ONE save path; both cases end up
  // calling `save_file`, never a browser download (which a WebView has no
  // real place to put anyway).
  // `forceDialog` is what separates Save As (Ctrl+Shift+S) from Save: the
  // only difference between them is whether the tab's existing path is
  // allowed to short-circuit the dialog. Everything after that -- the
  // write, the rename, the terminal line, the disk re-baseline -- is
  // deliberately ONE path, so the two can never drift apart.
  const handleSave = useCallback(async (forceDialog = false) => {
    if (activeFileId) await saveTab(activeFileId, forceDialog);
  }, [activeFileId, saveTab]);

  // Ctrl+Shift+S. A thin wrapper rather than its own implementation, for
  // the reason above -- and it is a `useCallback` of its own so the
  // window-level key handler's dependency list stays honest.
  const handleSaveAs = useCallback(() => handleSave(true), [handleSave]);

  // F1: answer "what is this?" about the symbol under the cursor, in the
  // terminal, without leaving the editor.
  //
  // `help()` is the engine's own introspection, and the function to reach
  // for -- `available("name")`, which CLAUDE.md still recommends, is the
  // SERIAL PORT builtin and errors on a string.
  //
  // Invokes `execute_code` directly rather than going through this app's
  // own `executeCode`, deliberately: `executeCode` publishes its results
  // into the workspace, so routing help through it would clear the
  // variables and figures panels of whatever the user last ran, just to
  // print a docstring. Nothing here touches `executionState`, `variables`
  // or `figureImages`.
  const handleHelpRequest = useCallback(async (symbol: string | null) => {
    if (!symbol) {
      addTerminalLine('F1: put the cursor on a name to look it up, e.g. inside `fft` or `linspace`.');
      return;
    }
    addTerminalLine(`help("${symbol}")`);
    try {
      const response = await invoke<ExecuteResponse>('execute_code', {
        request: { code: `help("${symbol}")`, file_path: null },
      });
      const text = (response.output || '').trimEnd();
      if (text) {
        text.split('\n').forEach((line) => addTerminalLine(line));
      } else {
        // A name the engine does not know is a normal answer to the
        // question asked, not a failure of the lookup -- say so plainly
        // rather than surfacing an interpreter error the user did not
        // cause.
        addTerminalLine(`no entry for "${symbol}" -- check the spelling, or the builtin index in website/`);
      }
    } catch (error: any) {
      addTerminalLine(`help failed: ${error.message ?? error}`, 'error');
    }
  }, []);

  // Ctrl+E. Binds to the figure export that already existed rather than
  // adding a second one; SVG because it is lossless and the format
  // `FIGURE_FORMATS` leads with. PDF and TikZ are deliberately not offered
  // from a keystroke: they cannot be produced from what the panel holds --
  // they are rendered by the engine, not converted -- so a key that
  // silently gave you a converted approximation would be worse than no key.
  const handleExportFigures = useCallback(async () => {
    if (!figureImages.length) {
      addTerminalLine('nothing to export yet -- run a script with plot or savefig first');
      return;
    }
    await saveFigureCollection('svg');
  }, [figureImages, saveFigureCollection]);

  // Ctrl+P. Prints the FIGURES, not the source.
  //
  // "the code OR the figure", per Ahmed. Which one is decided by focus,
  // because that is the only signal available that means anything: the
  // editor having focus is the user saying they are working in the code.
  // With focus anywhere else, figures win when there are any -- they are
  // what Qu produces and what usually wants printing -- and the code is
  // the fallback when there is nothing plotted yet, so the key always
  // does SOMETHING rather than reporting an empty state.
  //
  // Whichever it picks is named in the terminal. A print key that quietly
  // prints the wrong thing is worse than one that asks, and saying what it
  // did is the cheap version of asking.
  //
  // Uses the page's own print path with a print-only stylesheet (see
  // `#qu-print-area` below) rather than opening a window or an iframe:
  // a WebView is not a browser, `window.open` is not dependable in one,
  // and a popup blocked silently would look like a dead key.
  const [printMode, setPrintMode] = useState<'code' | 'figures' | 'report'>('figures');
  // The last HTML report a run produced. Held in state rather than re-read
  // on demand: the run's directory is deleted moments after the script
  // exits, so if it is not captured then it is gone.
  const [reportHtml, setReportHtml] = useState<string | null>(null);
  // Bumped to ask for a print. The actual `window.print()` happens in an
  // effect keyed on this, because `printMode` must be RENDERED before the
  // print dialog snapshots the page -- calling print() in the same tick
  // prints the previous mode's content.
  const [printRequest, setPrintRequest] = useState(0);

  const handlePrint = useCallback(() => {
    const editorFocused = !!(document.activeElement as HTMLElement | null)?.closest?.('.monaco-editor');
    const mode: 'code' | 'figures' = editorFocused || figureImages.length === 0 ? 'code' : 'figures';
    if (mode === 'code' && !code.trim()) {
      addTerminalLine('nothing to print -- the buffer is empty and no figures have been drawn');
      return;
    }
    setPrintMode(mode);
    setPrintRequest((n) => n + 1);
    addTerminalLine(
      mode === 'code'
        ? `printing ${currentTab?.name ?? 'the current buffer'}`
        : `printing ${figureImages.length} figure(s)`,
    );
  }, [figureImages, code, currentTab]);

  // Ctrl+Alt+P: print the report this run produced, with maths rendered.
  //
  // MathJax is BUNDLED and loaded from the app's own assets, never the
  // CDN. `report_builder`'s `MathJax::Cdn` emits a jsdelivr script tag
  // whose own doc comment reads "Needs the network" -- which is correct
  // for a file you mail someone and wrong for a desktop app, where it
  // would print raw TeX offline and read as a printing bug rather than a
  // network one. That is the exact defect this app removed when Monaco
  // stopped being fetched at runtime, so re-introducing it here would be
  // careless. ~1.2 MB, against the ~3 MB Monaco bundling already added.
  const mathjaxReadyRef = useRef<Promise<void> | null>(null);
  const ensureMathJax = useCallback(() => {
    if (mathjaxReadyRef.current) return mathjaxReadyRef.current;
    mathjaxReadyRef.current = new Promise<void>((resolve) => {
      // Configured BEFORE the script loads -- MathJax reads
      // `window.MathJax` at startup, so setting it afterwards is ignored.
      (window as any).MathJax = {
        tex: { inlineMath: [['\\(', '\\)']], displayMath: [['\\[', '\\]']] },
        startup: { typeset: false },
        options: { skipHtmlTags: ['script', 'noscript', 'style', 'textarea'] },
      };
      const el = document.createElement('script');
      el.src = MATHJAX_URL;
      el.async = true;
      // `onload` means the SCRIPT arrived, not that MathJax is ready --
      // its own startup is separately async, and `typesetPromise` exists
      // but never settles if called before that finishes. Measured: the
      // report rendered no maths and the print never fired, because the
      // await chain simply stopped here. `startup.promise` is the real
      // signal.
      //
      // Resolve on failure too, and on a timeout: a report with unrendered
      // TeX still prints, and a print key that hangs forever is worse than
      // one that prints something imperfect.
      const done = () => {
        const startup = (window as any).MathJax?.startup?.promise;
        if (startup && typeof startup.then === 'function') {
          startup.then(() => resolve()).catch(() => resolve());
        } else {
          resolve();
        }
      };
      el.onload = done;
      el.onerror = () => resolve();
      window.setTimeout(resolve, 8000);
      document.head.appendChild(el);
    });
    return mathjaxReadyRef.current;
  }, []);

  const openReport = useCallback(async (index: number) => {
    const path = runReports[index]?.path;
    try {
      await invoke('repl_open_report', { path });
    } catch (err) {
      addTerminalLine(`could not open the report: ${err}`, 'error');
    }
  }, [runReports]);

  const printReport = useCallback((index: number) => {
    const report = runReports[index];
    if (!report) return;
    setReportHtml(report.html);
    setPrintMode('report');
    setPrintRequest((n) => n + 1);
    addTerminalLine('printing the report');
  }, [runReports]);

  const handlePrintReport = useCallback(async () => {
    if (!reportHtml) {
      addTerminalLine(
        'no report from this session yet -- build one with report(...) and flush(r, "name.html"), then run',
      );
      return;
    }
    setPrintMode('report');
    setPrintRequest((n) => n + 1);
    addTerminalLine('printing the report');
  }, [reportHtml]);

  useEffect(() => {
    if (printRequest === 0) return;
    let cancelled = false;
    (async () => {
      // A report needs its maths typeset before the page is snapshotted,
      // and that can only happen once React has COMMITTED the report into
      // the print area -- which is exactly what this effect running means.
      //
      // Deliberately not driven by `requestAnimationFrame`: rAF does not
      // fire in a backgrounded or hidden document, so the whole chain
      // silently stalled and the key did nothing. A minimised Studio would
      // have hit the same thing.
      if (printMode === 'report') {
        await ensureMathJax();
        const area = document.getElementById('qu-print-area');
        const MJ = (window as any).MathJax;
        if (area && MJ?.typesetPromise) {
          try {
            await MJ.typesetPromise([area]);
          } catch {
            // Unrenderable maths is not a reason to refuse to print.
          }
        }
      }
      if (!cancelled) window.print();
    })();
    return () => {
      cancelled = true;
    };
  }, [printRequest, printMode, ensureMathJax]);

  // ---- "changed on disk" detection ----
  // Deliberately a poll, not a watcher: see `utils/diskWatch.ts` for why,
  // and for the two-stage rule (a stat is a gate, the bytes are the
  // verdict) that keeps a `git checkout` restoring identical content from
  // interrupting anyone.
  //
  // Everything here is keyed by PATH rather than tab id, because the tab
  // id is promoted to the path on first save (see `markFileSaved`) and a
  // baseline filed under the pre-save id would be orphaned by that.
  const diskBaselinesRef = useRef<Map<string, DiskBaseline>>(new Map());
  const [diskAlert, setDiskAlert] = useState<
    { path: string; kind: 'modified' | 'deleted'; diskContent: string; baselineContent: string } | null
  >(null);
  const [diskDiff, setDiskDiff] = useState<{ path: string; buffer: string; disk: string } | null>(null);

  // Record what is on disk RIGHT NOW as the new "unchanged". Used to seed a
  // path the first time it is seen, after a save this app itself performed
  // (which of course moves mtime), and when the user answers the banner
  // either way -- both "reload" and "keep mine" mean "stop telling me about
  // this particular disk state", they just differ in which buffer wins.
  const rebaselineFromDisk = useCallback(async (path: string): Promise<string | null> => {
    try {
      const stat = await invoke<DiskStat>('file_stat', { path });
      const content = stat.exists ? await invoke<string>('open_file', { path }) : '';
      diskBaselinesRef.current.set(path, { stat, content });
      return stat.exists ? content : null;
    } catch {
      // A stat that cannot be taken is not evidence of a change; leave the
      // baseline alone and try again on the next tick.
      return null;
    }
  }, []);

  const checkDiskForPath = useCallback(async (path: string, bufferContent: string) => {
    let stat: DiskStat;
    try {
      stat = await invoke<DiskStat>('file_stat', { path });
    } catch {
      return;
    }
    const baselines = diskBaselinesRef.current;
    const baseline = baselines.get(path);
    const verdict = classifyStat(baseline, stat);

    if (verdict === 'unchanged') {
      // First sight of this path: seed it. This bootstrap is why no open
      // path (file tree, dialog, catalog, examples) has to be hooked --
      // whichever way a file got here, its first poll establishes the
      // baseline and says nothing.
      if (!baseline) await rebaselineFromDisk(path);
      return;
    }

    if (verdict === 'deleted') {
      baselines.set(path, { stat, content: baseline?.content ?? '' });
      setDiskAlert({ path, kind: 'deleted', diskContent: '', baselineContent: baseline?.content ?? '' });
      return;
    }

    // 'recheck' / 'recreated' -- something moved, but only the bytes can
    // say whether it matters.
    let diskContent: string;
    try {
      diskContent = await invoke<string>('open_file', { path });
    } catch {
      return;
    }

    // Disk and buffer agree, so there is nothing to tell the user no
    // matter what moved the mtime. This is the case that covers THIS
    // app's own Ctrl+S -- without it every save would raise a "changed on
    // disk" banner one tick later, since the recorded baseline still held
    // the pre-save bytes. It equally covers an external tool that wrote
    // exactly what the user already has.
    if (diskContent === bufferContent) {
      baselines.set(path, { stat, content: diskContent });
      setDiskAlert((current) => (current && current.path === path ? null : current));
      return;
    }

    if (confirmChange(baseline, diskContent) === 'none') {
      // Rewritten with identical content. Adopt the new stat silently so
      // this does not re-read the file on every subsequent tick, and
      // retract any banner that was standing for an earlier state.
      baselines.set(path, { stat, content: diskContent });
      setDiskAlert((current) => (current && current.path === path ? null : current));
      return;
    }

    // Adopt the new STAT but keep the old CONTENT as the baseline: that
    // stops the next tick re-reading the file, while leaving the recorded
    // "what we last agreed with disk about" intact for the diff and for
    // `hasLocalEdits`.
    baselines.set(path, { stat, content: baseline?.content ?? '' });
    setDiskAlert({
      path,
      kind: 'modified',
      diskContent,
      // The BYTES we last agreed with disk about, kept so the banner can
      // re-evaluate `hasLocalEdits` against the LIVE buffer on every
      // render rather than freezing the answer at detection time.
      baselineContent: baseline?.content ?? '',
    });
  }, [rebaselineFromDisk]);

  // Keep the buffer text in a ref so the poll can read it without making
  // the interval re-subscribe on every keystroke.
  const bufferForDiskCheckRef = useRef(code);
  bufferForDiskCheckRef.current = code;

  useEffect(() => {
    // A PDF tab holds bytes, not text: `open_file` cannot re-read it.
    const path = currentTab?.kind === 'pdf' ? null : currentTab?.path;
    // Outside a Tauri window there is no IPC to ask, and `invoke` would
    // log a failure per tick. An untitled buffer has no disk state yet.
    if (!path || typeof (window as any).__TAURI_IPC__ === 'undefined') return;

    let cancelled = false;
    const check = () => {
      if (!cancelled) void checkDiskForPath(path, bufferForDiskCheckRef.current);
    };
    // The background interval is the only part gated on focus. A Studio
    // sitting behind another window has no user to interrupt, and the
    // moment that actually matters -- coming back to it -- is covered by
    // the `focus` listener, which fires a check of its own.
    const tick = () => {
      if (document.hasFocus()) check();
    };

    // Deliberately NOT focus-gated: switching to a file is an explicit
    // request to look at it, so it gets a fresh answer regardless of what
    // the OS thinks about window focus. Gating this too made the first
    // check silently do nothing whenever `document.hasFocus()` was false
    // for reasons unrelated to the user's attention.
    check();
    window.addEventListener('focus', check);
    const timer = window.setInterval(tick, DISK_POLL_MS);
    return () => {
      cancelled = true;
      window.removeEventListener('focus', check);
      window.clearInterval(timer);
    };
  }, [currentTab?.path, currentTab?.kind, checkDiskForPath]);

  // Take the on-disk version. Unsaved edits are only replaced after asking,
  // and the new text is one editor edit, so Ctrl+Z brings the old back. The
  // tab comes back clean because it then matches the file exactly.
  const reloadFromDisk = useCallback(async () => {
    const tab = currentTab;
    if (!tab?.path || tab.kind === 'pdf') return;
    let disk: string;
    try {
      disk = await invoke<string>('open_file', { path: tab.path });
    } catch {
      addTerminalLine(`❌ Could not re-read ${tab.path}`, 'error');
      return;
    }
    const now = () => useIDEStore.getState().tabs.find((t) => t.id === tab.id);
    const before = now();
    if (!before) return;
    const decision = decideReload(before.isDirty, disk, before.content);
    if (decision === 'ask') {
      const answer = await askChoice({
        key: `reload:${tab.id}`,
        message: `Reload "${tab.name}" and lose your changes?`,
        choices: [{ value: 'cancel', label: 'Cancel' }, { value: 'reload', label: 'Reload', look: 'danger' }],
        escape: 'cancel',
        focus: 'cancel',
      });
      if (answer !== 'reload') return;
    }
    // Read again, together with the state the disk watch compares against: the
    // file may have changed while the question was open. Only now, because
    // after a Cancel the "changed on disk" banner has to stay.
    const latest = await rebaselineFromDisk(tab.path);
    if (latest === null) {
      addTerminalLine(`❌ Could not re-read ${tab.path}`, 'error');
      return;
    }
    const current = now();
    if (!current) return;
    if (latest !== current.content) updateFileContent(tab.id, latest);
    markFileSaved(tab.id);
    setDiskAlert(null);
    setDiskDiff(null);
    addTerminalLine(
      decision === 'nothing' ? `✓ Already the same as on disk: ${tab.path}` : `✓ Reloaded from disk: ${tab.path}`,
      'success',
    );
  }, [currentTab, askChoice, rebaselineFromDisk, updateFileContent, markFileSaved]);

  // Keep the buffer. The file on disk is left exactly as it is -- this
  // does NOT write anything -- but we stop warning about this particular
  // disk state, so a LATER external change still raises the banner again.
  const keepMyVersion = useCallback(async () => {
    const path = diskAlert?.path;
    setDiskAlert(null);
    setDiskDiff(null);
    if (path) await rebaselineFromDisk(path);
  }, [diskAlert, rebaselineFromDisk]);

  // The WebView's own native Ctrl+S ("Save Page As") fires at the browser
  // level regardless of which element has focus, and Monaco's
  // `editor.addCommand` (see CodeEditor.tsx) only intercepts the key while
  // the editor itself is focused -- e.g. with focus in the sidebar/terminal,
  // or if the editor's own handling doesn't fully suppress the browser
  // default, Ctrl+S falls through to the WebView's save-page UI instead of
  // this app's save. A capturing, window-level listener guarantees we see
  // the key first and can always preventDefault, funneling into the exact
  // same `handleSave` used everywhere else (no second, divergent save path).
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      const isSaveChord = (event.ctrlKey || event.metaKey) && !event.shiftKey && !event.altKey
        && event.key.toLowerCase() === 's';
      if (!isSaveChord) return;
      event.preventDefault();
      event.stopPropagation();
      if (openQuestions.current.size === 0) handleSave();
    };
    window.addEventListener('keydown', onKeyDown, { capture: true });
    return () => window.removeEventListener('keydown', onKeyDown, { capture: true });
  }, [handleSave]);

  // Ctrl+O / the "Open" toolbar button. A browser `<input type=file>` gives
  // no reliable absolute path (even inside a Tauri WebView), so this always
  // opens as a path-less tab, keyed by filename -- reopening the
  // same-named file focuses that tab rather than duplicating it, the same
  // "focus an existing tab" behavior as any other open path.
  // ---- Open by path / drag-and-drop / viewers ----
  // One funnel for every way a file reaches Studio: the command line
  // (`get_startup_file` / `qu-open-file`), an OS file drop, the native
  // Open dialog and the file tree. Routing is by extension (see
  // `classifyPath`); opening ALWAYS adds or focuses a tab, never replaces
  // one, so a dirty buffer can never be discarded by an open -- the only
  // unsaved-changes prompt is the existing one on tab close.
  const [dropActive, setDropActive] = useState(false);

  /** Opens an in-memory file (an HTML5 `File`, no on-disk path). */
  const openFileObject = useCallback(async (file: File): Promise<boolean> => {
    const kind = classifyPath(file.name);
    if (kind === 'unsupported') {
      pushToast('warning', `Cannot open "${file.name}": only .qu, .svg and .pdf files (and plain text) are supported.`);
      return false;
    }
    const refusal = sizeRefusal(file.name, kind, file.size);
    if (refusal) { pushToast('error', refusal); return false; }
    const id = `local:${file.name}`;
    if (kind === 'pdf') {
      storeOpenFile({ id, name: file.name, path: null, content: '', isDirty: false, language: 'pdf', kind: 'pdf', bytes: new Uint8Array(await file.arrayBuffer()) });
    } else if (kind === 'svg') {
      storeOpenFile({ id, name: file.name, path: null, content: await file.text(), isDirty: false, language: 'svg', kind: 'svg' });
    } else {
      openOrFocusTab({ id, name: file.name, path: null, content: await file.text() });
    }
    addTerminalLine(`Opened: ${file.name}`, 'success');
    return true;
  }, [pushToast, storeOpenFile, openOrFocusTab]);

  /** Opens one on-disk file in the right place. Resolves true on success;
   *  failures are reported with a toast naming the file. */
  const openPath = useCallback(async (raw: string): Promise<boolean> => {
    const path = normalizePath(raw);
    const name = baseName(path);
    const kind = classifyPath(path);
    if (kind === 'unsupported') {
      pushToast('warning', `Cannot open "${name}": only .qu, .svg and .pdf files (and plain text) are supported.`);
      return false;
    }
    try {
      const stat = await invoke<{ exists: boolean; len: number }>('file_stat', { path });
      if (!stat.exists) { pushToast('error', `"${name}" does not exist.`); return false; }
      const refusal = sizeRefusal(name, kind, stat.len);
      if (refusal) { pushToast('error', refusal); return false; }
      if (kind === 'pdf') {
        const { readBinaryFile } = await import('@tauri-apps/api/fs');
        const bytes = await readBinaryFile(path);
        storeOpenFile({ id: path, name, path, content: '', isDirty: false, language: 'pdf', kind: 'pdf', bytes });
      } else {
        const content = await invoke<string>('open_file', { path });
        if (kind === 'svg') {
          storeOpenFile({ id: path, name, path, content, isDirty: false, language: 'svg', kind: 'svg' });
        } else {
          openOrFocusTab({ id: path, name, path, content });
        }
      }
      addTerminalLine(`Opened: ${path}`, 'success');
      return true;
    } catch (error: any) {
      pushToast('error', `Could not open "${name}": ${error?.message ?? error}`);
      return false;
    }
  }, [pushToast, storeOpenFile, openOrFocusTab]);
  const openPathRef = useRef(openPath);
  openPathRef.current = openPath;
  const openFileObjectRef = useRef(openFileObject);
  openFileObjectRef.current = openFileObject;

  /** The rest of a variable the kernel sent only a preview of (a large array):
   *  the first values, whole-array statistics and a profile arrive with every
   *  run; the values themselves come on request. */
  const loadFullVariable = useCallback(async (name: string) => {
    try {
      const r = await invoke<{ success?: boolean; error?: string; data?: (number | null)[]; length?: number }>(
        'repl_var',
        { name, start: 0, count: null, session: replSessionRef.current },
      );
      if (!r?.success || !r.data) {
        pushToast('error', r?.error ?? `Could not load ${name}`);
        return;
      }
      const loaded = r.data;
      const total = r.length ?? loaded.length;
      setNumericVariables((prev) =>
        prev.map((v) =>
          v.name !== name
            ? v
            : loaded.length >= total
              ? { ...v, data: loaded, truncated: undefined, length: undefined, stats: undefined, sample: undefined }
              : { ...v, data: loaded, truncated: true, length: total },
        ),
      );
    } catch (error: any) {
      pushToast('error', `Could not load ${name}: ${error?.message ?? error}`);
    }
  }, [pushToast]);

  // The DSP filter designer's "Variable from last run" source: the numeric
  // vectors of the Code tab's session, every sample read on demand.
  const signalVars = useMemo(() => signalVariables(numericVariables), [numericVariables]);
  const loadSignal = useCallback(async (name: string) => {
    const r = await invoke<{ success?: boolean; error?: string; data?: (number | null)[] }>(
      'repl_var',
      { name, start: 0, count: null, session: replSessionRef.current },
    );
    if (!r?.success || !r.data) throw new Error(r?.error ?? `no numeric variable named ${name}`);
    return r.data;
  }, []);
  // "Open in editor" from a generated design: a new tab in the Code view.
  const openCodeInEditor = useCallback((content: string, name: string) => {
    openOrFocusTab({ id: `generated:${Date.now()}`, name, path: null, content });
    setActiveTab('code');
  }, [openOrFocusTab]);

  /** A drop of several OS paths: open what is supported, toast the rest. */
  const openDroppedPaths = useCallback(async (paths: string[]) => {
    const { accepted, rejected } = routeDroppedPaths(paths);
    for (const name of rejected) {
      pushToast('warning', `Ignored "${name}": only .qu, .svg and .pdf files (and plain text) can be opened.`);
    }
    for (const a of accepted) await openPathRef.current(a.path);
  }, [pushToast]);
  const openDroppedPathsRef = useRef(openDroppedPaths);
  openDroppedPathsRef.current = openDroppedPaths;

  // Native (Tauri) side: file-drop events, `qu-open-file`, and the one-shot
  // startup-file poll. Registered BEFORE the poll so nothing can be missed.
  const lastNativeDrop = useRef(0);
  useEffect(() => {
    if (typeof (window as any).__TAURI_IPC__ === 'undefined') return;
    let dead = false;
    const unlisten: Array<() => void> = [];
    (async () => {
      try {
        const { listen } = await import('@tauri-apps/api/event');
        const add = async (name: string, cb: (payload: any) => void) => {
          const u = await listen(name, (e) => cb(e.payload));
          if (dead) u(); else unlisten.push(u);
        };
        await add('qu-open-file', (p) => { if (typeof p === 'string') void openPathRef.current(p); });
        await add('tauri://file-drop-hover', () => setDropActive(true));
        await add('tauri://file-drop-cancelled', () => setDropActive(false));
        await add('tauri://file-drop', (p) => {
          setDropActive(false);
          lastNativeDrop.current = Date.now();
          if (Array.isArray(p)) void openDroppedPathsRef.current(p as string[]);
        });
        const startup = await invoke<{ path: string | null; error: string | null } | null>('get_startup_file');
        if (startup?.path) void openPathRef.current(startup.path);
        else if (startup?.error) pushToast('error', `Could not open the file you launched Studio with: ${startup.error}`);
      } catch (e) {
        console.error('file-open wiring failed:', e);
      }
    })();
    return () => { dead = true; unlisten.forEach((u) => u()); };
  }, [pushToast]);

  // Browser side: HTML5 drops of FILES (a plain browser tab during
  // `npm run dev`, or a webview whose native drop handling is switched
  // off). Text drags are left alone so Monaco keeps handling those itself.
  const dropDepth = useRef(0);
  useEffect(() => {
    const hasFiles = (e: DragEvent) => !!e.dataTransfer && Array.from(e.dataTransfer.types || []).includes('Files');
    const onEnter = (e: DragEvent) => { if (hasFiles(e)) { dropDepth.current++; setDropActive(true); } };
    const onOver = (e: DragEvent) => { if (hasFiles(e)) { e.preventDefault(); if (e.dataTransfer) e.dataTransfer.dropEffect = 'copy'; } };
    const onLeave = (e: DragEvent) => { if (hasFiles(e)) { dropDepth.current = Math.max(0, dropDepth.current - 1); if (dropDepth.current === 0) setDropActive(false); } };
    const onDrop = (e: DragEvent) => {
      if (!hasFiles(e)) return;
      e.preventDefault();
      dropDepth.current = 0;
      setDropActive(false);
      // The native handler already took this drop (it fires first).
      if (Date.now() - lastNativeDrop.current < 600) return;
      void (async () => { for (const f of Array.from(e.dataTransfer!.files)) await openFileObjectRef.current(f); })();
    };
    window.addEventListener('dragenter', onEnter);
    window.addEventListener('dragover', onOver);
    window.addEventListener('dragleave', onLeave);
    window.addEventListener('drop', onDrop);
    return () => {
      window.removeEventListener('dragenter', onEnter);
      window.removeEventListener('dragover', onOver);
      window.removeEventListener('dragleave', onLeave);
      window.removeEventListener('drop', onDrop);
    };
  }, []);

  // The window cannot always tell that a drag ended: a drag that leaves it
  // quickly or is cancelled may send no leave/cancel event, which used to leave
  // the "Drop to open" overlay stuck on screen. While it is showing, any of
  // these clears it: Esc, a click, the pointer moving again (the OS delivers no
  // pointer events during a real drag, so one means the drag is over; a short
  // grace period skips the one that can arrive as the drag begins), or 15 s.
  const dismissDrop = useCallback(() => {
    dropDepth.current = 0;
    setDropActive(false);
  }, []);
  useEffect(() => {
    if (!dropActive) return;
    const since = Date.now();
    const onKey = (e: KeyboardEvent) => { if (e.key === 'Escape') dismissDrop(); };
    const onMove = () => { if (Date.now() - since > 400) dismissDrop(); };
    window.addEventListener('keydown', onKey, true);
    window.addEventListener('pointermove', onMove, true);
    window.addEventListener('pointerdown', dismissDrop, true);
    const failsafe = window.setTimeout(dismissDrop, 15000);
    return () => {
      window.removeEventListener('keydown', onKey, true);
      window.removeEventListener('pointermove', onMove, true);
      window.removeEventListener('pointerdown', dismissDrop, true);
      window.clearTimeout(failsafe);
    };
  }, [dropActive, dismissDrop]);

  const openSvgSource = useCallback((tab: FileTab) => {
    openOrFocusTab({ id: `source:${tab.id}`, name: `${tab.name} (source)`, path: tab.path, content: tab.content });
  }, [openOrFocusTab]);

  const openExternally = useCallback(async (path: string) => {
    try { await invoke<void>('open_in_system', { path }); }
    catch (error: any) { pushToast('error', `Could not launch the system viewer: ${error?.message ?? error}`); }
  }, [pushToast]);

  const handleOpen = async () => {
    // Native dialog first: it returns real paths, so the tab can be saved
    // in place and svg/pdf route to their viewers. The HTML <input> below is
    // only the plain-browser fallback (it never yields a path).
    if (typeof (window as any).__TAURI_IPC__ !== 'undefined') {
      try {
        const { open } = await import('@tauri-apps/api/dialog');
        const picked = await open({
          multiple: true,
          filters: [
            { name: 'Qu files', extensions: ['qu', 'svg', 'pdf'] },
            { name: 'Text', extensions: ['txt', 'md', 'csv', 'json', 'toml', 'log'] },
          ],
        });
        const list = Array.isArray(picked) ? picked : picked ? [picked] : [];
        for (const p of list) await openPath(p);
        return;
      } catch (error: any) {
        addTerminalLine(`❌ Open dialog failed: ${error?.message ?? error}`, 'error');
        return;
      }
    }
    const input = document.createElement('input');
    input.type = 'file';
    input.accept = '.qu,.txt,.svg,.pdf';
    input.onchange = async (e) => {
      const file = (e.target as HTMLInputElement).files?.[0];
      if (file) await openFileObject(file);
    };
    input.click();
  };

  // Ctrl+N / "New File": start a blank, untitled tab. `handleSave` already
  // has a dedicated "no path yet" branch (see `saveFileDialog` above) that
  // prompts a native Save As the first time this buffer is saved, exactly
  // like any other untitled-file flow. Opening a new tab never discards an
  // existing one, so this needs no unsaved-changes guard.
  const handleNewFile = () => {
    newUntitledFile();
    addTerminalLine('New file');
  };

  // Open a real folder via the native picker, then populate the file tree
  // from it using the `list_directory` Tauri command.
  const handleOpenFolder = async () => {
    let selected: string | null;
    try {
      selected = await openFolderDialog();
    } catch (error: any) {
      addTerminalLine(`❌ Folder picker failed: ${error.message ?? error}`, 'error');
      return;
    }
    if (!selected) return; // user cancelled

    setIsLoadingWorkspace(true);
    addTerminalLine(`> Opening folder: ${selected}`);
    try {
      const tree = await buildFileTree(selected);
      workspaceRef.current = selected;
      setWorkspacePath(selected);
      setFileTree(tree);
      addTerminalLine(`✓ Workspace loaded: ${selected}`, 'success');
    } catch (error: any) {
      addTerminalLine(`❌ Failed to read folder: ${error.message ?? error}`, 'error');
    } finally {
      setIsLoadingWorkspace(false);
    }
  };

  // Lists the open folder again: when a save made a new file, and when the
  // window gets the focus back (files made by a script or another program).
  // Rows are keyed by path, so expanded folders stay expanded. No spinner:
  // that would unmount the tree and collapse it.
  const treeRefresh = useRef({ running: false, again: false, took: 0, ended: 0 });
  const refreshTree = useCallback(async () => {
    const state = treeRefresh.current;
    // A listing under way may already be past the folder of a new file.
    if (state.running) { state.again = true; return; }
    state.running = true;
    do {
      state.again = false;
      const folder = workspaceRef.current;
      if (!folder) break;
      const start = performance.now();
      try {
        const tree = await buildFileTree(folder);
        if (workspaceRef.current === folder) setFileTree(tree);
      } catch {
        // The folder is gone or unreadable: keep what is shown.
      }
      state.ended = performance.now();
      state.took = state.ended - start;
    } while (state.again);
    state.running = false;
  }, []);
  useEffect(() => {
    // One call per folder: with thousands of them (or a slow network drive)
    // switching between windows must not list without a pause.
    const onFocus = () => {
      const { ended, took } = treeRefresh.current;
      if (performance.now() - ended > 10 * took) void refreshTree();
    };
    window.addEventListener('focus', onFocus);
    return () => window.removeEventListener('focus', onFocus);
  }, [refreshTree]);

  afterSaveRef.current = (path, content) => {
    if (missingFromTree(fileTree, workspaceRef.current, path)) void refreshTree();
    // The save moved the file's time and size. Without this the disk watch
    // takes it for a change by another program as soon as typing goes on, and
    // offers to reload over that typing.
    setDiskAlert((current) => (current?.path === path ? null : current));
    void invoke<DiskStat>('file_stat', { path })
      .then((stat) => { diskBaselinesRef.current.set(path, { stat, content }); })
      .catch(() => { /* the next poll compares the text itself */ });
  };

  // Clicking a file in the tree loads its contents into the editor via the
  // `open_file` Tauri command. Folders just expand/collapse (handled inside
  // FileTree itself).
  const handleFileTreeSelect = async (node: FileNode) => {
    if (node.type !== 'file') return;
    const routed = classifyPath(node.path);
    if (routed === 'svg' || routed === 'pdf') { await openPath(node.path); return; }
    try {
      const content = await invoke<string>('open_file', { path: node.path });
      openOrFocusTab({ id: node.path, name: node.name, path: node.path, content });
      addTerminalLine(`✓ Opened: ${node.path}`, 'success');
    } catch (error: any) {
      addTerminalLine(`❌ Failed to open ${node.path}: ${error.message ?? error}`, 'error');
    }
  };

  // Ctrl+O (open), Ctrl+N (new tab), Ctrl+W (close active tab, through the
  // same unsaved-changes guard as clicking a tab's own close button), and
  // Ctrl+Tab (cycle to the next tab) -- all currently dead/missing despite
  // the toolbar's own "Open (Ctrl+O)" tooltip promising otherwise. A single
  // capturing, window-level listener (same pattern as the Ctrl+S handler
  // above) so these work regardless of which element has focus.
  //
  // The 2026-09-16 keymap additions this listener reaches for are held in a
  // ref rather than listed as dependencies. Both halves of that matter:
  //
  //  - `executeCode` closes over `code`, and `handleSaveAs` (via
  //    `handleSave`) over `currentTab`. BOTH change on every keystroke, so
  //    as dependencies they would tear down and re-add a window listener on
  //    every character typed.
  //  - But merely omitting them -- which is what this effect already did
  //    for `handleOpen`/`handleNewFile` -- is a stale closure: F5 would run
  //    whatever the buffer held when the listener was installed. Silent and
  //    wrong beats noisy and right only if you never notice.
  //
  // A ref reassigned each render gives the stable subscription and the
  // current closure at once, the same pattern this file already uses for
  // `onRunCellRef` and `bufferForDiskCheckRef`.
  const keymapActionsRef = useRef({
    executeCode, handleNewFile, handleSaveAs, reloadFromDisk,
    handleExportFigures, handlePrint, handlePrintReport, toggleAiBar,
  });
  keymapActionsRef.current = {
    executeCode, handleNewFile, handleSaveAs, reloadFromDisk,
    handleExportFigures, handlePrint, handlePrintReport, toggleAiBar,
  };

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      // A question is open: no tab may change under it. The browser's own
      // meaning of these keys (reload, print) stays off as well.
      if (openQuestions.current.size > 0) {
        if (event.key === 'F5' || ((event.ctrlKey || event.metaKey) && !event.altKey && event.key.toLowerCase() !== 'c')) event.preventDefault();
        return;
      }
      // ---- Function keys, handled BEFORE the Ctrl guard below ----
      // F5/F2/F1 carry no modifier, so the `ctrlKey` test would return
      // early on them.
      //
      // F5 and Ctrl+F5 are the WebView's own reload and hard-reload. Until
      // now they reloaded Qu Studio itself -- losing every unsaved buffer
      // behind nothing but a `beforeunload` prompt -- so claiming them is
      // a safety fix as much as a keybinding.
      if (event.key === 'F5') {
        event.preventDefault();
        if (event.ctrlKey || event.metaKey) {
          // Run-cell needs the cursor, which only the editor knows, so it
          // is bound in CodeEditor.tsx. Deliberately NO stopPropagation:
          // this exists purely to kill the hard-reload, and the event must
          // still reach Monaco's own Ctrl+F5 command.
          return;
        }
        keymapActionsRef.current.executeCode();
        return;
      }
      if (event.key === 'F2' && !event.ctrlKey && !event.metaKey && !event.altKey) {
        // Monaco binds F2 to `editor.action.rename`, which in a Qu buffer
        // has no rename provider behind it and can only report failure.
        // Ahmed's ruling drops it, so this DOES stopPropagation -- unlike
        // the F5 guard above -- to keep the editor from also acting.
        event.preventDefault();
        event.stopPropagation();
        setCommandPaletteOpen((o) => !o);
        return;
      }

      // Ctrl+Alt+P, BEFORE the guard below, which rejects anything with
      // Alt held. Prints the report this run produced.
      if (event.altKey && (event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'p') {
        event.preventDefault();
        event.stopPropagation();
        void keymapActionsRef.current.handlePrintReport();
        return;
      }
      if (!(event.ctrlKey || event.metaKey) || event.altKey) return;
      const key = event.key.toLowerCase();
      if (key === 'r' && !event.shiftKey) {
        // The WebView's reload, claimed for the same reason as F5: it
        // discarded the whole session. Reads as "reload the file from
        // disk", the editor sense, which is the action this app already
        // has -- see `reloadFromDisk`, shared with the changed-on-disk
        // banner so there is one reload path, not two.
        event.preventDefault();
        event.stopPropagation();
        void keymapActionsRef.current.reloadFromDisk();
      } else if (key === 't' && !event.shiftKey) {
        // A second binding for new-tab alongside Ctrl+N, per the keymap.
        event.preventDefault();
        keymapActionsRef.current.handleNewFile();
      } else if (key === 'e' && !event.shiftKey) {
        event.preventDefault();
        void keymapActionsRef.current.handleExportFigures();
      } else if (key === 'p' && !event.shiftKey) {
        // Ctrl+P is the WebView's own print, which would print the entire
        // app chrome -- sidebar, terminal and all. Claimed so it prints the
        // figures instead. Ctrl+SHIFT+P is the command palette and is
        // handled further down; the `!event.shiftKey` guard is what keeps
        // these two apart.
        event.preventDefault();
        event.stopPropagation();
        keymapActionsRef.current.handlePrint();
      } else if (key === 's' && event.shiftKey) {
        event.preventDefault();
        event.stopPropagation();
        void keymapActionsRef.current.handleSaveAs();
      } else if (key === 'i' && !event.shiftKey && aiOnRef.current) {
        // While AI is off the key keeps the editor's own meaning.
        event.preventDefault();
        event.stopPropagation();
        keymapActionsRef.current.toggleAiBar();
      } else if (key === 'o' && !event.shiftKey) {
        event.preventDefault();
        handleOpen();
      } else if (key === 'n' && !event.shiftKey) {
        event.preventDefault();
        handleNewFile();
      } else if (key === 'w' && !event.shiftKey) {
        event.preventDefault();
        const id = useIDEStore.getState().activeFileId;
        if (id) closeTabWithGuard(id);
      } else if (event.key === 'Tab') {
        event.preventDefault();
        cycleActiveFile(event.shiftKey ? -1 : 1);
      } else if (key === 'p' && event.shiftKey) {
        // Ctrl+Shift+P -- the conventional Command Palette binding, not
        // claimed by anything else in this app.
        event.preventDefault();
        setCommandPaletteOpen((o) => !o);
      }
    };
    window.addEventListener('keydown', onKeyDown, { capture: true });
    return () => window.removeEventListener('keydown', onKeyDown, { capture: true });
  }, [closeTabWithGuard, cycleActiveFile]);

  // Unsaved-work guard for a plain browser tab (`npm run dev`); the desktop
  // window is guarded separately, below.
  useEffect(() => {
    const onBeforeUnload = (event: BeforeUnloadEvent) => {
      if (tabs.some((t) => t.isDirty)) {
        event.preventDefault();
        event.returnValue = '';
      }
    };
    window.addEventListener('beforeunload', onBeforeUnload);
    return () => window.removeEventListener('beforeunload', onBeforeUnload);
  }, [tabs]);

  // ---- Autosave + crash recovery (localStorage) ----
  // A debounced snapshot of every unsaved tab, and a one-time restore offer on
  // startup. This is a safety net for an unclean exit (crash, force-quit,
  // shutdown), not a substitute for `handleSave`.
  const [windowId] = useState(() => `${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 10)}`);
  const uncoveredRef = useRef('');
  // Set once the user chose Discard at close: a pending autosave must not
  // write the discarded text back in the moment before the window goes.
  const discardedRef = useRef(false);
  const persistRecovery = useCallback(() => {
    if (discardedRef.current) return;
    try {
      const skipped = writeRecovery(localStorage, windowId, useIDEStore.getState().tabs).join(', ');
      if (skipped && skipped !== uncoveredRef.current) {
        pushToast('warning', `No recovery copy for ${skipped}: too large. Save to keep your work.`);
      }
      uncoveredRef.current = skipped;
    } catch { /* storage unavailable: autosave is best-effort, never fatal */ }
  }, [windowId, pushToast]);

  useEffect(() => {
    // Removing is immediate (a save must not leave a stale copy behind);
    // writing waits for a pause in the typing.
    if (!tabs.some((t) => t.isDirty)) { persistRecovery(); return; }
    const timer = setTimeout(persistRecovery, 1500);
    return () => clearTimeout(timer);
  }, [tabs, persistRecovery]);

  const offerRecovery = async () => {
    const drop = (records: RecoveryRecord[]) => records.forEach((r) => localStorage.removeItem(r.key));
    await claimWindow(windowId, navigator.locks);
    let found: RecoveryRecord[] = [];
    // After a crash the old page can count as running for a moment longer than
    // its window did, so a record of a running window is looked at again.
    for (let attempt = 0; ; attempt++) {
      found = readRecovery(localStorage, await liveWindows(windowId, navigator.locks));
      const all = readRecovery(localStorage, new Set([windowId]));
      if (found.length === all.length || attempt === 3) break;
      await new Promise((resolve) => setTimeout(resolve, 1000));
    }
    drop(found.filter((r) => r.tabs.length === 0));
    found = found.filter((r) => r.tabs.length > 0);
    if (found.length === 0) return;
    const answer = await askChoice({
      key: 'recovery',
      message: `Restore unsaved work from last time? (${found.flatMap((r) => r.tabs).map((t) => t.name).join(', ')})`,
      choices: [{ value: 'discard', label: 'Discard', look: 'danger' }, { value: 'restore', label: 'Restore', look: 'primary' }],
      focus: 'restore',
    });
    // Another window started since may have asked, and been answered, too.
    found = found.filter((r) => localStorage.getItem(r.key) !== null);
    if (answer !== 'restore') { drop(found); return; }
    if (found.length === 0) {
      addTerminalLine('Already restored or discarded in another Qu Studio window.');
      return;
    }
    found.flatMap((r) => r.tabs).forEach((snapshot, index) => {
      const place = placeRecovered(useIDEStore.getState().tabs, snapshot, `recovered:${Date.now()}-${index}`);
      if ('into' in place) {
        updateFileContent(place.into, snapshot.content);
        setActiveFileId(place.into);
      } else {
        storeOpenFile({ ...place, name: snapshot.name, content: snapshot.content, isDirty: true, language: 'qu' });
      }
    });
    // Its own copy first: the old records are the only one until then. What
    // does not fit beside them is written once they are gone.
    writeRecovery(localStorage, windowId, useIDEStore.getState().tabs);
    drop(found);
    persistRecovery();
    addTerminalLine('✓ Restored unsaved work from a previous session', 'success');
  };
  const recoveryOffered = useRef(false);
  useEffect(() => {
    if (recoveryOffered.current) return;
    recoveryOffered.current = true;
    offerRecovery().catch((error) => console.error('recovery check failed:', error));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // ---- Closing the window ----
  // Tauri does not wait for 'beforeunload', so the Rust side holds the window
  // open while there is unsaved work and asks here (see close_guard.rs).
  const closingRef = useRef(false);
  const onCloseRequested = async () => {
    void invoke('close_guard_ack').catch(() => {});
    if (closingRef.current) return;
    closingRef.current = true;
    try {
      persistRecovery();
      const dirty = useIDEStore.getState().tabs.filter((t) => t.isDirty);
      const names = dirty.map((t) => t.name).join(', ');
      const outcome = await resolveWindowClose(unsavedHost(() => askUnsaved(
        'window-close',
        dirty.length === 1 ? `"${names}" has unsaved changes.` : `${dirty.length} files have unsaved changes: ${names}`,
        dirty.length === 1 ? 'Save' : 'Save all',
        true,
      )));
      if (outcome === 'keep') return;
      // Only this window's record: one still waiting for its answer is not
      // what was discarded.
      discardedRef.current = true;
      localStorage.removeItem(recoveryKey(windowId));
      await invoke('close_guard_confirm');
    } catch (error: any) {
      discardedRef.current = false;
      persistRecovery();
      addTerminalLine(`❌ Could not close: ${error?.message ?? error}`, 'error');
    } finally {
      closingRef.current = false;
    }
  };
  const onCloseRequestedRef = useRef(onCloseRequested);
  onCloseRequestedRef.current = onCloseRequested;

  const [closeListening, setCloseListening] = useState(false);
  useEffect(() => {
    if (typeof (window as any).__TAURI_IPC__ === 'undefined') return;
    let dead = false;
    let unlisten: (() => void) | null = null;
    void (async () => {
      try {
        const { listen } = await import('@tauri-apps/api/event');
        const u = await listen('qu-close-requested', () => { void onCloseRequestedRef.current(); });
        if (dead) u();
        else { unlisten = u; setCloseListening(true); }
      } catch { /* no window to guard */ }
    })();
    return () => { dead = true; unlisten?.(); };
  }, []);
  const anyDirty = tabs.some((t) => t.isDirty);
  useEffect(() => {
    // Only once the listener is in place: from here on the window asks.
    if (closeListening) void invoke('close_guard_report', { dirty: anyDirty }).catch(() => {});
  }, [closeListening, anyDirty]);

  // ---- Command Palette (Ctrl+Shift+P) ----
  // Adapts real, already-wired app actions into `CommandPalette`'s
  // `Command` shape rather than inventing a second command-registration
  // mechanism.
  const paletteCommands: PaletteCommand[] = useMemo(() => [
    { id: 'open', label: 'Open File', description: 'Open a file into a new tab', shortcut: ['Ctrl', 'O'], icon: <FolderOpen size={16} />, category: 'File', action: handleOpen },
    { id: 'new-tab', label: 'New Tab', description: 'Start a blank, untitled tab', shortcut: ['Ctrl', 'N'], icon: <FilePlus size={16} />, category: 'File', action: handleNewFile },
    { id: 'save', label: 'Save', description: 'Save the active tab', shortcut: ['Ctrl', 'S'], icon: <Save size={16} />, category: 'File', action: () => handleSave() },
    {
      id: 'close-tab', label: 'Close Tab', description: 'Close the active tab', shortcut: ['Ctrl', 'W'], icon: <X size={16} />, category: 'File',
      action: () => { if (activeFileId) closeTabWithGuard(activeFileId); },
    },
    { id: 'next-tab', label: 'Next Tab', description: 'Cycle to the next open tab', shortcut: ['Ctrl', 'Tab'], icon: <ChevronRight size={16} />, category: 'File', action: () => cycleActiveFile(1) },
    { id: 'run', label: 'Run', description: 'Execute the active tab', shortcut: ['Ctrl', 'Enter'], icon: <Play size={16} />, category: 'Run', action: () => executeCode() },
    {
      id: 'run-cell', label: 'Run First Cell',
      description: 'Run cell 1 of the active tab (place the cursor in another cell and press Shift+Enter to run that one instead)',
      icon: <Play size={16} />, category: 'Run',
      action: () => {
        const cells = parseCells(code);
        if (cells.length === 0) return;
        handleRunCell({ cell: cells[0], prefixCode: getPrefixSource(code, cells, 0) });
      },
    },
    { id: 'toggle-theme', label: 'Toggle Theme', description: `Switch to ${resolvedTheme === 'dark' ? 'light' : 'dark'}`, icon: <Sparkles size={16} />, category: 'View', action: toggleTheme },
    ...(aiOn
      ? [
          { id: 'open-mascot', label: 'Open Qu-bot', description: 'Ask about Qu and your code', icon: <Sparkles size={16} />, category: 'AI', action: () => setMascotOpenToken(Date.now()) },
          {
            id: 'ai-assist', label: selection ? 'AI: Change the selection' : 'AI: Write code', shortcut: ['Ctrl', 'I'],
            icon: <Wand2 size={16} />, category: 'AI', action: () => { if (toEditor()) setAiPromptOpen(true); },
          },
          { id: 'ai-review', label: 'AI: Review this file', description: 'A list of possible mistakes, each with its line', icon: <Sparkles size={16} />, category: 'AI', action: reviewFile },
          { id: 'ai-faster', label: 'AI: Make this file faster', description: 'The same results in less time, measured by Qu', icon: <Sparkles size={16} />, category: 'AI', action: makeFaster },
          {
            id: 'ai-settings', label: 'AI: Settings',
            description: 'Services, models, keys, the daily limit, and what was sent',
            icon: <Settings size={16} />, category: 'AI', action: () => setAiSettingsOpen(true),
          },
          {
            id: 'ai-turn-off', label: 'AI: Turn off',
            description: 'Stop all AI features now; nothing more is sent anywhere',
            icon: <Settings size={16} />, category: 'AI', action: turnAiOff,
          },
        ]
      : [
          {
            id: 'ai-turn-on', label: 'AI: Turn on',
            description: 'Opens settings, where the AI assistant can be switched on (it is off by default)',
            icon: <Settings size={16} />, category: 'AI', action: () => setAiSettingsOpen(true),
          },
        ]),
  ], [handleSave, activeFileId, closeTabWithGuard, cycleActiveFile, code, resolvedTheme, toggleTheme, selection, aiOn, ai, toEditor, turnAiOff, reviewFile, makeFaster]);

  return (
    <div
      className="qu-shell h-screen w-screen overflow-hidden flex flex-col"
      style={{ background: 'var(--qu-shell-bg)', color: 'var(--qu-text)' }}
    >
      {/* Top Bar */}
      <div
        className="qu-topbar h-14 flex-shrink-0 flex items-center justify-between gap-3 px-4 border-b backdrop-blur-xl"
        style={{ background: 'var(--qu-shell-panel)', borderColor: 'var(--qu-border)' }}
      >
        <div className="flex items-center gap-3 min-w-0">
          {/* Wordmark. The tagline sat at the same weight as the mode tabs
              beside it and competed with them for the first read; it is
              the one thing on this bar nobody ever needs to act on, so it
              drops to the muted tone and gets out of the way. */}
          <div className="flex items-center gap-2.5">
            <div
              className="w-8 h-8 rounded-lg flex items-center justify-center flex-shrink-0"
              style={{ background: 'var(--qu-accent-solid)' }}
            >
              <Cpu size={18} className="text-white" />
            </div>
            <div className="leading-tight qu-wordmark-text">
              <div className="font-semibold text-[15px] tracking-tight whitespace-nowrap">Qu Studio</div>
              <div className="qu-tagline text-[11px] whitespace-nowrap" style={{ color: 'var(--qu-muted)' }}>
                Signal Processing &amp; ML IDE
              </div>
            </div>
          </div>

          <div className="h-7 w-px" style={{ background: 'var(--qu-border)' }} />

          {/* Mode Tabs.
              Was seven verbatim copies of the same button, each carrying
              its own colour ternary -- which is how the inactive hover
              came to be `bg-[#1c2740]/50`, a dark navy that only ever
              made sense against the old dark editor and that painted a
              near-black smear across the white top bar in light mode.
              One list, one `.qu-modetab` rule (index.css), so an eighth
              tab cannot disagree with the other seven. `aria-selected` on
              a real tablist also gives the row the semantics it was
              already miming with colour alone. */}
          <div className="qu-modetabs flex items-center gap-0.5 min-w-0 overflow-x-auto" role="tablist" aria-label="Workspace mode">
            {MODE_TABS.map(({ id, label, icon: Icon }) => (
              <button
                key={id}
                role="tab"
                aria-selected={activeTab === id}
                onClick={() => setActiveTab(id)}
                className="qu-modetab flex-shrink-0"
                title={label}
              >
                <Icon size={14} />
                <span className="qu-modetab-label">{label}</span>
              </button>
            ))}
          </div>
        </div>

        {/* Right-hand action cluster.
            Eight controls used to sit here at one uniform weight, which
            made the bar read as a wall of icons with a blue button
            somewhere in it. They are three different KINDS of action, so
            they are now three groups separated by the same hairline the
            left side already uses: what you are doing now (AI, Run),
            what you do to the file (new/save/history/open), and what is
            always available (palette, reference, theme). Grouping is the
            cheapest hierarchy available on a toolbar and it costs no
            space. */}
        <div className="qu-topbar-actions flex items-center gap-1.5 flex-shrink-0">
          {/* AI Assist: generate new code from a description (no selection)
              or transform the current selection (Task 3). Opens the small
              instruction bar below the top bar rather than a full modal --
              the actual review happens in AiDiffModal once a suggestion
              comes back. */}
          <AiAssistButton enabled={aiOn} hasSelection={!!selection} pressed={aiPromptOpen} onClick={toggleAiBar} />

          {/* Run Button — hidden for the Designer tab, which owns its own
              Design/Code/Run workflow (`GuiDesignerPanel`'s own Run
              sub-tab); this button executes the CODE EDITOR's content,
              which has nothing to do with a designed form and was
              confusing to have alongside a second, unrelated "Run". */}
          {activeTab !== 'designer' && (
          <button
            onClick={() => executeCode()}
            disabled={executionState.isRunning}
            className="qu-bar-button is-primary"
          >
            {executionState.isRunning ? (
              <Loader size={16} className="animate-spin" />
            ) : (
              <Play size={16} />
            )}
            {executionState.isRunning ? 'Running…' : 'Run'}
          </button>
          )}

          {/* Stop: a script can run for as long as it likes (a monitor loop
              never ends on its own), so a run in flight can be ended. */}
          {activeTab !== 'designer' && executionState.isRunning && (
          <button
            onClick={() => stopRun()}
            className="qu-bar-button"
            title="Stop the running script (ends the interpreter; session variables are cleared)"
          >
            <Square size={16} />
            Stop
          </button>
          )}

          {/* Restart the Run button's persistent kernel (see `repl_bridge.rs`):
              kills the live interpreter and clears the Variables/Figures
              panels, so the next Run starts from a genuinely empty session.
              Hidden alongside Run for the Designer tab, for the same reason. */}
          {activeTab !== 'designer' && (
          <button
            onClick={() => restartKernel()}
            disabled={executionState.isRunning}
            className="qu-bar-icon"
            title="Restart the persistent kernel (clears all session state)"
          >
            <RotateCcw size={16} />
          </button>
          )}

          <div className="h-6 w-px mx-1" style={{ background: 'var(--qu-border)' }} />

          <button onClick={handleNewFile} className="qu-bar-icon" title="New File (Ctrl+N)">
            <FilePlus size={17} />
          </button>

          <button onClick={() => handleSave()} className="qu-bar-icon" title="Save (Ctrl+S)">
            <Save size={17} />
          </button>

          {currentTab?.path && (
            <button
              onClick={() => setShowVersionHistory(true)}
              className="qu-bar-icon"
              title="Version history"
            >
              <History size={17} />
            </button>
          )}

          <button onClick={handleOpen} className="qu-bar-icon" title="Open (Ctrl+O)">
            <FolderOpen size={17} />
          </button>

          <div className="h-6 w-px mx-1" style={{ background: 'var(--qu-border)' }} />

          <button
            onClick={() => setCommandPaletteOpen(true)}
            className="qu-bar-icon"
            title="Command Palette (Ctrl+Shift+P)"
          >
            <CommandIcon size={17} />
          </button>

          <button
            onClick={() => setShowHelpBrowser(true)}
            className="qu-bar-icon"
            title="Browse Qu's builtin reference"
          >
            <BookOpen size={17} />
          </button>

          <ThemeToggle className="qu-bar-icon" />
        </div>
      </div>

      {/* AI Assist instruction bar -- Task 3 (generate/transform). Shows
          whether there's a live selection (transform mode) or not (generate
          mode) so the user knows which behavior Enter/Submit will trigger. */}
      <AiAssistBar
        enabled={aiOn}
        open={aiPromptOpen}
        hasSelection={!!selection}
        instruction={aiInstruction}
        onInstruction={setAiInstruction}
        onSubmit={submitAiInstruction}
        onQuick={quickAiTask}
        onClose={() => setAiPromptOpen(false)}
      />

      {/* Main Content */}
      <div className="flex-1 flex overflow-hidden">
        {activeTab === 'interactive' ? (
          <InteractiveModePanel theme={resolvedTheme as 'light' | 'dark'} invoke={invoke} onOpenInEditor={openCodeInEditor} />
        ) : activeTab === 'seriplot' ? (
          <LiveSerialPlotPanel theme={resolvedTheme as 'light' | 'dark'} invoke={invoke} onOpenInEditor={openCodeInEditor} />
        ) : activeTab === 'designer' ? (
          <GuiDesignerPanel theme={resolvedTheme as 'light' | 'dark'} invoke={invoke} />
        ) : activeTab === 'fit' ? (
          <CurveFitPanel
            theme={resolvedTheme as 'light' | 'dark'}
            invoke={invoke}
            signalVars={signalVars}
            loadSignal={loadSignal}
            onOpenInEditor={openCodeInEditor}
          />
        ) : activeTab === 'loop' ? (
          <LoopPanel
            theme={resolvedTheme as 'light' | 'dark'}
            invoke={invoke}
            editorFile={loopEditorFile}
            onOpenInEditor={openCodeInEditor}
          />
        ) : activeTab === 'linalg' ? (
          <LinAlgPanel
            theme={resolvedTheme as 'light' | 'dark'}
            invoke={invoke}
            numericVars={numericVariables}
            loadVar={loadSignal}
            onOpenInEditor={openCodeInEditor}
          />
        ) : activeTab === 'dsp' ? (
          <DspWorkbenchPanel
            theme={resolvedTheme as 'light' | 'dark'}
            invoke={invoke}
            signalVars={signalVars}
            loadSignal={loadSignal}
            onOpenInEditor={openCodeInEditor}
          />
        ) : activeTab === 'ml' ? (
          <MlLabPanel
            theme={resolvedTheme as 'light' | 'dark'}
            invoke={invoke}
            templates={ML_ALGORITHMS}
            variables={numericVariables}
            onOpenInEditor={openCodeInEditor}
          />
        ) : (
        <>
        {/* Sidebar - Templates */}
        {sidebarOpen && (
          <div
            className="qu-sidebar w-72 flex-shrink-0 border-r overflow-y-auto"
            style={{ background: 'var(--qu-shell-panel)', borderColor: 'var(--qu-border)' }}
          >
            {activeTab === 'code' && (
              <div className="p-3">
                {outline.length > 0 && (
                  <div className="mb-4">
                    <div className="qu-side-heading">Outline</div>
                    {outline.map((sym) => (
                      <button
                        key={`${sym.line}:${sym.name}`}
                        onClick={() => setRevealLineRequest({ line: sym.line, token: Date.now() })}
                        className="qu-side-row flex w-full items-baseline gap-2 px-2 py-1 text-left text-xs"
                        style={{ paddingLeft: sym.kind === 'cell' ? 8 : 18 }}
                        title={`Line ${sym.line}`}
                      >
                        <span className="w-3 flex-shrink-0 text-center font-mono" style={{ color: 'var(--qu-muted)' }}>
                          {sym.kind === 'function' ? 'ƒ' : sym.kind === 'cell' ? '▸' : '§'}
                        </span>
                        <span className={`min-w-0 flex-1 truncate ${sym.kind === 'function' ? 'font-mono' : 'font-medium'}`}>
                          {sym.name}
                          {sym.detail && <span style={{ color: 'var(--qu-muted)' }}>{sym.detail}</span>}
                        </span>
                        <span className="flex-shrink-0 tabular-nums" style={{ color: 'var(--qu-muted)' }}>{sym.line}</span>
                      </button>
                    ))}
                  </div>
                )}
                {callGraph.functions.length > 0 && (
                  <div className="mb-4" aria-label="Call graph">
                    <div className="qu-side-heading" title="Which of this file's functions each one calls. ƒ jumps to the definition, → to the first call.">Call graph</div>
                    {[{ name: null as string | null, line: 0, calls: callGraph.script, callers: [] as string[], recursive: false }, ...callGraph.functions]
                      .filter((fn) => fn.name !== null || fn.calls.length > 0)
                      .map((fn) => (
                        <div key={fn.name ?? '(script)'} className="mb-1">
                          {fn.name === null ? (
                            <div className="px-2 py-1 text-xs font-medium" style={{ color: 'var(--qu-muted)' }}>script (top level)</div>
                          ) : (
                            <button
                              onClick={() => setRevealLineRequest({ line: fn.line, token: Date.now() })}
                              className="qu-side-row flex w-full items-baseline gap-2 px-2 py-1 text-left text-xs"
                              title={`Defined on line ${fn.line}${fn.callers.length ? `; called by ${fn.callers.join(', ')}` : '; not called by another function in this file'}`}
                            >
                              <span className="w-3 flex-shrink-0 text-center font-mono" style={{ color: 'var(--qu-muted)' }}>ƒ</span>
                              <span className="min-w-0 flex-1 truncate font-mono">
                                {fn.name}
                                {fn.recursive && <span style={{ color: 'var(--qu-muted)' }}> ↻</span>}
                              </span>
                              <span className="flex-shrink-0 tabular-nums" style={{ color: 'var(--qu-muted)' }}>
                                {fn.callers.length ? `${fn.callers.length} caller${fn.callers.length > 1 ? 's' : ''}` : ''}
                              </span>
                            </button>
                          )}
                          {fn.calls.filter((c) => c.name !== fn.name).map((c) => (
                            <button
                              key={c.name}
                              onClick={() => setRevealLineRequest({ line: c.line, token: Date.now() })}
                              className="qu-side-row flex w-full items-baseline gap-2 py-0.5 pr-2 text-left text-xs"
                              style={{ paddingLeft: 26 }}
                              title={`${c.kind === 'ref' ? 'Passed as a value' : 'Called'} on line ${c.line}${c.count > 1 ? ` (${c.count} places)` : ''}`}
                            >
                              <span className="flex-shrink-0" style={{ color: 'var(--qu-muted)' }}>{c.kind === 'ref' ? '⇢' : '→'}</span>
                              <span className="min-w-0 flex-1 truncate font-mono">{c.name}</span>
                              <span className="flex-shrink-0 tabular-nums" style={{ color: 'var(--qu-muted)' }}>
                                {c.count > 1 ? `×${c.count} ` : ''}{c.line}
                              </span>
                            </button>
                          ))}
                        </div>
                      ))}
                  </div>
                )}
                <div className="qu-side-heading">
                  Signal Processing
                </div>
                {SIGNAL_PROCESSING_EXAMPLES.map(tool => (
                  <button
                    key={tool.id}
                    onClick={() => loadTemplate(tool.id, tool.name, tool.template)}
                    className="qu-side-card mb-2"
                  >
                    <div className="flex items-center gap-2 mb-1">
                      {tool.icon}
                      <span className="font-medium">{tool.name}</span>
                    </div>
                    <div className="text-xs" style={{ color: 'var(--qu-muted)' }}>
                      {tool.description}
                    </div>
                  </button>
                ))}

                {catalogEntries.length > 0 && (
                  <>
                    <div className="qu-side-heading mt-5">
                      Catalog
                    </div>
                    {/* Grouped by subject and collapsible, rather than 57
                        raw filenames in one alphabetical run -- Arduino's
                        `File > Examples` is the reference. Each group starts
                        collapsed except the first, so the list opens as a
                        readable table of contents instead of a wall. */}
                    {groupCatalog(catalogEntries).map(({ category, items }, groupIndex) => {
                      const open = openCategories[category] ?? groupIndex === 0;
                      const Icon = CATEGORY_ICONS[CATEGORY_ICON[category]] ?? FileCode;
                      return (
                        <div key={category} className="mb-1">
                          <button
                            onClick={() => setOpenCategories(prev => ({ ...prev, [category]: !open }))}
                            className="qu-side-row w-full text-left px-2 py-1.5 text-xs font-medium flex items-center gap-2"
                          >
                            <ChevronRight
                              size={12}
                              className={cn("transition-transform duration-150 flex-shrink-0", open && "rotate-90")}
                            />
                            <Icon size={13} className="flex-shrink-0 opacity-70" />
                            <span className="truncate">{category}</span>
                            <span className="ml-auto tabular-nums text-[10px]" style={{ color: 'var(--qu-muted)' }}>
                              {items.length}
                            </span>
                          </button>
                          {open && items.map(entry => (
                            <button
                              key={entry.path}
                              onClick={() => loadCatalogFile(entry)}
                              title={entry.name}
                              className="qu-side-row w-full text-left pl-8 pr-3 py-1.5 text-sm flex items-center gap-2"
                            >
                              <span className="truncate">{catalogTitle(entry.name)}</span>
                            </button>
                          ))}
                        </div>
                      );
                    })}
                  </>
                )}

                {snippetEntries.length > 0 && (
                  <>
                    <div className="qu-side-heading mt-5">
                      Snippets (insert at cursor)
                    </div>
                    {snippetEntries.map(entry => (
                      <button
                        key={entry.path}
                        onClick={() => insertSnippet(entry)}
                        title={entry.desc || entry.name}
                        className="qu-side-card mb-1 px-3 py-2"
                      >
                        <div className="text-sm font-medium">{entry.name}</div>
                        {entry.desc && (
                          <div className="text-xs" style={{ color: 'var(--qu-muted)' }}>
                            {entry.desc}
                          </div>
                        )}
                      </button>
                    ))}
                  </>
                )}
              </div>
            )}

            {activeTab === 'files' && (
              <div className="p-3 h-full flex flex-col">
                <button
                  onClick={handleOpenFolder}
                  disabled={isLoadingWorkspace}
                  className="qu-side-action w-full mb-3"
                >
                  {isLoadingWorkspace ? (
                    <Loader size={14} className="animate-spin" />
                  ) : (
                    <FolderOpen size={14} />
                  )}
                  {isLoadingWorkspace ? 'Loading...' : 'Open Folder'}
                </button>

                {workspacePath ? (
                  <>
                    <div className="text-xs mb-2 truncate" style={{ color: 'var(--qu-muted)' }} title={workspacePath}>
                      {workspacePath}
                    </div>
                    <div className="flex-1 overflow-hidden">
                      <FileTree
                        files={fileTree}
                        selectedFile={currentFilePath ?? undefined}
                        onSelect={handleFileTreeSelect}
                        theme={resolvedTheme as 'light' | 'dark'}
                      />
                    </div>
                  </>
                ) : (
                  <div className="qu-inspector qu-empty" data-theme={resolvedTheme}>
                    <Folder size={28} />
                    <strong>Browse a project</strong>
                    <p>
                      Open a folder and its .qu files appear here, one click from
                      the editor.
                    </p>
                  </div>
                )}
              </div>
            )}
          </div>
        )}

        {/* Editor Area */}
        <div className="flex-1 flex flex-col min-w-0">
          <TabBar
            tabs={tabs.map((t) => ({ id: t.id, name: t.name, isDirty: t.isDirty }))}
            activeTabId={activeFileId ?? ''}
            onTabClick={(id) => setActiveFileId(id)}
            onTabClose={(id) => closeTabWithGuard(id)}
          />
          {currentTab?.kind === 'svg' ? (
            <SvgViewer
              key={currentTab.id}
              svg={currentTab.content}
              name={currentTab.name}
              path={currentTab.path}
              onViewSource={() => openSvgSource(currentTab)}
            />
          ) : currentTab?.kind === 'pdf' && currentTab.bytes ? (
            <PdfViewer
              key={currentTab.id}
              data={currentTab.bytes}
              name={currentTab.name}
              path={currentTab.path}
              onOpenExternal={currentTab.path ? () => openExternally(currentTab.path!) : undefined}
            />
          ) : (
          <CodeEditor
            value={code}
            modelKey={editorModel}
            onChange={onEditorChange}
            language="qu"
            onRun={() => executeCode()}
            onRunCell={handleRunCell}
            onRunSelection={handleRunSelection}
            onHelpRequest={handleHelpRequest}
            onSave={() => handleSave()}
            insertRequest={snippetInsertRequest}
            replaceRangeRequest={replaceRangeRequest}
            revealLineRequest={revealLineRequest}
            onCheckSyntax={isQuSource ? checkSyntax : undefined}
            onEditorHelp={isQuSource ? editorHelp : undefined}
            runtimeMarkers={runtimeMarkers}
            onSelectionChange={setSelection}
            onCursorPositionChange={(line, column) =>
              setCursorPosition((p) => (p.line === line && p.column === column ? p : { line, column }))
            }
            theme={resolvedTheme as any}
            onInlineComplete={aiOn ? suggest : undefined}
            autoTriggerInlineComplete={aiOn && !!ai.service?.suggests}
          />
          )}

          {/* "Changed on disk" banner. Deliberately an inline strip in the
              same shape as the error banner below -- NOT a modal. An
              external change is not an emergency and the user may well
              want to keep reading their own buffer before deciding, so
              nothing here steals focus, blocks typing, or has to be
              dismissed before the editor can be used again. It is also
              per-path (`diskAlert.path === currentTab?.path`), so
              switching tabs hides it rather than showing one file's
              warning above another file's text.

              Tailwind's amber-300/red-400 text on an amber-500/10 fill is
              legible on a dark editor and very nearly invisible on a white
              one -- the tint and the type were both picked in the one
              theme this banner ever got looked at in. The `.qu-banner`
              token pair carries a readable foreground in both. */}
          {diskAlert && diskAlert.path === currentTab?.path && (
            <div className="qu-banner" data-kind="warning">
              <AlertCircle size={16} className="flex-shrink-0" />
              <span className="text-xs truncate flex-1" title={diskAlert.path}>
                {diskAlert.kind === 'deleted'
                  ? 'This file was deleted on disk. Your buffer is still here — save to write it back.'
                  : hasLocalEdits(diskAlert.baselineContent, code)
                    ? 'Changed on disk, and you have unsaved edits here. Compare before choosing.'
                    : 'Changed on disk since it was opened here.'}
              </span>
              {diskAlert.kind === 'modified' ? (
                <>
                  <button
                    onClick={() => setDiskDiff({ path: diskAlert.path, buffer: code, disk: diskAlert.diskContent })}
                    className="qu-banner-secondary flex-shrink-0"
                  >
                    Show diff
                  </button>
                  <button
                    onClick={reloadFromDisk}
                    className="qu-banner-action flex-shrink-0"
                  >
                    <RotateCcw size={12} />
                    Reload
                  </button>
                </>
              ) : (
                // A deleted file has no version to compare against and
                // nothing to reload, so "Show diff"/"Reload" would both be
                // dead. The one useful action is putting the buffer back on
                // disk, which is just an ordinary save.
                <button
                  onClick={() => handleSave()}
                  className="qu-banner-action flex-shrink-0"
                >
                  <Save size={12} />
                  Save it back
                </button>
              )}
              <button
                onClick={keepMyVersion}
                className="qu-banner-secondary flex-shrink-0"
                title={diskAlert.kind === 'deleted'
                  ? 'Stop warning about this deletion; the buffer stays open either way'
                  : 'Leave the file on disk untouched and stop warning about this change'}
              >
                {/* "Keep mine" only makes sense against a rival version.
                    With the file gone there is nothing to keep it instead
                    OF, so the same button is just a dismissal there. */}
                {diskAlert.kind === 'deleted' ? 'Dismiss' : 'Keep mine'}
              </button>
            </div>
          )}

          {aiOn && scriptReview && scriptReview.file === editorModel && (
            <ScriptReview
              review={scriptReview}
              code={code}
              onJump={(line) => { if (toEditor()) setRevealLineRequest({ line, token: Date.now() }); }}
              onShow={showFinding}
              onDismiss={(index) => closeFinding(index, 'dismissed')}
              onAgain={reviewFile}
              onClose={() => { scriptReviewRun.current?.stop(); setScriptReview(null); }}
            />
          )}

          {/* Error banner + "Fix with AI" -- Task 2. Only rendered while
              `executionState.error` is set (the CURRENT run's error; it's
              cleared to `null` the instant a new run starts, and replaced
              with the new run's own error/`null` once that resolves -- see
              `executeCode`), so this disappears the moment the error it's
              about is no longer the live state, rather than lingering with
              stale text. */}
          {executionState.error && (
            <div className="qu-banner" data-kind="error">
              <AlertCircle size={16} className="flex-shrink-0" />
              <span className="text-xs truncate flex-1 font-mono" title={executionState.error}>
                {executionState.error}
              </span>
              <FixWithAiButton enabled={aiOn && canFixError} onClick={handleFixError} />
            </div>
          )}

          {/* Terminal.
              Its dark background was #0e1524 -- a navy the top bar,
              sidebar and modals around it never used -- so the bottom
              third of the window belonged to a different application than
              the top. It is now the shell's sunken surface, the same
              relationship the light theme already had (#f5f5f5 under
              #f9f9f7). Its header also matches the sidebar's section
              headings rather than inventing a fourth label style. */}
          <div
            className="h-48 border-t overflow-hidden flex flex-col"
            style={{ background: 'var(--qu-shell-sunken)', borderColor: 'var(--qu-border)' }}
          >
            <div
              className="flex items-center justify-between px-3 py-2 border-b"
              style={{ borderColor: 'var(--qu-border)', color: 'var(--qu-muted)' }}
            >
              <div className="flex items-center gap-2">
                <TerminalIcon size={13} />
                <span className="text-[11px] font-semibold uppercase tracking-wider">Terminal</span>
              </div>
              <div className="flex items-center gap-2">
                <label className="flex items-center gap-1 text-[11px]" title="Shared: one Qu session for the whole window -- every file and the prompt see the same variables. Per file: each file runs in its own session, and the prompt talks to the active file's.">
                  REPL
                  <select
                    aria-label="REPL session"
                    value={replMode}
                    onChange={(e) => setReplMode(e.target.value as ReplMode)}
                    className="qu-repl-mode"
                  >
                    <option value="shared">shared</option>
                    <option value="perFile">per file</option>
                  </select>
                </label>
                <button onClick={clearTerminal} className="qu-bar-icon" style={{ width: 24, height: 24 }} title="Clear terminal">
                  <X size={14} />
                </button>
              </div>
            </div>
            <div
              ref={terminalRef}
              className="flex-1 overflow-y-auto px-3 py-2 font-mono text-[12.5px] leading-relaxed"
              style={{ color: 'var(--qu-text)' }}
            >
              {(terminal.dropped > 0 || linesMissing) && (
                <div className="py-0.5" style={{ color: 'var(--qu-muted)' }}>
                  {terminal.dropped > 0 && `${droppedNotice(terminal.dropped)} `}
                  <button className="underline" onClick={() => void saveFullOutput()} title="Write everything the last script printed to a file, with the cells and prompt lines after it">
                    Save full output of the last run
                  </button>
                </div>
              )}
              {terminal.lines.map((line, i) => (
                // Keyed by the line's number since the start, so dropping old
                // lines does not redraw the 5000 that stay.
                <div key={terminal.dropped + i} className="py-0.5 whitespace-pre-wrap break-words min-h-[1.5em]">{line}</div>
              ))}
              {terminal.lines.length === 0 && (
                <div style={{ color: 'var(--qu-muted)' }}>
                  Ready &mdash; press Run, or Ctrl+Enter, or type Qu at the prompt below.
                </div>
              )}
            </div>
            <div
              className="flex items-start gap-2 px-3 py-1.5 border-t font-mono text-[12.5px]"
              style={{ borderColor: 'var(--qu-border)' }}
            >
              <span style={{ color: 'var(--qu-accent, #4a8cff)', paddingTop: 1 }}>qu&gt;</span>
              <textarea
                aria-label="Qu prompt"
                className="qu-repl-input flex-1 bg-transparent outline-none resize-none"
                rows={Math.min(6, promptInput.split('\n').length)}
                value={promptInput}
                disabled={executionState.isRunning}
                spellCheck={false}
                placeholder={
                  executionState.isRunning
                    ? 'Running…'
                    : replMode === 'shared'
                      ? 'Qu in the shared session (Run’s variables included) · Enter runs · Shift+Enter new line · ↑ history'
                      : `Qu in ${currentTab?.name ?? 'this file'}’s session · Enter runs · Shift+Enter new line · ↑ history`
                }
                onChange={(e) => setPromptInput(e.target.value)}
                onKeyDown={onPromptKey}
                style={{ color: 'var(--qu-text)' }}
              />
              {promptAnswer && (
                <button
                  className="max-w-[60%] truncate text-left hover:underline"
                  style={{ color: 'var(--qu-accent, #4a8cff)', paddingTop: 1 }}
                  aria-live="polite"
                  title={`Click copies ${promptAnswer.copy}`}
                  onClick={() => copyAnswer(promptAnswer)}
                >
                  = {promptAnswer.text}
                </button>
              )}
            </div>
          </div>
        </div>

        {/* Workspace inspection uses the same full numeric output as Interactive Mode. */}
        {rightPanelOpen && (
          <aside className="qu-inspector qu-workspace-inspector" data-theme={resolvedTheme} aria-label="Workspace inspector">
            <FigureViewer
              images={figureImages}
              theme={resolvedTheme as 'light' | 'dark'}
              look={figureLook}
              onLookChange={setFigureLookInCode}
              onInsertCode={insertFigureCode}
              keepFigures={keepFigures}
              onKeepFiguresChange={setKeepFigures}
              onExport={exportFigures}
              onOpenFigure={openFigureFile}
              lookHint={lookChangedIn !== null && lookChangedIn === activeFileId}
              reports={runReports.map((r) => r.path)}
              onOpenReport={openReport}
              onPrintReport={printReport}
            />
            <VariableExplorer onLoadFull={loadFullVariable} variables={variables} numericData={numericVariables} theme={resolvedTheme as 'light' | 'dark'} isRunning={executionState.isRunning} />
          </aside>
        )}
        </>
        )}
      </div>

      {/* Status Bar. Same navy/shell mismatch as the terminal above.
          Tabular numerals stop the cursor position and the elapsed time
          from shifting the fields beside them on every keystroke and on
          every run -- the usual reason a status bar jitters. */}
      <div
        className="h-6 flex items-center justify-between px-3 text-[11px] border-t flex-shrink-0"
        style={{
          background: 'var(--qu-shell-sunken)',
          borderColor: 'var(--qu-border)',
          color: 'var(--qu-muted)',
        }}
      >
        <div className="flex items-center gap-3.5 tabular-nums">
          <span>Ln {cursorPosition.line}, Col {cursorPosition.column}</span>
          <span>Qu</span>
          <span>UTF-8</span>
        </div>
        <div className="flex items-center gap-3.5 tabular-nums">
          {executionState.isRunning && (
            <span className="flex items-center gap-1.5" style={{ color: 'var(--qu-accent)' }}>
              <Loader size={10} className="animate-spin" />
              Running
            </span>
          )}
          {/* `elapsed_ms && ...` rather than a real predicate printed a
              bare `0` into the bar for any run that finished inside a
              millisecond -- JSX renders the number 0, it does not read it
              as "absent". Hidden while a run is in flight, too: the old
              row showed "Running..." beside the PREVIOUS run's timing,
              which looks like a live clock and is not one. */}
          {executionState.elapsed_ms != null && !executionState.isRunning && (
            <span>{executionState.elapsed_ms.toFixed(2)} ms</span>
          )}
          <AiStatusChip enabled={aiOn} service={aiService} onTurnOff={turnAiOff} />
          <span>Qu Studio v{__APP_VERSION__}</span>
        </div>
      </div>

      <AiMascot
        enabled={aiOn}
        onAsk={askQuBot}
        who={aiService ? `${aiService.chatModel || aiService.name} ${place(aiService)}` : 'No service is chosen yet'}
        waiting={(seconds, thinking) => waitingText({ model: aiService?.chatModel ?? 'the model', local: !!aiService?.local }, seconds, thinking)}
        wasStopped={(e) => e instanceof Stopped}
        onInsert={insertAtCursor}
        onSettings={() => setAiSettingsOpen(true)}
        openRequest={mascotOpenToken}
        question={botQuestion}
      />
      {aiSettingsOpen && <AiSettings ai={ai} invoke={invoke} onClose={() => setAiSettingsOpen(false)} />}
      {aiState.question && <AiQuestion {...aiState.question} />}

      <DropOverlay visible={dropActive} onDismiss={dismissDrop} />
      <ToastStack toasts={toasts} onDismiss={dismissToast} />

      <CommandPalette
        commands={paletteCommands}
        answers={paletteAnswers}
        isOpen={commandPaletteOpen}
        onClose={() => setCommandPaletteOpen(false)}
        theme={resolvedTheme as 'light' | 'dark'}
      />

      {question && (
        <ChoiceDialog
          key={question.key}
          message={question.message}
          choices={question.choices}
          escape={question.escape}
          focus={question.focus}
          onChoose={answerQuestion}
        />
      )}

      {/* Shared review-before-apply panel for both the "Fix with AI" (Task 2)
          and "AI Assist" generate/transform (Task 3) buttons -- nothing an
          AI call returns is ever written into the buffer without the user
          explicitly clicking Apply here. */}

      {/* Disk-vs-buffer comparison. Reuses the same review panel the AI
          suggestions go through -- its props are generic (title/original/
          suggested/apply/discard) despite the component's name, so this
          gets the identical LCS line diff and the identical "nothing is
          written into your buffer until you click Apply" guarantee,
          rather than a second, differently-behaved diff view. `original`
          is the buffer and `suggested` is the file, so Apply means "take
          the version on disk" -- exactly what Reload does. */}
      {diskDiff && (
        <AiDiffModal
          title="File changed on disk"
          subtitle={diskDiff.path}
          original={diskDiff.buffer}
          suggested={diskDiff.disk}
          onApply={reloadFromDisk}
          onDiscard={() => setDiskDiff(null)}
          theme={resolvedTheme as 'light' | 'dark'}
        />
      )}
      {aiReview && (
        <AiDiffModal
          title={{ fix: 'Fix the error', change: 'Change the selection', write: 'New code', review: 'Change from the review', faster: 'Make faster' }[aiReview.kind]}
          subtitle={aiReview.subtitle}
          original={aiReview.original}
          suggested={aiReview.suggested}
          loading={aiReview.suggested === null && !aiReview.error}
          waiting={() => waitingFor(aiReview, { model: aiService?.chatModel ?? 'The model', local: !!aiService?.local })}
          soFar={aiReview.soFar}
          result={aiReview.result}
          note={aiReview.note}
          error={aiReview.error}
          onApply={applyAiReview}
          onDiscard={discardAiReview}
          theme={resolvedTheme as 'light' | 'dark'}
        />
      )}

      {showVersionHistory && currentTab?.path && (
        <VersionHistoryPanel
          path={currentTab.path}
          currentContent={currentTab.content}
          theme={resolvedTheme as 'light' | 'dark'}
          invoke={invoke}
          onRestore={(content) => currentTab && updateFileContent(currentTab.id, content)}
          onClose={() => setShowVersionHistory(false)}
        />
      )}

      {showHelpBrowser && (
        <HelpBrowser
          theme={resolvedTheme as 'light' | 'dark'}
          invoke={invoke}
          onClose={() => setShowHelpBrowser(false)}
        />
      )}

      {/* Ctrl+P print target. Hidden on screen, and the ONLY thing visible
          on paper -- `visibility` rather than `display` so the rest of the
          layout is not reflowed into the printed page, which is what makes
          a naive print-stylesheet spill the sidebar and terminal across
          the first sheet. `figureImages` are data URIs, so nothing is
          fetched while the print dialog is open. */}
      <style>{`
        @media screen { #qu-print-area { display: none; } }
        @media print {
          body * { visibility: hidden !important; }
          /* Hidden, the window still takes the height of a page, and the
             margins a report sets for its body come on top: without this a
             short report ends with an empty sheet. */
          .qu-shell { height: 1px !important; }
          #qu-print-area, #qu-print-area * { visibility: visible !important; }
          #qu-print-area {
            position: absolute; left: 0; top: 0; width: 100%;
            background: #fff;
          }
          #qu-print-area img {
            display: block; max-width: 100%; height: auto;
            margin: 0 auto 24px; page-break-inside: avoid;
          }
          #qu-print-area h1 {
            font: 600 13pt/1.3 system-ui, sans-serif; color: #000;
            margin: 0 0 10pt; padding-bottom: 4pt;
            border-bottom: 1px solid #999;
          }
          #qu-print-area pre {
            font: 9pt/1.45 "Cascadia Mono", Consolas, monospace; color: #000;
            /* pre-wrap, not pre: a long line otherwise runs off the edge
               of the paper and is simply gone, which is the usual reason
               printed code is useless. */
            white-space: pre-wrap; word-break: break-word;
            margin: 0;
          }
        }
      `}</style>
      <div id="qu-print-area">
        {printMode === 'figures' && figureImages.map((src, i) => (
          <img key={i} src={src} alt={`Figure ${i + 1}`} />
        ))}
        {printMode === 'report' && reportHtml && (
          // The report is a whole HTML document; only its body belongs
          // here. `DOMParser` rather than a regex because the report
          // builder emits real markup and the `<style>` block it carries
          // in <head> has to come with it, or the printed report loses
          // every bit of its own formatting.
          <div dangerouslySetInnerHTML={{ __html: reportBodyForPrint(reportHtml) }} />
        )}
        {printMode === 'code' && (
          <>
            <h1>{currentTab?.name ?? 'untitled.qu'}</h1>
            {/* `white-space: pre-wrap` in the print CSS, so a long line
                wraps rather than being cut off at the paper's edge --
                which is the usual reason printed code is useless. */}
            <pre>{code}</pre>
          </>
        )}
      </div>
    </div>
  );
}

export default App;
