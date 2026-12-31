import { create } from 'zustand';
import { subscribeWithSelector } from 'zustand/middleware';

export interface FileTab {
  id: string;
  name: string;
  /** Absolute on-disk path, or `null` for a buffer never yet saved (a new
   *  untitled tab, or a hardcoded template/catalog entry opened before its
   *  first "Save As"). */
  path: string | null;
  content: string;
  isDirty: boolean;
  language: string;
  /** How the tab is shown. Absent/'text' = the code editor; 'svg' and
   *  'pdf' = a read-only viewer (an svg tab keeps its source in `content`,
   *  a pdf tab keeps its bytes in `bytes`). */
  kind?: 'text' | 'svg' | 'pdf';
  bytes?: Uint8Array;
  /** Which editor model (and so which undo history) belongs to this tab.
   *  Set when the tab is created and never changed: `id` changes on the first
   *  save, and a model keyed by it would lose its undo history there. */
  modelKey?: string;
}

/** Keys are never reused, so a closed and reopened file starts with a fresh
 *  history rather than the old model's. */
let modelSerial = 0;
export const newModelKey = (): string => `qu-tab:/${++modelSerial}`;

/** Whether two paths name the same file, as far as the text can tell. Windows
 *  paths arrive with either slash and in any case (file tree, dialog, drop);
 *  two tabs of one file would each save over the other. */
