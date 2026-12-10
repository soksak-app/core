// The dialog of the window (docs/spec/plugins.md#dialogs). A view opens a declared page of its plugin as the dialog surface, whose
// seat is the content of the window below the title bar; a window holds one dialog at a time. The plane draws the seat of the open
// dialog in each draw (dialog-seat.js), so the placement that follows holds the dialog surface, and the end of the dialog leaves the
// seat out of the next draw, which releases the surface as the close of a tab releases its surface. This module reads no document
// at its load, because the modules of the surfaces read it.
import { dialog as declaredDialog } from "./registry.js";
import { hideError, showError } from "./shown-errors.js";
import { dialogChanged, nativeModal, onModalState, useDialogs } from "./host.js";
import { plugin as registeredPlugin } from "./registry.js";
import { tabFilesStore, tabStateStore } from "./projects.js";
import { reportTitle, tabLabel } from "./tab-reports.js";
import * as parts from "./components-shell.js";
import { nameOfWindow } from "./window-name.js";

/* The open dialog: {surface, plugin, name, opener, slot, resolve, reject, mounted}, or null. A shown modal is the open dialog too, with
   modal true (docs/spec/plugins.md#presentations). */
let open = null;
/* The modals of the window in the order of their opens, the shown one first while it is shown: {id, surface, plugin, name, opener, params,
   place, slot, mounted, modal: true}. */
let modals = [];
/* The count of the modals that this page opened, which numbers their surface ids. */
let modalCount = 0;
const listeners = new Set();
const changed = () => {
  // The seat of the dialog leaves the title bar out, so the title bar is inert while the window shows a dialog: it takes no pointer and
  // no focus (docs/spec/plugins.md#dialogs).
  for (const bar of document.querySelectorAll(".chrome-bar")) bar.toggleAttribute("inert", open !== null);
  dialogChanged();
  for (const fn of [...listeners]) fn();
};

/** Calls fn when a dialog opens or ends. Returns the function that removes it. */
export function onDialogChange(fn) {
  listeners.add(fn);
  return () => listeners.delete(fn);
}

/** The surface id of the open dialog, or null when the window shows none. */
export const dialogSurface = () => (open === null ? null : open.surface.surfaceId);

/** The open dialog as the statuses report it, {surface, plugin, name, opener}, or null. */
export const dialogState = () => (open === null ? null
  : { surface: open.surface.surfaceId, plugin: open.plugin, name: open.name, opener: open.opener });

/** The plugin of the surface when it is the surface of the open dialog, or null for any other surface. */
export const dialogSurfacePlugin = (surface) => (open !== null && open.surface.surfaceId === surface ? open.plugin : null);

/** The refusal of a native modal while a dialog is open, or null when the window shows no dialog (docs/spec/native-modals.md). */
export const dialogRefusal = () => (open === null ? null : `the window shows the dialog ${open.name} of ${open.plugin}`);

/** The name of the start value dialog of a modal, which no declared dialog has (docs/spec/plugins.md#presentations). */
export const MODAL_DIALOG = "@modal";

useDialogs({ surface: dialogSurface, state: dialogState, refusal: dialogRefusal });

// The place of the error display of the dialog name of plugin.
const errorPlace = (plugin, name) => `dialog ${plugin} ${name}`;

/**
 * Opens the dialog name of plugin for the view of the surface opener with params, and resolves with the result of its close. The
 * signal is the signal of the open call: every end of the call other than its reply aborts it and removes the dialog. modal is the
 * id of the native modal that the window shows, or null.
 */
export function openDialog({ plugin, name, params, opener, signal, modal }) {
  const declared = declaredDialog(plugin, name);
  if (declared === null) throw new Error(`view call runtime.dialog.open ${name} is not a dialog of ${plugin}`);
  if (open !== null) throw new Error(`view call runtime.dialog.open: ${dialogRefusal()}`);
  if (modal !== null) throw new Error(`view call runtime.dialog.open: the window shows the modal ${modal}`);
  if (signal.aborted) throw new Error("cancelled");
  const surface = declared.surface(opener, params);
  const slot = parts.dialogSeatElement(document);
  slot.dataset.nativeSurface = "view";
  slot.dataset.nativeSurfaceId = surface.surfaceId;
  slot.dataset.nativeSeat = "dialog";
  slot.dataset.nativePlugin = plugin;
  slot.dataset.nativeTitle = name;
  slot.dataset.nativeDim = "false";
  hideError(document, errorPlace(plugin, name));
  return new Promise((resolve, reject) => {
    const entry = { surface, plugin, name, opener, slot, resolve, reject, mounted: false };
    open = entry;
    signal.addEventListener("abort", () => end(entry, () => reject(new Error("cancelled"))), { once: true });
    changed();
  });
}

/** Closes the dialog of the dialog view of the surface caller with result, which the open call of the opener replies with. */
export function closeDialog(caller, result) {
  if (open === null || open.surface.surfaceId !== caller) throw new Error("view call runtime.dialog.close is served only to a dialog");
  const entry = open;
  // The open of a modal has no caller that waits, so the result of its close is ignored (docs/spec/plugins.md#presentations).
  // default: a modal entry has no resolve, because nothing waits for its result.
  end(entry, () => entry.resolve?.(result));
}

/** The open dialog entry {surface, plugin, name, slot, mounted}, which the seat draws, or null. */
export const openDialogEntry = () => open;

