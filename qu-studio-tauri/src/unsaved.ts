// What closing a tab or the window does with unsaved work. Kept apart from
// App so the rules that must not lose text can be tested without a window.

export type UnsavedAnswer = 'save' | 'discard' | 'cancel';

export interface UnsavedTab {
  id: string;
  isDirty: boolean;
}

export interface UnsavedHost {
  ask: () => Promise<UnsavedAnswer>;
  /** Saves one tab. Resolves to its id afterwards (Save As changes it), or
   *  null when nothing was written: dialog cancelled, or the save failed. */
  save: (id: string) => Promise<string | null>;
  /** The tab as it is now; typing may have gone on during a save. */
  find: (id: string) => UnsavedTab | undefined;
  /** Every unsaved tab, as of now. */
  dirty: () => UnsavedTab[];
}

/** Saves and returns the new id only if the text on disk is now the tab's. */
async function savedClean(id: string, host: UnsavedHost): Promise<string | null> {
  const saved = await host.save(id);
  if (saved === null || host.find(saved)?.isDirty) return null;
  return saved;
}

/** The id to close, or null to leave the tab open. */
export async function resolveTabClose(tab: UnsavedTab, host: UnsavedHost): Promise<string | null> {
  if (!tab.isDirty) return tab.id;
  const answer = await host.ask();
  if (answer === 'discard') return tab.id;
  if (answer === 'save') return savedClean(tab.id, host);
  return null;
}

/** 'keep': the window stays. 'discard': close and drop the unsaved text.
 *  'saved': close, everything is on disk. */
export async function resolveWindowClose(host: UnsavedHost): Promise<'keep' | 'discard' | 'saved'> {
  if (host.dirty().length === 0) return 'saved';
  const answer = await host.ask();
  if (answer === 'discard') return 'discard';
  if (answer !== 'save') return 'keep';
  // Looked up again each time: a tab changed since the question (a file opened
  // or edited while another one was being written) must not be dropped.
  for (let next = host.dirty()[0]; next; next = host.dirty()[0]) {
    if ((await savedClean(next.id, host)) === null) return 'keep';
  }
  return 'saved';
}
