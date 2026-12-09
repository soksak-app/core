// The only path that shows an error to the user (docs/spec/exposure.md#error-presentation). An error is a notice of the kind error of the notice store
// (notices.js); its toasts, status lines and center entries are drawn by notice-view.js. The application log gets one record when the error
// appears or merges, which the store writes, so the record stays after the next draw removes the display.
import { NOTICE_TEXT_LIMIT, NOTICE_TITLE_LIMIT } from "@soksak/plugin-api";
import { notificationStore, onTabReports } from "./tab-reports.js";
import { mountNoticeView } from "./notice-view.js";

/**
 * Shows the error text of the place where as an error notice whose origin is where, and writes its application log record when the error
 * appears or merges. The control whose operation failed keeps its label and its recovery actions (docs/spec/exposure.md). detail is kept only
 * in the log.
 */
export function showError(document, where, text, detail = "") {
  errorToasts(document).show(text, detail, where, where);
}

/** Writes the error record of where to the application log without a toast: the inline form of an error the page draws at its element. */
export function recordError(document, where, text) {
  errorToasts(document).record(where, text);
}

/** Withdraws the error of the origin where; its toast and status line close and its center entry stays, read. */
export function hideError(document, where) {
  errorToasts(document).withdraw(where);
}

const views = new WeakMap();

/** Returns the error display of a document: the notices of the page and the view that draws them into the document. */
export function errorToasts(document) {
  if (!views.has(document)) views.set(document, createErrorDisplay(document, notificationStore()));
  return views.get(document);
}

// The error shows on one line: the control characters, the line breaks included, become " · ". The title is the text before the first ": "
// when it has 1 to NOTICE_TITLE_LIMIT characters, else the words of the line that fit in NOTICE_TITLE_LIMIT characters, or its first
// NOTICE_TITLE_LIMIT characters when its first word is longer; the text is the rest after the title and its separator, up to
// NOTICE_TEXT_LIMIT characters (docs/spec/notifications.md#notices). The application log keeps the text as it was reported.
// The line is read as its Unicode scalar values, the unit of the limits, so a cut never splits a character.
function titleAndText(text) {
  const line = [...text.replace(/[\u0000-\u001f\u007f-\u009f]+/g, " · ")];
  if (line.length === 0) return { title: "error", text: "" };
  const part = (from, to) => line.slice(from, to).join("");
  const colon = line.findIndex((character, index) => character === ":" && line[index + 1] === " ");
  if (colon > 0 && colon <= NOTICE_TITLE_LIMIT) return { title: part(0, colon), text: part(colon + 2, colon + 2 + NOTICE_TEXT_LIMIT) };
  // counts items: the characters spread from the line.
  if (line.length <= NOTICE_TITLE_LIMIT) return { title: part(0), text: "" };
  const space = line.lastIndexOf(" ", NOTICE_TITLE_LIMIT);
  if (space <= 0) return { title: part(0, NOTICE_TITLE_LIMIT), text: part(NOTICE_TITLE_LIMIT, NOTICE_TITLE_LIMIT + NOTICE_TEXT_LIMIT) };
  return { title: part(0, space), text: part(space + 1, space + 1 + NOTICE_TEXT_LIMIT) };
}

/**
 * Creates the error display of document over store, the notice store its errors are shown and recorded through. errorToasts passes the
 * page store; a test passes a store that runs on its own clock (tab-reports.js createPageNotices).
 */
export function createErrorDisplay(document, store) {
  const view = mountNoticeView(document, store);
  return {
    /** Redraws the notices of document; the store's onChange calls it when a notice changes. */
    redraw: () => view.redraw(),
    /** Shows the failure of a named origin until that origin changes or recovers. An empty origin is an occurrence of its own. */
    show(reason, detail = "", origin = "", where = "workbench") {
      const text = String(reason);
      const { title, text: body } = titleAndText(text);
      store.show({ kind: "error", title, text: body, origin: origin === "" ? null : origin, detail, where, logText: text });
    },
    /** Writes the error record of place to the application log without a notice. */
    record: (place, text) => store.record(place, text),
    /** Withdraws the error of an origin. */
    withdraw(origin) {
      store.withdrawOrigin(origin);
    },
    /** The text of the error of an origin, closed or not, or null once the origin is withdrawn. */
    text: (origin) => store.textOf(origin),
    /** The text of the newest shown toast, or null. */
    newest: () => store.newestMessage(),
    /** Closes the shown toast with the text; false when no shown toast has it. */
    dismiss: (text) => store.closeMessage(text),
    /** Moves the notice stack to the foreground content of a dialog or the main document. */
    place: (root) => view.place(root),
    /** Calls fn when the notices change; returns the function that ends the call. */
    watch: (fn) => onTabReports(fn),
    /** Whether a close control of a toast no longer belongs to a shown toast in root. */
    obsoleteClose: (key, root) => view.obsoleteClose(key, root),
  };
}
