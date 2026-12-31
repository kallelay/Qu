import { describe, expect, it } from 'vitest';
import { decideReload } from './reload';

describe('decideReload', () => {
  it('asks before unsaved text is replaced', () => {
    expect(decideReload(true, 'a = 1', 'a = 2')).toBe('ask');
  });
  it('reloads a tab with no unsaved edits', () => {
    expect(decideReload(false, 'a = 1', 'a = 2')).toBe('reload');
  });
  it('does nothing when the buffer already is the file', () => {
    expect(decideReload(true, 'a = 1', 'a = 1')).toBe('nothing');
    expect(decideReload(false, '', '')).toBe('nothing');
  });
});
