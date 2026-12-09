// The shown file of the debug view as the status core.debug reports it (docs/spec/debug.md#status).

/**
 * The status of the shown file of a read `{path, size, truncated, kind, text}`: `{path, size, truncated, kind, length, loaded}`, where
 * `length` is the number of characters of the shown text and `loaded` whether the shown file is drawn, a text at once and an image at
 * its load event.
 */
export function viewingOf(read) {
  return { path: read.path, size: read.size, truncated: read.truncated, kind: read.kind, length: [...read.text].length, loaded: read.kind !== "image" };
}
