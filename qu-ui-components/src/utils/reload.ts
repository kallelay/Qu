/** What "reload from disk" should do with a tab. `ask`: unsaved text would be
 *  replaced, so the user decides. `nothing`: the buffer already is the file. */
export type ReloadDecision = 'ask' | 'reload' | 'nothing';

export function decideReload(dirty: boolean, diskText: string, buffer: string): ReloadDecision {
  if (diskText === buffer) return 'nothing';
  return dirty ? 'ask' : 'reload';
}
