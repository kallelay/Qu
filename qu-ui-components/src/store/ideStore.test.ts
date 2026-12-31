import { beforeEach, describe, expect, it } from 'vitest';
import { samePath, useIDEStore } from './ideStore';

const file = (id: string, content: string, path: string | null = id) =>
  ({ id, name: id, path, content, isDirty: false, language: 'qu' });
const tabs = () => useIDEStore.getState().tabs;
const keyOf = (id: string) => tabs().find((t) => t.id === id)?.modelKey;

beforeEach(() => useIDEStore.setState({ tabs: [], openFiles: [], activeFileId: null }));

describe('one editor model per tab', () => {
  it('gives each tab its own key, two untitled tabs included', () => {
    const s = useIDEStore.getState();
    s.openFile(file('a.qu', 'a'));
    const u1 = s.newUntitledFile();
    const u2 = s.newUntitledFile();
    const keys = [keyOf('a.qu'), keyOf(u1), keyOf(u2)];
    expect(keys.every(Boolean)).toBe(true);
    expect(new Set(keys).size).toBe(3);
  });

  it('keeps the key through Save As, which changes the tab id', () => {
    const s = useIDEStore.getState();
    const id = s.newUntitledFile();
    const key = keyOf(id);
    s.markFileSaved(id, { path: 'C:\\w\\new.qu', name: 'new.qu' });
    expect(keyOf('C:\\w\\new.qu')).toBe(key);
  });

  it('gives a reopened file a new key', () => {
    const s = useIDEStore.getState();
    s.openFile(file('a.qu', 'a'));
    const first = keyOf('a.qu');
    s.closeFile('a.qu');
    s.openFile(file('a.qu', 'a'));
    expect(keyOf('a.qu')).not.toBe(first);
  });

  it('focuses the open tab for the same Windows file spelled differently', () => {
    const s = useIDEStore.getState();
    s.openFile(file('C:\\w\\a.qu', 'a'));
    s.openFile(file('c:/w/A.qu', 'disk text'));
    expect(tabs()).toHaveLength(1);
    expect(useIDEStore.getState().activeFileId).toBe('C:\\w\\a.qu');
    expect(samePath('/w/a.qu', '/w/A.qu')).toBe(false);
  });

  it('stays unsaved when the text changed while it was being written', () => {
    const s = useIDEStore.getState();
    s.openFile(file('a.qu', 'one'));
    s.updateFileContent('a.qu', 'two');
    s.markFileSaved('a.qu', { path: 'a.qu', name: 'a.qu' }, 'one');
    expect(tabs()[0].isDirty).toBe(true);
    s.markFileSaved('a.qu', { path: 'a.qu', name: 'a.qu' }, 'two');
    expect(tabs()[0].isDirty).toBe(false);
  });

  it('never ends up with two tabs of one file after Save As onto an open one', () => {
    const s = useIDEStore.getState();
    s.openFile(file('C:\\w\\a.qu', 'a'));
    const id = s.newUntitledFile();
    s.markFileSaved(id, { path: 'C:\\w\\a.qu', name: 'a.qu' });
    expect(tabs()).toHaveLength(1);
    expect(useIDEStore.getState().activeFileId).toBe('C:\\w\\a.qu');
  });

  it('shows a drawing and its source side by side, and the drawing follows a save', () => {
    const s = useIDEStore.getState();
    s.openFile({ ...file('C:\\w\\p.svg', '<svg/>'), kind: 'svg' as const });
    s.openFile({ ...file('source:C:\\w\\p.svg', '<svg/>', 'C:\\w\\p.svg') });
    expect(tabs()).toHaveLength(2);
    expect(useIDEStore.getState().activeFileId).toBe('source:C:\\w\\p.svg');
    s.updateFileContent('source:C:\\w\\p.svg', '<svg>new</svg>');
    s.markFileSaved('source:C:\\w\\p.svg', { path: 'C:\\w\\p.svg', name: 'p.svg' }, '<svg>new</svg>');
    expect(tabs().map((t) => [t.id, t.isDirty, t.content])).toEqual([
      ['C:\\w\\p.svg', false, '<svg>new</svg>'],
      ['source:C:\\w\\p.svg', false, '<svg>new</svg>'],
    ]);
  });

  it('lets an untitled tab take over the model that was typed into', () => {
    const id = useIDEStore.getState().newUntitledFile('qu-tab:/typed');
    expect(keyOf(id)).toBe('qu-tab:/typed');
  });
});
