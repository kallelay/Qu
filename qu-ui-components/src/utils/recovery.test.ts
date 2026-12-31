import { describe, expect, it } from 'vitest';
import { OLD_RECOVERY_KEY, claimWindow, liveWindows, placeRecovered, readRecovery, recoveryKey, writeRecovery } from './recovery';

function memory(limit = Infinity) {
  const data = new Map<string, string>();
  return {
    data,
    get length() { return data.size; },
    key: (i: number) => [...data.keys()][i] ?? null,
    getItem: (k: string) => data.get(k) ?? null,
    setItem: (k: string, v: string) => {
      if (v.length > limit) throw new Error('QuotaExceededError');
      data.set(k, v);
    },
    removeItem: (k: string) => { data.delete(k); },
  };
}

const tab = (name: string, content: string, isDirty = true, path: string | null = null) => ({ name, content, isDirty, path });
const none = new Set<string>();
const found = (store: ReturnType<typeof memory>, live = none) => readRecovery(store, live).flatMap((r) => r.tabs);

describe('recovery record', () => {
  it('round-trips every unsaved tab and leaves clean ones out', () => {
    const store = memory();
    expect(writeRecovery(store, 'w1', [tab('a.qu', 'a', true, 'C:/a.qu'), tab('clean.qu', 'c', false), tab('untitled-1.qu', 'u')])).toEqual([]);
    expect(found(store)).toEqual([
      { name: 'a.qu', path: 'C:/a.qu', content: 'a' },
      { name: 'untitled-1.qu', path: null, content: 'u' },
    ]);
  });

  it('is removed once nothing is unsaved', () => {
    const store = memory();
    writeRecovery(store, 'w1', [tab('a.qu', 'a')]);
    writeRecovery(store, 'w1', [tab('a.qu', 'a', false)]);
    expect(store.data.size).toBe(0);
  });

  it('leaves the record of an unanswered question alone, whatever the new window does', () => {
    const store = memory();
    writeRecovery(store, 'crashed', [tab('lost.qu', 'x = 1')]);
    for (const tabs of [[], [tab('a.qu', 'x = 1', false)], [tab('b.qu', 'y = 2')], []]) writeRecovery(store, 'new', tabs);
    expect(found(store, new Set(['new'])).map((t) => t.name)).toEqual(['lost.qu']);
  });

  it('does not offer the work of a window that is still running', () => {
    const store = memory();
    writeRecovery(store, 'crashed', [tab('lost.qu', 'x = 1')]);
    writeRecovery(store, 'other', [tab('busy.qu', 'y = 2')]);
    expect(readRecovery(store, new Set(['me', 'other']))).toEqual([
      { key: recoveryKey('crashed'), tabs: [{ name: 'lost.qu', path: null, content: 'x = 1' }] },
    ]);
  });

  it('reads the single-tab record of 0.4.51', () => {
    const store = memory();
    store.setItem(OLD_RECOVERY_KEY, JSON.stringify({ name: 'old.qu', path: null, content: 'z = 3' }));
    expect(readRecovery(store, none)).toEqual([{ key: OLD_RECOVERY_KEY, tabs: [{ name: 'old.qu', path: null, content: 'z = 3' }] }]);
  });

  it('keeps a saved file that was emptied, drops an empty untitled tab', () => {
    const store = memory();
    writeRecovery(store, 'w1', [tab('a.qu', '', true, 'C:/a.qu'), tab('untitled-1.qu', ' ')]);
    expect(found(store).map((t) => t.name)).toEqual(['a.qu']);
  });

  it('names the tabs that do not fit and keeps the rest', () => {
    const store = memory(400);
    expect(writeRecovery(store, 'w1', [tab('small.qu', 'x = 1'), tab('huge.csv', 'x'.repeat(5000))])).toEqual(['huge.csv']);
    expect(found(store).map((t) => t.name)).toEqual(['small.qu']);
  });

  it('leaves no stale copy behind when nothing fits', () => {
    const store = memory(200);
    writeRecovery(store, 'w1', [tab('a.qu', 'short')]);
    expect(writeRecovery(store, 'w1', [tab('a.qu', 'x'.repeat(500))])).toEqual(['a.qu']);
    expect(store.data.size).toBe(0);
  });

  it('reports a damaged record as empty', () => {
    const store = memory();
    store.setItem(recoveryKey('w1'), '{not json');
    store.setItem(recoveryKey('w2'), '{"tabs":7}');
    store.setItem(OLD_RECOVERY_KEY, '[');
    expect(readRecovery(store, none).map((r) => r.tabs)).toEqual([[], [], []]);
  });
});

describe('where a recovered tab goes', () => {
  const open = (id: string, path: string | null, more = {}) =>
    ({ id, name: id, path, content: '', isDirty: false, language: 'qu', ...more });
  const snapshot = { name: 'a.qu', path: 'C:\\w\\a.qu', content: 'x' };

  it('takes over the unchanged tab of the same file', () => {
    expect(placeRecovered([open('c:/w/A.qu', 'c:/w/A.qu')], snapshot, 'spare')).toEqual({ into: 'c:/w/A.qu' });
  });
  it('never replaces unsaved text', () => {
    expect(placeRecovered([open('C:\\w\\a.qu', 'C:\\w\\a.qu', { isDirty: true })], snapshot, 'spare')).toEqual({ id: 'spare', path: null });
  });
  it('gets its own tab beside a viewer of the same file', () => {
    expect(placeRecovered([open('C:\\w\\a.qu', 'C:\\w\\a.qu', { kind: 'svg' })], snapshot, 'spare')).toEqual({ id: 'spare', path: 'C:\\w\\a.qu' });
  });
  it('keeps an untitled name only while no open tab has it', () => {
    const untitled = { name: 'untitled-1.qu', path: null, content: 'x' };
    expect(placeRecovered([], untitled, 'spare')).toEqual({ id: 'untitled-1', path: null });
    expect(placeRecovered([open('untitled-1', null)], untitled, 'spare')).toEqual({ id: 'spare', path: null });
  });
});

describe('running windows', () => {
  /** Locks held until the test ends, as in one browser. */
  function fakeLocks() {
    const held: { name: string }[] = [];
    return {
      request: (name: string, run: () => Promise<void>) => { held.push({ name }); return run(); },
      query: async () => ({ held, pending: [] }),
    } as unknown as LockManager;
  }
  it('sees every window that claimed its id, and nothing else', async () => {
    const locks = fakeLocks();
    await claimWindow('a', locks);
    await claimWindow('b', locks);
    void locks.request('something else', async () => {});
    expect([...await liveWindows('b', locks)].sort()).toEqual(['a', 'b']);
  });
  it('knows only itself where Web Locks are missing or refused', async () => {
    const refused = { request: async () => { throw new Error('no'); }, query: async () => { throw new Error('no'); } } as unknown as LockManager;
    for (const locks of [undefined, refused]) {
      await claimWindow('a', locks);
      expect([...await liveWindows('a', locks)]).toEqual(['a']);
    }
  });
});
