/** The crash-recovery record: every unsaved tab, kept in the webview's
 *  localStorage until it is saved, discarded, or the user answers the
 *  restore question.
 *
 *  One record per window. Opening a file from the file manager starts a
 *  second window on the same storage: with one shared record, that window
 *  offered the first one's live work as "from last time" and deleted its
 *  safety copy on Discard. */

import { samePath, type FileTab } from '../store/ideStore';

const RECOVERY_PREFIX = 'qu-studio.autosave.v2:';
/** One tab only; written up to 0.4.51. Read so an upgrade loses nothing. */
export const OLD_RECOVERY_KEY = 'qu-studio.autosave.v1';

export interface RecoveryTab {
  name: string;
  path: string | null;
  content: string;
}

export interface RecoveryRecord {
  key: string;
  /** Empty if the record is damaged or holds nothing worth restoring. */
  tabs: RecoveryTab[];
}

type Store = Pick<Storage, 'getItem' | 'setItem' | 'removeItem' | 'key' | 'length'>;

export const recoveryKey = (windowId: string): string => RECOVERY_PREFIX + windowId;

function asTab(value: unknown): RecoveryTab | null {
  const t = value as Partial<RecoveryTab> | null;
  if (!t || typeof t.name !== 'string' || typeof t.content !== 'string') return null;
  return { name: t.name, path: typeof t.path === 'string' ? t.path : null, content: t.content };
}

/** What windows that are gone left behind. `live`: ids of the running ones. */
export function readRecovery(storage: Store, live: ReadonlySet<string>): RecoveryRecord[] {
  const keys: string[] = [];
  for (let i = 0; i < storage.length; i++) {
    const key = storage.key(i);
    if (key === OLD_RECOVERY_KEY || (key?.startsWith(RECOVERY_PREFIX) && !live.has(key.slice(RECOVERY_PREFIX.length)))) keys.push(key);
  }
  return keys.sort().map((key) => {
    let record: unknown = null;
    try { record = JSON.parse(storage.getItem(key) ?? 'null'); } catch { /* damaged */ }
    const tabs = key === OLD_RECOVERY_KEY ? [record] : (record as { tabs?: unknown } | null)?.tabs;
    return {
      key,
      // An empty buffer of a saved file is real work (everything deleted); an
      // empty untitled tab is not.
      tabs: (Array.isArray(tabs) ? tabs : []).map(asTab)
        .filter((t): t is RecoveryTab => t !== null && (t.content.trim() !== '' || t.path !== null)),
    };
  });
}

/** Stores this window's record, or removes it when no tab is unsaved.
 *  localStorage holds about 5 MB; when the tabs do not fit, the largest are
 *  left out and their names returned, so the user can be told which work has
 *  no recovery copy. */
export function writeRecovery(
  storage: Store,
  windowId: string,
  tabs: ReadonlyArray<RecoveryTab & { isDirty: boolean }>,
): string[] {
  const kept = tabs.filter((t) => t.isDirty).map(({ name, path, content }) => ({ name, path, content }));
  const skipped: string[] = [];
  while (kept.length > 0) {
    try {
      storage.setItem(recoveryKey(windowId), JSON.stringify({ version: 2, tabs: kept }));
      return skipped;
    } catch {
      let largest = 0;
      for (let i = 1; i < kept.length; i++) if (kept[i].content.length > kept[largest].content.length) largest = i;
      skipped.push(...kept.splice(largest, 1).map((t) => t.name));
    }
  }
  // Also when nothing fits: an older copy would pass for the current text.
  storage.removeItem(recoveryKey(windowId));
  return skipped;
}

/** Where a recovered tab goes. `into`: the file is open and unchanged, so its
 *  tab takes the recovered text. Otherwise a tab of its own, under an id no
 *  open tab has: opening an id that exists only focuses that tab, and the
 *  recovered text would be gone. */
export function placeRecovered(
  open: ReadonlyArray<FileTab>,
  snapshot: RecoveryTab,
  spareId: string,
): { into: string } | { id: string; path: string | null } {
  const twin = open.find((t) => snapshot.path !== null && t.path !== null && samePath(t.path, snapshot.path)
    && t.kind !== 'svg' && t.kind !== 'pdf');
  if (twin && !twin.isDirty) return { into: twin.id };
  // Two unsaved versions of one file: this one is saved under another name.
  const path = twin ? null : snapshot.path;
  const wanted = path ?? /^(untitled-\d+)\.qu$/.exec(snapshot.name)?.[1];
  return { id: wanted && !open.some((t) => t.id === wanted) ? wanted : spareId, path };
}

const LOCK_PREFIX = 'qu-studio.window:';

/** Marks this window as running for as long as its page lives (a Web Lock:
 *  the browser drops it when the page ends, however it ends). */
export async function claimWindow(windowId: string, locks: LockManager | undefined): Promise<void> {
  if (!locks) return;
  await new Promise<void>((resolve, reject) => {
    locks.request(LOCK_PREFIX + windowId, () => { resolve(); return new Promise<void>(() => {}); }).catch(reject);
  }).catch(() => { /* as without locks */ });
}

/** The ids of all running windows. Without Web Locks only this one is known,
 *  and every other record counts as left behind. */
export async function liveWindows(windowId: string, locks: LockManager | undefined): Promise<Set<string>> {
  const live = new Set([windowId]);
  try {
    for (const lock of (await locks?.query())?.held ?? []) {
      if (lock.name?.startsWith(LOCK_PREFIX)) live.add(lock.name.slice(LOCK_PREFIX.length));
    }
  } catch { /* as without locks */ }
  return live;
}