export function samePath(a: string, b: string): boolean {
  const windows = /^([A-Za-z]:|\\\\)/;
  if (!windows.test(a) || !windows.test(b)) return a === b;
  const norm = (p: string) => p.replace(/\//g, '\\').toLowerCase();
  return norm(a) === norm(b);
}

export interface IDEState {
  // Files & Tabs
  activeFileId: string | null;
  tabs: FileTab[];
  openFiles: string[];

  // Editor
  editorContent: string;
  cursorPosition: { line: number; column: number };

  // Terminal
  terminalOutput: string[];
  terminalHistory: string[];

  // Variables
  variables: Record<string, any>;

  // Plots
  plots: any[];

  // UI State
  sidebarOpen: boolean;
  terminalOpen: boolean;
  variablesOpen: boolean;
  plotsOpen: boolean;

  // Actions
  setActiveFile: (id: string | null) => void;
  openFile: (file: FileTab) => void;
  closeFile: (id: string) => void;
  updateFileContent: (id: string, content: string) => void;
  /** Marks a tab as saved (isDirty -> false), optionally recording the
   *  on-disk path/name it was just saved to for the first time (a "Save
   *  As" on a previously-untitled tab). When `path` is given, the tab's
   *  `id` is promoted to that path too, so a later file-tree/catalog open
   *  of the same file focuses this tab instead of creating a duplicate.
   *  `written` is the text that reached the disk: a tab edited while the
   *  write was in flight stays dirty. Saving onto a file that is open in
   *  another tab removes that tab, whose text is no longer the file's; a
   *  viewer of the file (a drawing beside its source) stays and shows the
   *  new text, and the saved tab then keeps an id of its own. */
  markFileSaved: (id: string, savedAs?: { path: string; name: string }, written?: string) => void;
  /** Creates a fresh, empty, never-saved tab (an "untitled-N.qu" buffer)
   *  and makes it active. Returns the new tab's id. `modelKey` adopts an
   *  editor model that already exists (text typed while no tab was open). */
  newUntitledFile: (modelKey?: string) => string;
  /** Moves `activeFileId` to the next (`direction: 1`) or previous
   *  (`direction: -1`) tab, wrapping around. No-op with 0 or 1 tabs. */
  cycleActiveFile: (direction: 1 | -1) => void;
  addTerminalOutput: (output: string) => void;
  clearTerminal: () => void;
  setVariables: (vars: Record<string, any>) => void;
  addPlot: (plot: any) => void;
  clearPlots: () => void;
  toggleSidebar: () => void;
  toggleTerminal: () => void;
  toggleVariables: () => void;
  togglePlots: () => void;
}

/** The other open tabs of `path`. */
const tabsOfPath = (tabs: FileTab[], path: string) =>
  tabs.filter(t => t.id === path || (t.path !== null && samePath(t.path, path)));
const isViewer = (t: Pick<FileTab, 'kind'>) => t.kind === 'svg' || t.kind === 'pdf';

export const useIDEStore = create<IDEState>()(
  subscribeWithSelector((set, get) => ({
    // Initial State
    activeFileId: null,
    tabs: [],
    openFiles: [],
    editorContent: '',
    cursorPosition: { line: 1, column: 1 },
    terminalOutput: [],
    terminalHistory: [],
    variables: {},
    plots: [],
    sidebarOpen: true,
    terminalOpen: true,
    variablesOpen: false,
    plotsOpen: false,

    // Actions
    setActiveFile: (id) => set((state) => ({
      activeFileId: id,
      editorContent: id ? state.tabs.find(t => t.id === id)?.content ?? state.editorContent : '',
    })),

    openFile: (file) => set((state) => {
      const exists = state.tabs.find(t => t.id === file.id)
        // A drawing and its source are two views of one file, not a duplicate.
        ?? (file.path ? tabsOfPath(state.tabs, file.path).find(t => isViewer(t) === isViewer(file)) : undefined);
      if (exists) {
        // Already open: just focus it, keeping whatever content/dirty
        // state it already has -- re-opening the same file/template must
        // never clobber in-progress edits in its existing tab.
        return { activeFileId: exists.id, editorContent: exists.content };
      }
      return {
        tabs: [...state.tabs, { ...file, modelKey: file.modelKey ?? newModelKey() }],
        openFiles: [...state.openFiles, file.id],
        activeFileId: file.id,
        editorContent: file.content,
      };
    }),

    closeFile: (id) => set((state) => {
      const closedIndex = state.tabs.findIndex(t => t.id === id);
      const newTabs = state.tabs.filter(t => t.id !== id);
      const newOpenFiles = state.openFiles.filter(fid => fid !== id);
      let newActiveId = state.activeFileId;
      if (state.activeFileId === id) {
        // Prefer the tab that was to the right of the closed one (matches
        // most editors' convention), falling back to the new last tab.
        newActiveId = newTabs.length > 0
          ? (newTabs[closedIndex]?.id ?? newTabs[newTabs.length - 1].id)
          : null;
      }

      return {
        tabs: newTabs,
        openFiles: newOpenFiles,
        activeFileId: newActiveId,
        editorContent: newActiveId ? newTabs.find(t => t.id === newActiveId)?.content || '' : '',
      };
    }),

    updateFileContent: (id, content) => set((state) => ({
      tabs: state.tabs.map(t => t.id === id ? { ...t, content, isDirty: true } : t),
      editorContent: state.activeFileId === id ? content : state.editorContent,
    })),

    markFileSaved: (id, savedAs, written) => set((state) => {
      const others = savedAs ? tabsOfPath(state.tabs, savedAs.path).filter(t => t.id !== id) : [];
      const overwritten = new Set(others.filter(t => !isViewer(t)).map(t => t.id));
      const viewers = new Set(others.filter(isViewer).map(t => t.id));
      const newId = savedAs ? (viewers.size > 0 ? `source:${savedAs.path}` : savedAs.path) : id;
      return {
        tabs: state.tabs.filter(t => !overwritten.has(t.id)).map(t => {
          if (t.id === id) {
            return { ...t, isDirty: written !== undefined && t.content !== written, id: newId, path: savedAs?.path ?? t.path, name: savedAs?.name ?? t.name };
          }
          return viewers.has(t.id) && t.kind === 'svg' && written !== undefined ? { ...t, content: written } : t;
        }),
        openFiles: state.openFiles.filter(fid => !overwritten.has(fid)).map(fid => fid === id ? newId : fid),
        activeFileId: state.activeFileId === id || overwritten.has(state.activeFileId ?? '') ? newId : state.activeFileId,
      };
    }),

    newUntitledFile: (modelKey) => {
      const state = get();
      const existingIds = new Set(state.tabs.map(t => t.id));
      let n = 1;
      while (existingIds.has(`untitled-${n}`)) n++;
      const id = `untitled-${n}`;
      const tab: FileTab = { id, name: `untitled-${n}.qu`, path: null, content: '', isDirty: false, language: 'qu', modelKey: modelKey ?? newModelKey() };
      set({
        tabs: [...state.tabs, tab],
        openFiles: [...state.openFiles, id],
        activeFileId: id,
        editorContent: '',
      });
      return id;
    },

    cycleActiveFile: (direction) => set((state) => {
      if (state.tabs.length < 2) return {};
      const idx = state.tabs.findIndex(t => t.id === state.activeFileId);
      const nextIdx = ((idx === -1 ? 0 : idx) + direction + state.tabs.length) % state.tabs.length;
      const next = state.tabs[nextIdx];
      return { activeFileId: next.id, editorContent: next.content };
    }),

    addTerminalOutput: (output) => set((state) => ({
      terminalOutput: [...state.terminalOutput, output],
      terminalHistory: [...state.terminalHistory, output],
    })),

    clearTerminal: () => set({ terminalOutput: [] }),

    setVariables: (vars) => set({ variables: vars }),

    addPlot: (plot) => set((state) => ({
      plots: [...state.plots, plot],
    })),

    clearPlots: () => set({ plots: [] }),

    toggleSidebar: () => set((state) => ({ sidebarOpen: !state.sidebarOpen })),
    toggleTerminal: () => set((state) => ({ terminalOpen: !state.terminalOpen })),
    toggleVariables: () => set((state) => ({ variablesOpen: !state.variablesOpen })),
    togglePlots: () => set((state) => ({ plotsOpen: !state.plotsOpen })),
  }))
);
