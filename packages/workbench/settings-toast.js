// The undo toast of the settings tab (docs/spec/settings.md#saving-and-undo). A change of a setting shows its text with the button Undo for
// five seconds. The toast has no close control and it is not an error: it uses no error color and no error display path. Its five seconds
// are a deadline of the notice store, so one clock closes every toast and the pointer and the focus hold it as they hold a notice.
import { holdWhile } from "./notice-view.js";
import { toast } from "./settings-components.js";
import { notificationStore } from "./tab-reports.js";

/** The time that the toast stays, in milliseconds (docs/spec/settings.md#saving-and-undo). */
export const UNDO_MS = 5000;

/** The toast in front, {text, command, params}, or null. A new toast replaces the one that is shown. */
let current = null;
/** Drops the deadline of the toast in front, and releases the hold of its drawn element. */
let dropDeadline = () => {};
let releaseHold = () => {};
/** The serial of the toasts: each new toast has its own id and deadline. */
let serial = 0;
/** Calls fn when the toast of the tab changes. */
let changed = () => {};

/** Sets the function that redraws the foot of the tab when the toast changes. */
export function onUndoChange(fn) {
  changed = fn;
}

/**
 * Shows the toast with text; pressing its button runs command with params (the change with the old value). detail is the change as the
 * status reports it: {key, label, old, new}.
 */
export function showUndo(text, command, params, detail) {
  if (typeof text !== "string" || text === "") throw new Error("an undo toast needs its text");
  dropDeadline();
  releaseHold();
  serial += 1;
  const id = `settings-undo-${serial}`;
  const shown = { id, text, command, params, detail };
  current = shown;
  dropDeadline = notificationStore().deadline(id, UNDO_MS, () => {
    if (current === shown) dismissUndo();
  });
  changed();
}

/** Removes the toast and its deadline. */
export function dismissUndo() {
  dropDeadline();
  dropDeadline = () => {};
  releaseHold();
  releaseHold = () => {};
  current = null;
  changed();
}

/** The text of the toast in front, or null. */
export const undoText = () => (current === null ? null : current.text);

/** The toast element of the foot, or null when no toast is shown. The button runs core.settings-tab.undo. */
export function undoElement() {
  releaseHold();
  releaseHold = () => {};
  if (current === null) return null;
  const el = toast({ text: current.text });
  releaseHold = holdWhile(el, notificationStore(), current.id);
  return el;
}

/** The command and parameters that the button Undo runs, or null. */
export const undoAction = () => (current === null ? null : { command: current.command, params: current.params });

/** The toast of the status: {key, label, old, new}, or null. */
export const undoState = () => (current === null ? null : current.detail);
