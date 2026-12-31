/** Something the page asks an editor to do once: insert, replace, go to a line. */
export interface OneShot {
  token: number;
  /** The document it is for (`modelKey`). Not given: the one that is shown. */
  document?: string;
}

const done = new WeakSet<object>();

/**
 * Whether `request` is still to be carried out by the editor that shows
 * `document`: yes once for every request, however often the editor is taken
 * down and made again. The page keeps its last request; without this, a text
 * went into the file a second time when the user came back from another view.
 * A request for another document is dropped, not kept until that one is shown.
 */
export function takeRequest(request: OneShot | null | undefined, document: string | undefined): boolean {
  if (!request || done.has(request)) return false;
  done.add(request);
  return request.document === undefined || request.document === document;
}
