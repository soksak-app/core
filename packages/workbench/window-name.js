// The name of the window of this page, which its start document carries (docs/spec/native-host.md#page-start). The errors of the
// layout operations, the services and the dialogs name it, so it lives in a module that imports nothing.

let windowName = null;

/** Takes the name of the window of this page from its start document. A name that is not a nonempty string is refused. */
export function nameWindow(name) {
  if (typeof name !== "string" || name === "") throw new TypeError(`start document window must be the name of the window, not ${JSON.stringify(name)}`);
  windowName = name;
}

/** The name of the window of this page, which the layout operations, the services and the dialogs name (docs/spec/plugins.md#services). */
export function nameOfWindow() {
  if (windowName === null) throw new Error("the window of this page has no name; the start document did not name it");
  return windowName;
}
