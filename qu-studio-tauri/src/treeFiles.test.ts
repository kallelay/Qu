import { describe, expect, it, vi } from 'vitest';
import type { FileNode } from '@qu/ui-components';

vi.mock('@qu/ui-components', async () => vi.importActual<object>('../../qu-ui-components/src/store/ideStore'));
const { missingFromTree } = await import('./treeFiles');

const file = (path: string): FileNode => ({ id: path, name: path, path, type: 'file' });
const tree: FileNode[] = [
  { id: 'sub', name: 'sub', path: 'C:\\w\\sub', type: 'folder', children: [file('C:\\w\\sub\\deep.qu')] },
  file('C:\\w\\a.qu'),
];

describe('missingFromTree', () => {
  it('is true for a new file, at the top or in a subfolder', () => {
    expect(missingFromTree(tree, 'C:\\w', 'C:\\w\\new.qu')).toBe(true);
    expect(missingFromTree(tree, 'C:\\w\\', 'c:/W/sub/new.qu')).toBe(true);
    expect(missingFromTree([], '/w', '/w/new.qu')).toBe(true);
  });
  it('is false for a file the tree shows already, however it is spelled', () => {
    expect(missingFromTree(tree, 'C:\\w', 'c:/w/A.qu')).toBe(false);
    expect(missingFromTree(tree, 'C:\\w', 'C:\\w\\sub\\deep.qu')).toBe(false);
  });
  it('is false outside the folder, or with none open', () => {
    expect(missingFromTree(tree, 'C:\\w', 'C:\\w2\\new.qu')).toBe(false);
    expect(missingFromTree(tree, null, 'C:\\w\\new.qu')).toBe(false);
  });
});
