import { describe, expect, it, vi } from 'vitest';
import { resolveTabClose, resolveWindowClose, type UnsavedAnswer, type UnsavedHost } from './unsaved';

function host(answer: UnsavedAnswer, opts: { saveFails?: string; typedDuringSave?: boolean; clean?: boolean; dirtiedBySaving?: Record<string, string> } = {}) {
  const dirty = new Set(opts.clean ? [] : ['a', 'b']);
  const h: UnsavedHost = {
    ask: vi.fn(async () => answer),
    save: vi.fn(async (id: string) => {
      if (opts.saveFails === id) return null;
      if (!opts.typedDuringSave) dirty.delete(id);
      if (opts.dirtiedBySaving?.[id]) dirty.add(opts.dirtiedBySaving[id]);
      return id;
    }),
    find: (id) => ({ id, isDirty: dirty.has(id) }),
    dirty: () => [...dirty].map((id) => ({ id, isDirty: true })),
  };
  return h;
}
const tab = (id: string, isDirty = true) => ({ id, isDirty });

describe('closing a tab', () => {
  it('closes a clean tab without asking', async () => {
    const h = host('cancel');
    expect(await resolveTabClose(tab('a', false), h)).toBe('a');
    expect(h.ask).not.toHaveBeenCalled();
  });
  it('keeps the tab when Save fails or its Save As is cancelled', async () => {
    expect(await resolveTabClose(tab('a'), host('save', { saveFails: 'a' }))).toBeNull();
  });
  it('keeps the tab when it was edited while being saved', async () => {
    expect(await resolveTabClose(tab('a'), host('save', { typedDuringSave: true }))).toBeNull();
  });
  it('closes after a save, or on Discard; Cancel keeps it', async () => {
    expect(await resolveTabClose(tab('a'), host('save'))).toBe('a');
    const h = host('discard');
    expect(await resolveTabClose(tab('a'), h)).toBe('a');
    expect(h.save).not.toHaveBeenCalled();
    expect(await resolveTabClose(tab('a'), host('cancel'))).toBeNull();
  });
});

describe('closing the window', () => {
  it('saves every unsaved tab before closing', async () => {
    const h = host('save');
    expect(await resolveWindowClose(h)).toBe('saved');
    expect(h.save).toHaveBeenCalledTimes(2);
  });
  it('also saves a tab that became unsaved after the question was asked', async () => {
    const h = host('save', { dirtiedBySaving: { b: 'c' } });
    expect(await resolveWindowClose(h)).toBe('saved');
    expect(h.save).toHaveBeenCalledWith('c');
    expect(h.dirty()).toEqual([]);
  });
  it('stays open at the first save that does not happen', async () => {
    const h = host('save', { saveFails: 'a' });
    expect(await resolveWindowClose(h)).toBe('keep');
    expect(h.save).toHaveBeenCalledTimes(1);
  });
  it('discards or stays as answered', async () => {
    expect(await resolveWindowClose(host('discard'))).toBe('discard');
    expect(await resolveWindowClose(host('cancel'))).toBe('keep');
  });
  it('closes at once with nothing unsaved', async () => {
    const h = host('cancel', { clean: true });
    expect(await resolveWindowClose(h)).toBe('saved');
    expect(h.ask).not.toHaveBeenCalled();
  });
});