/**
 * Ends the dialog entry with the error text of its view, which the error display shows, and the open call fails with it. A view of a
 * dialog that already ended shows no error, because the window no longer shows that dialog.
 */
export function failDialog(entry, text) {
  if (open !== entry) return;
  // default: a modal entry has no reject, because nothing waits for its open; the error display shows the text.
  end(entry, () => entry.reject?.(new Error(text)));
  showError(document, errorPlace(entry.plugin, entry.name), text);
}

/**
 * Ends the dialog entry when it is the open one: the next draw leaves its seat out, and settle answers the open call. A modal gives its tab
 * files to the tab filesTo when core.modal.place made one of it.
 */
function end(entry, settle, filesTo = null) {
  if (open !== entry) return;
  open = null;
  if (entry.modal) endModal(entry, filesTo);
  settle();
  showNextModal();
  changed();
}

/* ── Modals (docs/spec/plugins.md#presentations) ───────────────────────────
   A modal presents the surface of a plugin that declares the presentation modal over the window. It is a dialog surface for the host,
   dialog/<window>/<plugin>/@modal-<n>, with the composition and the params of a tab of the plugin and the start value dialog
   {name: "@modal", opener}. The modals wait in the order of their opens; the first is shown while the window shows no dialog and no native
   modal. */

/** The modal entries of the window, the shown one first. */
export const modalEntries = () => modals;

/** The modal entry of the surface id, or null. */
// default: a surface id that is no modal of the window has no entry.
export const modalOf = (id) => modals.find((entry) => entry.id === id) ?? null;

/** The ids of the modals that this page opened and that ended, which a close answers again. */
const endedModals = new Set();

/** Whether the surface id names a modal that this page opened, shown, waiting or ended. */
export const wasModal = (id) => modalOf(id) !== null || endedModals.has(id);

/** core.modals: the modals of the window, the shown one first and then the waiting ones in their order. */
export const modalsState = () => modals.map((entry) => ({
  tab: entry.id, plugin: entry.plugin, params: entry.params, title: tabLabel(entry.id), place: { ...entry.place },
  opener: entry.opener, shown: open === entry,
}));

/**
 * Adds a modal of plugin with params, whose place is {card, side, neighbour} and whose opener is the surface of the caller or core, and
 * answers its surface id. A modal of the plugin with params equal as JSON values that is shown or waits is answered again.
 */
export function openModal({ plugin, params, place, opener }) {
  const text = JSON.stringify(params);
  const same = modals.find((entry) => entry.plugin === plugin && JSON.stringify(entry.params) === text);
  if (same) return same.id;
  modalCount += 1;
  const id = `dialog/${nameOfWindow()}/${plugin}/${MODAL_DIALOG}-${modalCount}`;
  const surface = { ...registeredPlugin(plugin).surface(id), surfaceId: id, pluginId: plugin, params, section: null,
    dialog: { name: MODAL_DIALOG, opener }, modal: true };
  const slot = parts.dialogSeatElement(document);
  slot.dataset.nativeSurface = "view";
  slot.dataset.nativeSurfaceId = id;
  slot.dataset.nativeSeat = "dialog";
  slot.dataset.nativePlugin = plugin;
  slot.dataset.nativeTitle = MODAL_DIALOG;
  slot.dataset.nativeDim = "false";
  modals.push({ id, surface, plugin, name: MODAL_DIALOG, opener, params, place, slot, mounted: false, modal: true });
  showNextModal();
  changed();
  return id;
}

/** Shows the first waiting modal while the window shows no dialog and no native modal. */
function showNextModal() {
  if (open !== null || nativeModal() !== null || modals.length === 0) return;
  open = modals[0];
  hideError(document, errorPlace(open.plugin, open.name));
}

/**
 * Removes the modal entry from the modals and its state from the tab state store; its view, when it was shown, closes with its seat. The tab
 * files of the modal end with its tab state, or move to the tab filesTo that core.modal.place made of it, which starts with that state
 * (docs/spec/native-surfaces.md#data-files). The removal and the move change nothing for a modal without a folder.
 */
function endModal(entry, filesTo = null) {
  modals = modals.filter((other) => other !== entry);
  endedModals.add(entry.id);
  reportTitle(entry.id, null);
  const store = tabStateStore();
  // default: a page whose tab state store is not open holds no state of the modal.
  if (store?.entry(entry.id)) store.removeAfter(Promise.resolve(), [entry.id]);
  const files = tabFilesStore();
  if (files === null) return;
  const done = filesTo === null ? files.ended(entry.id) : files.move(entry.id, filesTo);
  done.catch((error) => showError(document, `tab files ${entry.id}`, error.message));
}

/** Ends the modal id, shown or waiting; a modal that already ended changes nothing. filesTo is the tab that takes its tab files. */
export function closeModal(id, filesTo = null) {
  const entry = modalOf(id);
  if (entry === null) return;
  if (open === entry) {
    end(entry, () => {}, filesTo);
    return;
  }
  endModal(entry, filesTo);
  changed();
}

/** The last tab state that the view of the modal id wrote, {format, value}, or null. */
// default: a modal whose view wrote no tab state starts its tab with none.
export const modalTabState = (id) => tabStateStore()?.entry(id)?.state ?? null;

// A native modal that closes lets the first waiting modal show.
onModalState(() => {
  if (open !== null || modals.length === 0 || nativeModal() !== null) return;
  showNextModal();
  if (open !== null) changed();
});

