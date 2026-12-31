import { samePath, type FileNode } from '@qu/ui-components';

const inside = (path: string, folder: string) => {
  const root = folder.replace(/[\\/]+$/, '');
  return /^[\\/]/.test(path.slice(root.length)) && samePath(path.slice(0, root.length), root);
};
const lists = (nodes: FileNode[], path: string): boolean =>
  nodes.some((n) => (n.type === 'folder' ? lists(n.children ?? [], path) : samePath(n.path, path)));

/** Whether a file just saved belongs into the shown tree of `folder` but is not
 *  in it yet. Listing a big folder again takes seconds, so it is not done for
 *  every Ctrl+S, only for a file that is really missing. */
export function missingFromTree(tree: FileNode[], folder: string | null, path: string): boolean {
  return folder !== null && inside(path, folder) && !lists(tree, path);
}
