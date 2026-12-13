// Compositor that simulates native surfaces.
//
// declared and applied share one record of one commit. Read separately, they would be two values of different
// times, and their difference could not be interpreted.
//
// This module does not know the structure of the plane. The plane writes the position and content of a surface
// into data attributes of the slot element, and this module reads those attributes to measure and report.
import { native, surfaces as app } from "./host.js";
import { gridScale } from "./device-grid.js";
import { chromeRow, drawnFrameText } from "./frame-text.js";
import { onRunEnd, runActive, setRunActive } from "./run-state.js";
import { cardBodyStandInElement, cardBodySurfaceElement } from "./components-card.js";
import { emptySlot, setSurfaceLabel } from "./components-cards.js";

const plane = document.getElementById("plane");

/* Receiver of completed commits. Verification connects here. */
let listener = null;

/** Registers the function that is called on every commit. */
export function onCommit(fn) {
  listener = fn;
}

/* Listener for the two ends of a run. */
let edge = null;

/**
 * Registers the function that is called when a run starts and when it ends.
 *
 * The application also detects the same two ends through the settled flag that the commit carries. Code inside
 * the page that has to know those two ends attaches here.
 */
export function onRun(fn) {
  edge = fn;
}

/** Whether updates are continuing now. */
let going = false;

let seq = 0;
let latestRecord = null;
let aheadRecord = null;
/* Number of the commit published ahead. The ahead record exists only when a commit with that number is made. */
let aheadSeq = -1;
let aheadComplete = false;
/* The presentation request of the newest drawn commit: it ends when the host placement of that commit has sent the request, or when the
   placement ends without one (presentationRequested). */
let drawnRequest = Promise.resolve();
const drawn = new Map();
const slotSurfaces = new WeakMap();

/** Associates the complete declaration and start values with the DOM slot for this render. */
export function setSlotSurface(slot, surface) {
  if (!slot || slot.dataset.nativeSurfaceId !== surface?.surfaceId || slot.dataset.nativePlugin !== surface?.pluginId) {
    throw new TypeError(`surface descriptor does not match slot ${slot?.dataset.nativeSurfaceId ?? "none"}`); // default: the diagnostic names a missing slot explicitly.
  }
  slotSurfaces.set(slot, surface);
}

/** Removes the descriptor when a slot becomes a placeholder rather than a surface. */
export function clearSlotSurface(slot) {
  slotSurfaces.delete(slot);
}

function slotSurface(slot) {
  const surface = slotSurfaces.get(slot);
  if (!surface || slot.dataset.nativeSurfaceId !== surface.surfaceId || slot.dataset.nativePlugin !== surface.pluginId) {
    throw new Error(`surface slot ${slot.dataset.nativeSurfaceId} has no current descriptor`);
  }
  return surface;
}

/**
 * The seats of the spec surfaces that the plane holds, by surface id, each {visible, dim, frame} with its frame in the plane: a spec
 * surface is drawn by the page in its slot, so the slot names its surface without data-native-surface and no host placement holds it
 * (docs/spec/plugin-ui.md). core.surfaces lists them (docs/spec/exposure.md#plugin-processes).
 */
export function specSurfaceSeats() {
  const seats = new Map();
  const host = plane.getBoundingClientRect();
  for (const slot of plane.querySelectorAll("[data-native-surface-id]:not([data-native-surface])")) {
    const surface = slotSurfaces.get(slot);
    if (surface?.composition?.kind === "spec" && surface.surfaceId === slot.dataset.nativeSurfaceId) {
      seats.set(surface.surfaceId, { visible: effectiveVisible(slot), dim: slot.dataset.nativeDim === "true", frame: planeFrame(slot.getBoundingClientRect(), host) });
    }
  }
  return seats;
}

/** The spec surfaces that the plane shows. The memory saver reads them as shown tabs. */
export function shownSpecSurfaces() {
  return [...specSurfaceSeats()].filter(([, seat]) => seat.visible).map(([id]) => id);
}

/** Element of the card that owns the slot: the ancestor that has the data-card-id the plane wrote. */
const cardEl = (slot) => slot.closest("[data-card-id]");

/**
 * Reads the document with read while the card element el has the size of rect, and restores its size. It writes and restores inside
 * the same task, so the document renders nothing in between, as measureAt of frame-text.js does for the text scale.
 */
function sizedCard(el, rect, read) {
  const { width, height } = el.style;
  el.style.width = `${rect.w}px`;
  el.style.height = `${rect.h}px`;
  try {
    return read();
  } finally {
    el.style.width = width;
    el.style.height = height;
  }
}

/** Returns the last commit record, or null when there is none. */
export const latest = () => latestRecord;

/**
 * Record published ahead by the previous render, or null when nothing was published ahead.
 *
 * When the render ends, the measured record becomes the last commit, so whether the prediction was right can
 * be known only by comparing against this value then.
 */
export const ahead = () => aheadRecord;

/* Last record for which the host answered up to the actual position. The answer arrives asynchronously, so the
   latest commit may not have it yet. The check that compares declaration and application reads this value. */
let seatedRecord = null;

/** Last record filled up to the actual position, or null when there is none. */
export const seated = () => seatedRecord;

/** Whether the latest DOM commit is waiting for the native placement answer of the host. */
export const placementPending = () => Boolean(
  latestRecord && (!seatedRecord || latestRecord.seq > seatedRecord.seq),
);

function surfaceEl(id) {
  let el = drawn.get(id);
  if (el) return el;
  el = cardBodySurfaceElement(document, { id });
  plane.appendChild(el);
  drawn.set(id, el);
  return el;
}

/**
 * Whether this surface is shown now.
 *
 * The DOM cannot draw over a native surface, so while something is drawn over a surface, capture-hidden hides
 * the surface and the DOM draws a snapshot.
 */
const effectiveVisible = (slot) => {
  const { width, height } = slot.getBoundingClientRect();
  return slot.dataset.nativeCaptureHidden !== "true" && slot.closest("[hidden]") === null && width > 0 && height > 0;
};

/* Whether this commit is the last update, or updates are continuing.
   While a divider is dragged, a commit occurs on every frame, and it stops on release. The view sets
   data-dragging on the divider while dragging and removes it before the last render on release, so the last
   render returns true.

   The code that draws surfaces selects its way of applying by this value. It conveys only whether more updates
   follow, not the cause of the change. */
const settled = () => plane.querySelector(".sp-divider[data-dragging]") === null;

/**
 * The raise of the seat of slot, the number that the workbench gave the layer at its last raise
 * (docs/spec/native-surfaces.md#surface-host-container).
 */
// default: a seat that is no layer seat, or a layer that was never raised, carries the raise 0.
const seatRaise = (slot) => Number(slot.dataset.nativeRaise ?? 0);

/** List of surface slots. Reads the data attributes that the plane wrote as they are. */
const slots = () =>
  plane.querySelectorAll("[data-native-surface][data-native-surface-id]");

/* The paint clip is a literal path in the inline style of the application background element. A change of a style
   sheet makes WebKit rebuild the style resolver of the document and resolve the style of every element again
   (Style::Scope::didChangeStyleSheetContents), while an inline style change resolves the style of that element only.
   Passing the path through a custom property makes WebKit draw the clip wrongly and the whole document disappears. */
const background = () => {
  const el = document.querySelector(".app-background");
  if (!el) throw new Error("the page has no application background element .app-background");
  return el;
};
/** Sequence number of the placement record last written into the paint clip. */
let clippedSeq = 0;
/** Placement request last sent to the host: the holes of the answer (rects, null before the answer) and the sequence number of the commit that drew it (drawnSeq). */
let sentPlacement = null;

/* Holes of the newest acknowledged presentation that the clip does not hold yet: {seq, rects}, or null. */
let acknowledgedHoles = null;
/* Whether an animation frame that writes the acknowledged holes is requested. */
let holesFrame = false;

/**
 * Keeps the holes of the acknowledged presentation of commit seq for the clip. Answers can arrive in an order
 * different from the requests. Under load, if the answer of an earlier placement during a drag arrives later than
 * the answer of a later placement, the holes of the earlier placement would overwrite those of the later one, so
 * only the holes of a commit newer than the ones kept or written are kept.
 *
 * During a run the next drawn commit writes them in its own draw. An animation frame starts a rendering update of
 * the main document, and its layer commit can still be in flight when the next draw of the run asks for its
 * presentation; WebKit then holds that draw until the next display refresh (docs/spec/native-surfaces.md). Outside
 * a run, and at the end of a run, one animation frame after the acknowledgement writes them.
 */
function acknowledgeHoles(seq, rects) {
  if (seq < clippedSeq || (acknowledgedHoles && seq < acknowledgedHoles.seq)) return;
  acknowledgedHoles = { seq, rects };
  if (!runActive()) writeHolesNextFrame();
}

function writeHolesNextFrame() {
  if (!acknowledgedHoles || holesFrame) return;
  holesFrame = true;
  requestAnimationFrame(() => {
    holesFrame = false;
    writeAcknowledgedHoles();
  });
}

/** Writes the kept holes of the acknowledged presentation into the clip. */
function writeAcknowledgedHoles() {
  const holes = acknowledgedHoles;
  acknowledgedHoles = null;
  if (!holes || holes.seq < clippedSeq) return;
  clippedSeq = holes.seq;
  syncNativePaintClip(holes.rects);
}
onRunEnd(writeHolesNextFrame);

/** Excludes only the rectangles of the shown native surfaces from the app background as holes in actual pixels. */
function syncNativePaintClip(rects) {
  if (!native) {
    background().style.removeProperty("clip-path");
    return;
  }
  const width = Math.max(1, window.innerWidth);
  const height = Math.max(1, window.innerHeight);
  // A hole is wound opposite to the outer rectangle so that the default nonzero rule subtracts it. The evenodd
  // keyword form is supported differently by each engine, but every engine that knows path() interprets the
  // winding direction the same way.
  const holes = rects.map((rect) =>
    `M${rect.x},${rect.y}v${rect.h}h${rect.w}v${-rect.h}Z`).join("");
  // Creating a new data URL for every commit makes the web process keep a decoded image per URL, so memory grows
  // from window resizing alone (V5-96-14-6-4-7). A path creates no image resource, so rewriting it on every
  // commit leaves nothing behind. Path coordinates refer to the border box of the element, and the background
  // element fills the body, which fills the window, so viewport coordinates are used as they are.
  // The clip is applied only to the background element. The background is painted only there, and unlike a mask,
  // clip-path also blocks pointer events in the clipped area, so clipping body would interrupt a drag over a hole.
  // The modal document copies the style sheets of the main document, so it receives neither this element nor its clip
  // (docs/spec/native-modals.md).
  background().style.setProperty("clip-path", `path("M0,0H${width}V${height}H0Z${holes}")`);
}

/**
 * Measures the current slots and commits them.
 *
 * Works only by call. It does not watch position changes; the code that decides the position calls it. The commit holds the height of the first drawn row.
 */
const planeFrame = (rect, host) => ({ x: rect.left - host.left, y: rect.top - host.top, w: rect.width, h: rect.height });

/**
 * The shapes of the frame: each shown element that marks itself with `data-shape` is an instance of a component that the host repeats
 * over the surface hosts, and gives its id, its frame in the plane and the computed values of its look
 * (docs/spec/hosts.md#platform-interface).
 */
function shapes() {
  const host = plane.getBoundingClientRect();
  return [...document.querySelectorAll("[data-shape]")].filter((el) => !el.hidden).map((el) => {
    const css = getComputedStyle(el);
    return {
      id: el.dataset.shape,
      rect: planeFrame(el.getBoundingClientRect(), host),
      radius: parseFloat(css.borderTopLeftRadius),
      lineWidth: parseFloat(css.borderTopWidth),
      fill: css.backgroundColor,
      line: css.borderTopColor,
    };
  });
}

export function publish() {
  const mine = ++seq;
  const host = plane.getBoundingClientRect();
  const snapshot = [];
  for (const slot of slots()) {
    const frame = planeFrame(slot.getBoundingClientRect(), host);
    snapshot.push({
      id: slot.dataset.nativeSurfaceId,
      layer: Number(slot.dataset.nativeLayer),
      raise: seatRaise(slot),
      title: slot.dataset.nativeTitle,
      plugin: slot.dataset.nativePlugin,
      dim: slot.dataset.nativeDim === "true",
      visible: effectiveVisible(slot),
      frame,
      surface: slotSurface(slot),
    });
  }
  // The grab areas of the drawn dividers, which the host gives to this document over its native views
  // (docs/spec/native-surfaces.md#surface-host-container). A divider of a hidden plane has no box and takes no pointer.
  const grabs = [];
  for (const divider of plane.querySelectorAll(".sp-divider")) {
    const frame = planeFrame(divider.getBoundingClientRect(), host);
    if (frame.w > 0 && frame.h > 0) grabs.push(frame);
  }
  return deliver(mine, snapshot, chromeRow(drawnFrameText()), grabs);
}

/** Ends the run unless a later gesture continued it. */
function endRun() {
  if (!going) setRunActive(false);
}

/**
 * Commits this snapshot and reports the edge of a run when a run started or ended. titlebar is the height of the first row of that placement.
 *
 * The run itself ends when the settled drawing has presented, so the work held until the end of a run does not compete with that drawing.
 * A settled preparation ends it only by failing, because no drawing follows a failed preparation.
 */
function deliver(mine, snapshot, titlebar, grabs) {
  const running = !settled();
  if (running !== going) {
    going = running;
    if (going) setRunActive(true);
    // default: the run-edge listener exists only when one was registered.
    edge?.(going);
  }
  const drawing = mine !== aheadSeq;
  const result = commit(mine, snapshot, !running, titlebar, grabs);
  if (!running && runActive()) {
    if (typeof result?.then === "function") result.then(drawing ? endRun : undefined, endRun);
    else if (drawing) endRun();
  }
  return result;
}

function validatePlacementAnswer(record, answer, nativeKinds = app.kinds) {
  if (!answer || typeof answer !== "object" || Array.isArray(answer)
      || Object.keys(answer).sort().join(",") !== "deferred,placements"
      || !Array.isArray(answer.deferred) || !Array.isArray(answer.placements)) {
    throw new TypeError("surface placement result must contain placements and deferred arrays");
  }
  const deferred = new Set(answer.deferred);
  if (answer.deferred.some((id) => typeof id !== "string" || id === "")) {
    throw new TypeError("surface placement result has an invalid deferred id");
  }
  if (deferred.size !== answer.deferred.length) throw new TypeError("surface placement result repeats a deferred id");
  // A drawn placement defers a view whose composition is not declared yet, and a preparation also defers an unmounted view
  // (docs/spec/native-surfaces.md#view-surfaces); each deferred id is a view of a native plugin in the request.
  const expectedIds = new Set(record.surfaces.map(({ id }) => id));
  if (expectedIds.size !== record.surfaces.length) throw new Error("surface placement request repeats an id");
  for (const id of deferred) {
    const surface = record.surfaces.find((candidate) => candidate.id === id);
    if (!surface) throw new Error(`surface placement cannot defer ${id}: id is not in the placement request`);
    if (!nativeKinds.includes(surface.plugin)) {
      throw new Error(`surface placement cannot defer ${id}: plugin ${surface.plugin} has no native surface`);
    }
    const kind = surface.surface?.composition?.kind;
    if (kind !== "view") throw new Error(`surface placement cannot defer ${id}: composition kind is ${kind ?? "missing"}`); // default: the diagnostic names a missing composition explicitly.
  }
  if (answer.placements.some((placement) => !placement || typeof placement !== "object"
      || typeof placement.id !== "string" || placement.id === "")) {
    throw new TypeError("surface placement result has an invalid placement id");
  }
  for (const placement of answer.placements) {
    const surface = record.surfaces.find((candidate) => candidate.id === placement.id);
    if (nativeKinds.includes(surface?.plugin)) {
      if (typeof placement.visible !== "boolean") throw new Error(`surface placement result has invalid visibility ${placement.id}`);
      if (![placement.x, placement.y, placement.w, placement.h].every(Number.isFinite)
          || placement.w < 0 || placement.h < 0) {
        throw new Error(`surface placement result has invalid geometry ${placement.id}`);
      }
      // A visible surface lies on the device pixels of the backing scale that the host fitted it with, which the window can change
      // before the page reads the answer, so the answer names that scale; a hidden surface is fitted to no grid.
      if (placement.visible) {
        if (!Number.isFinite(placement.scale) || placement.scale <= 0) {
          throw new Error(`surface placement result has invalid scale ${placement.id}: ${placement.scale}`);
        }
      } else if (placement.scale !== undefined) {
        throw new Error(`surface placement result has a scale for hidden ${placement.id}`);
      }
    }
  }
  const placedIds = new Set(answer.placements.map(({ id }) => id));
  if (placedIds.size !== answer.placements.length) throw new TypeError("surface placement result repeats a placement id");
  for (const id of placedIds) if (!expectedIds.has(id)) throw new Error(`surface placement result contains unexpected id ${id}`);
  for (const id of expectedIds) {
    if (deferred.has(id) && placedIds.has(id)) throw new Error(`surface placement result both places and defers ${id}`);
    if (!placedIds.has(id) && !deferred.has(id)) throw new Error(`surface placement result is missing ${id}`);
  }
  return { placements: answer.placements, deferred: answer.deferred };
}

/**
 * Sends the host-owned surfaces and projects the validated result onto one compositor record. held receives every surface that
 * the host placed for the complete request, the retained views outside the record included, because the host holds each of them
 * and the keyboard can go to it before the placement that shows it (docs/spec/exposure.md#the-keyboard-follows-the-focus-ring).
 */
export async function placeCompositorRecord(record, requestedSurfaces, send, nativeKinds = app.kinds, {
  activeIds = new Set(), mountedSurface = () => null, background = () => false,
  authorize = () => {}, prepare = async () => {}, held = () => {},
} = {}) {
  if (!record || typeof record !== "object" || !Array.isArray(record.surfaces)) {
    throw new TypeError("compositor placement record has no surfaces array");
  }
  if (!Array.isArray(requestedSurfaces) || typeof send !== "function" || !Array.isArray(nativeKinds)) {
    throw new TypeError("host placement projection requires surfaces, a sender, and native kinds");
  }
  if (record.surfaces.some((surface) => !surface || typeof surface !== "object"
      || typeof surface.id !== "string" || surface.id === "")) {
    throw new TypeError("compositor placement record has an invalid surface id");
  }
  if (requestedSurfaces.some((surface) => !surface || typeof surface !== "object"
      || typeof surface.id !== "string" || surface.id === "")) {
    throw new TypeError("host placement request has an invalid surface id");
  }
  const recordIds = new Set(record.surfaces.map(({ id }) => id));
  if (recordIds.size !== record.surfaces.length) throw new Error("compositor placement record repeats an id");
  const requestedIds = new Set(requestedSurfaces.map(({ id }) => id));
  if (requestedIds.size !== requestedSurfaces.length) throw new Error("host placement request repeats an id");
  for (const id of recordIds) {
    if (!requestedIds.has(id)) throw new Error(`host placement request omits compositor surface ${id}`);
  }
  if (!(activeIds instanceof Set) || typeof mountedSurface !== "function" || typeof background !== "function"
      || typeof authorize !== "function" || typeof prepare !== "function" || typeof held !== "function") {
    throw new TypeError("host placement projection requires active ids and surface lifecycle handlers");
  }
  const hostSurfaces = [];
  for (const surface of requestedSurfaces) {
    const { id } = surface;
    // Retained-only preparation metadata belongs to the workbench mount path, not the host placement contract.
    let hostSurface = surface;
    if (Object.hasOwn(surface, "retainedTextSize")) {
      hostSurface = { ...surface };
      delete hostSurface.retainedTextSize;
    }
    const isRecordSurface = recordIds.has(id);
    const isView = surface.surface?.composition?.kind === "view";
    const nativeView = isView && nativeKinds.includes(surface.plugin);
    if (!nativeView) {
      hostSurfaces.push(hostSurface);
      continue;
    }
    const mounted = mountedSurface(id);
    if (isRecordSurface) {
      authorize(id);
      hostSurfaces.push(hostSurface);
      continue;
    }
    // An active view without an undrawn slot waits for its drawn record only while unmounted.
    // A live mount stays in the complete request so native sync does not retire it.
    if (record.drawn === false && activeIds.has(id) && (!mounted || mounted.disposed)) continue;
    if (!isView || (mounted && !mounted.disposed)) {
      hostSurfaces.push(hostSurface);
      continue;
    }
    // A preparation precedes the plane draw; cold hidden views wait for the drawn placement to classify memory state.
    if (record.drawn === false) continue;
    if (background(surface)) continue;
    authorize(id);
    await prepare(surface);
    const prepared = mountedSurface(id);
    if (!prepared || prepared.disposed) {
      throw new Error(`retained view ${id} was not mounted after preparation`);
    }
    hostSurfaces.push(hostSurface);
  }
  const hostRecord = { ...record, surfaces: hostSurfaces };
  const answer = await send(hostRecord);
  const validated = validatePlacementAnswer(hostRecord, answer, nativeKinds);
  held(validated.placements.map(({ id }) => id));
  return {
    placements: validated.placements.filter(({ id }) => recordIds.has(id)),
    deferred: validated.deferred.filter((id) => recordIds.has(id)),
  };
}

function placementAnswer(record, answer) {
  const { placements, deferred: deferredIds } = validatePlacementAnswer(record, answer);
  const deferred = new Set(deferredIds);
  // A deferred view keeps its place empty until the page lays it out again, so the record holds it as deferred and not as a
  // surface with a seat (V7a in docs/spec/surface-composition.md#failure-behavior).
  record.deferred = [...deferredIds];
  if (deferred.size) {
    record.surfaces = record.surfaces.filter(({ id }) => !deferred.has(id));
    if (record.seq === aheadSeq) {
      aheadComplete = false;
      aheadRecord = null;
    }
  }
  return placements;
}

/**
 * The presentation request of the newest drawn commit, which ends when its host placement has sent the request or has ended. The layout
 * queue starts the next layout at that point, so the preparation of that layout, which measures the document on the thread of the page,
 * does not delay the request (docs/spec/native-surfaces.md#placement-sequence).
 */
export function presentationRequested() {
  return drawnRequest;
}

/** Cancels the preparation that its draw did not reach; options.handover hands its open transaction to the next preparation. The next commit then prepares again. */
export function cancelPrepared(options) {
  aheadRecord = null;
  // No drawing of this preparation follows, so a run that only waited for that drawing ends.
  endRun();
  return app.cancelPrepared(options);
}

/**
 * Prepares the next card placement. An existing surface whose position cannot be calculated is hidden first.
 * titlebar is the height of the first row that the next drawing will show, and the host sets the window title
 * bar to that height in the same transaction (docs/spec/native-surfaces.md#title-bar-height). grabs are the grab areas of the dividers
 * of the layout, in plane coordinates, as the draw places them (the commit hook of the view): the host gives them to this document
 * over its native views (docs/spec/native-surfaces.md#surface-host-container).
 */
export function publishAhead(rects, seated, titlebar, grabs) {
  if (!Array.isArray(grabs)) throw new TypeError("a preparation needs the grab areas of the dividers of its layout");
  aheadRecord = null;
  aheadComplete = true;
  const seats = [];
  // The kept sections of a window sidebar that its switch hides stand in no card (docs/spec/plugins.md#sections). Their slots are
  // hidden in every layout that keeps the side hidden, so the prediction measures the same hidden frame as the drawn commit, and they
  // are no card seat. A layout that holds the card of the side again draws them into that card at seats that the document before the
  // draw does not show, so that layout is no prediction and the commit after its draw measures them.
  let unseated = 0;
  // The seat of the dialog covers the content of the window below the title bar and stands in no card (docs/spec/plugins.md#dialogs),
  // so the prediction measures it in the document, where its fixed position already follows the window, and counts it apart from the
  // card seats; so does the seat of a layer at its frame (docs/spec/plugins.md#layers).
  let dialogs = 0;
  // The device pixel scale that this layout was made on, which every card seat of seated carries (plane.js). Each surface of the
  // prediction names it (verify V7c), a kept section as well.
  // default: a layout without a card seat names no scale (null), so its record is no prediction.
  const layoutGrid = seated.values().next().value?.grid ?? null;
  for (const slot of slots()) {
    const id = slot.dataset.nativeSurfaceId;
    // The seat of a dialog and the seat of a layer lie in the window and stand in no card, so the prediction measures them in the document
    // at their fixed position (docs/spec/plugins.md#layers).
    if (slot.dataset.nativeSeat === "dialog" || slot.dataset.nativeSeat === "layer") {
      dialogs++;
      seats.push({
        id,
        layer: Number(slot.dataset.nativeLayer),
        raise: seatRaise(slot),
        title: slot.dataset.nativeTitle,
        plugin: slot.dataset.nativePlugin,
        dim: false,
        bands: null,
        grid: layoutGrid,
        visible: effectiveVisible(slot),
        surface: slotSurface(slot),
        frame: planeFrame(slot.getBoundingClientRect(), plane.getBoundingClientRect()),
      });
      continue;
    }
    const el = cardEl(slot);
    if (!el && slot.closest("[hidden]")) {
      unseated++;
      if (rects.has(slot.closest(".kept-sidebar")?.dataset.sideOf)) aheadComplete = false;
      seats.push({
        id,
        layer: Number(slot.dataset.nativeLayer),
        raise: seatRaise(slot),
        title: slot.dataset.nativeTitle,
        plugin: slot.dataset.nativePlugin,
        dim: slot.dataset.nativeDim === "true",
        bands: null,
        grid: layoutGrid,
        visible: false,
        surface: slotSurface(slot),
        frame: planeFrame(slot.getBoundingClientRect(), plane.getBoundingClientRect()),
      });
      continue;
    }
    const card = el && rects.get(el.dataset.cardId);
    if (card && slot.parentElement !== el) {
      // A section surface has no seat of its card. Its offsets from the card are measured at the size of the card in this layout,
      // because the body of a section moves with that size (the tab row of a tabs sidebar takes a second row in a narrow card), so
      // the drawn commit of the layout is the same request and the layout prepares once. The prediction holds only card surfaces.
      aheadComplete = false;
      const [box, body] = sizedCard(el, card, () => [el.getBoundingClientRect(), slot.getBoundingClientRect()]);
      const width = box.width - body.width;
      const height = box.height - body.height;
      // Offsets that do not fit the target card have no seat, so the surface is hidden like a card surface without a seat.
      const fits = card.w >= width && card.h >= height;
      // A hidden section has no box and no offsets from the card, so its drawn commit measures the same frame in any layout.
      const boxless = body.width === 0 && body.height === 0;
      seats.push({
        id,
        layer: Number(slot.dataset.nativeLayer),
        raise: seatRaise(slot),
        title: slot.dataset.nativeTitle,
        plugin: slot.dataset.nativePlugin,
        dim: slot.dataset.nativeDim === "true",
        bands: null,
        visible: fits && effectiveVisible(slot),
        surface: slotSurface(slot),
        frame: boxless ? planeFrame(body, plane.getBoundingClientRect()) : fits ? {
          x: card.x + body.left - box.left,
          y: card.y + body.top - box.top,
          w: card.w - width,
          h: card.h - height,
        } : { x: 0, y: 0, w: 0, h: 0 },
      });
      continue;
    }
    const seat = el && seated.get(el.dataset.cardId);
    const inset = seat ? seat.inset : null;
    if (seat && inset !== null && (!inset || ["left", "top", "width", "height"].some(
      key => !Number.isFinite(inset[key]) || inset[key] < 0))) {
      throw new Error(`invalid target surface inset ${id}`);
    }
    const measurable = Boolean(card && seat?.id === id && inset
      && card.w >= inset.width && card.h >= inset.height);
    if (!measurable) aheadComplete = false;
    seats.push({
      id,
      layer: Number(slot.dataset.nativeLayer),
      raise: seatRaise(slot),
      title: slot.dataset.nativeTitle,
      plugin: slot.dataset.nativePlugin,
      dim: seat?.dim === true,
      // default: a surface without a seat has no predicted bands (null).
      bands: seat?.bands ?? null,
      // The device pixel scale that the layout of the prediction was made on (verify V7c).
      // default: a surface without a seat is not measurable, so the record of this preparation is no prediction and has no grid.
      grid: seat?.grid ?? null,
      // The preparation is applied inside the layer transaction of the window and does not appear on screen before
      // the commit. A surface whose position was measured stays visible at its new seat, so the surface that is
      // visible on screen receives input meanwhile. Only a surface whose seat cannot be measured is hidden.
      visible: measurable,
      surface: slotSurface(slot),
      frame: measurable ? {
        x: card.x + inset.left,
        y: card.y + inset.top,
        w: card.w - inset.width,
        h: card.h - inset.height,
      } : { x: 0, y: 0, w: 0, h: 0 },
    });
  }
  aheadComplete &&= seats.length - unseated - dialogs === seated.size && (unseated + dialogs === 0 || layoutGrid !== null);
  aheadSeq = ++seq;
  return deliver(aheadSeq, seats, titlebar, grabs.map(({ x, y, w, h }) => ({ x, y, w, h })));
}

/**
 * The only function that writes native state.
 *
 * `deliver` cancels earlier commits and the sequence only grows, so the snapshot that arrives here is always
 * the most recent one.
 */
function commit(mine, snapshot, final, titlebar, grabs) {
  // viewport is the size of the window that this layout was made at, which the host keeps with the layout transaction of the
  // preparation (docs/spec/native-surfaces.md#layout-transaction).
  const viewport = { width: window.innerWidth, height: window.innerHeight };
  const record = { seq: mine, settled: final, drawn: mine !== aheadSeq, titlebar, viewport, grabs, shapes: shapes(), surfaces: [], deferred: [] };
  // A drawn commit runs in the draw of a layout, which follows the acknowledgement of the presentation before it.
  if (record.drawn) writeAcknowledgedHoles();
  const kinds = app.kinds;
  for (const s of snapshot) {
    // Without a host, this module simulates the surface, so it decides the applied position here too.
    // With a host, the host answers with the seat it actually applied, and the answer replaces this value
    // below.
    const seat = { ...s.frame };
    const declared = {
      id: s.id, plugin: s.plugin, layer: s.layer, raise: s.raise, declared: s.frame, applied: seat,
      visible: s.visible, dim: s.dim,
      // default: a surface of a measured commit has no predicted bands (null).
      bands: s.bands ?? null,
      // default: a surface of a measured commit or a section surface has no predicted grid (null).
      grid: s.grid ?? null,
      // The plugin decides what a surface shows. If the host branched by kind, the host would have to change
      // every time a plugin is added.
      surface: s.surface,
    };
    // No simulation element is created for a surface that the host draws natively. If both were created, the
    // DOM copy would remain below the native view.
    if (kinds.includes(s.plugin)) {
      record.surfaces.push(declared);
      continue;
    }
    const el = surfaceEl(s.id);
    el.style.left = `${seat.x}px`; el.style.top = `${seat.y}px`;
    el.style.width = `${seat.w}px`; el.style.height = `${seat.h}px`;
    el.style.zIndex = String(50 + s.layer);
    el.dataset.hidden = String(!s.visible);
    el.dataset.dim = String(s.dim);
    // The label is updated only when its value changes. A commit occurs on every frame, but the title and layer
    // rarely change, so writing every time would recreate the content of the surface on every frame.
    const label = `<b>${s.title}</b><br>네이티브 표면 · ${s.plugin} · layer ${s.layer}`;
    if (el.dataset.label !== label) { setSurfaceLabel(el, label); el.dataset.label = label; }
    record.surfaces.push(declared);
  }
  for (const [id, el] of drawn) {
    if (!record.surfaces.some((x) => x.id === id)) {
      el.remove(); drawn.delete(id);
    }
  }
  latestRecord = record;
  // The ahead record exists only when the prediction was committed under that same number. A measured commit that
  // follows the prediction has its own number, so the prediction is not published.
  if (mine === aheadSeq && aheadComplete) aheadRecord = record;
  // This module does not decide what is sent to the host. The surfaces of this plane alone are not enough; the
  // surfaces of other spaces must stay alive too.
  //
  // A drawn record carries requested, which its host placement calls once it has sent the presentation request; the end of the
  // placement ends the wait too, so a placement that sends no presentation or fails holds no layout (presentationRequested).
  const request = record.drawn ? Promise.withResolvers() : null;
  if (request) {
    record.requested = request.resolve;
    drawnRequest = request.promise;
  }
  // Returns the value of the listener as it is. The code that committed before rendering waits for this value.
  // default: a commit before a listener is registered has nowhere to report to.
  const answered = listener?.(record);
  if (request) Promise.resolve(answered).then(request.resolve, request.resolve);
  if (answered && typeof answered.then === "function") {
    // A preparation reply is not a confirmation of display. Its holes are written into the clip only when a commit
    // drew the placement of this request. When the drawing commit equals this request and nothing was sent, that
    // commit leaves the drawnSeq.
    const entry = { rects: null, drawnSeq: record.drawn ? record.seq : 0 };
    sentPlacement = entry;
    return answered.then((answer) => {
      const placed = placementAnswer(record, answer);
      seat(record, placed);
      // The DOM at callback time may already have drawn the next placement, so the coordinates are kept here.
      const origin = plane.getBoundingClientRect();
      entry.rects = record.surfaces.filter((surface) =>
        surface.visible && app.kinds.includes(surface.plugin)).map(({ applied }) => ({
          x: origin.left + applied.x, y: origin.top + applied.y, w: applied.w, h: applied.h,
        }));
      if (entry.drawnSeq) acknowledgeHoles(entry.drawnSeq, entry.rects);
      return placed;
    });
  }
  if (answered !== null && answered !== undefined) {
    const placed = placementAnswer(record, answered);
    seat(record, placed);
    return placed;
  }
  // When the drawing commit equals the request sent just before and nothing was sent, the screen shows the
  // placement of that request. Its holes are written, or, if the answer has not arrived yet, when it arrives.
  if (native && record.drawn && !answered && sentPlacement) {
    sentPlacement.drawnSeq = record.seq;
    if (sentPlacement.rects) acknowledgeHoles(record.seq, sentPlacement.rects);
  }
  // Without a host, the seat this module placed is the actual seat. With a host but no answer, the request equals
  // the previous one and was not sent, so the seat last answered stays valid. Storing this record then would
  // record the simulated seat as the actual seat.
  if (!native) seatedRecord = record;
  return answered;
}

/**
 * Puts the actual position that the host answered into the record.
 *
 * The declared rectangle and the actual seat differ, because the host aligns to display pixels. The verifier
 * must be able to measure that difference, so the answer is recorded as it is, with the scale whose device pixels the host
 * fitted it to. A surface that no host seats lies where the page put it, on the grid of the page.
 */
function seat(record, placed) {
  const at = new Map(placed.map((p) => [p.id, p]));
  for (const s of record.surfaces) {
    const now = at.get(s.id);
    if (native && app.kinds.includes(s.plugin)) {
      if (!now) throw new Error(`missing native placement ${s.id}`);
      if (typeof now.visible !== "boolean") throw new Error(`invalid native placement visibility ${s.id}`);
      if (![now.x, now.y, now.w, now.h].every(Number.isFinite) || now.w < 0 || now.h < 0)
        throw new Error(`invalid native placement geometry ${s.id}`);
      s.visible = now.visible;
      s.scale = now.scale;
    } else {
      s.scale = gridScale();
    }
    if (now) s.applied = { x: now.x, y: now.y, w: now.w, h: now.h };
  }
  if (!seatedRecord || record.seq >= seatedRecord.seq) seatedRecord = record;
}

/**
 * Hides the surface and shows a `.standin` at the same position.
 *
 * A native surface is an OS view, so the DOM cannot draw over it. While the DOM draws over a surface,
 * capture-hidden hides the surface and a `.standin` is shown instead; surface updates are suspended meanwhile
 * and restored at the end.
 *
 * The `.standin` is displayed identically to the surface. The screen must not change while the surface is hidden.
 *
 * When `over` is given, only the surfaces that overlap that area are hidden. The drop region targets the whole
 * plane, but the picker layer is small, so hiding everything would suspend updates of non-overlapping surfaces too.
 */
export function standIn(on, over) {
  const area = over ? plane.getBoundingClientRect() : null;
  const kinds = app.kinds;
  for (const slot of slots()) {
    // A native surface shows a running page or program. Hiding it to draw the DOM would turn what the user was
    // watching into a still image, so it is not hidden.
    if (kinds.includes(slot.dataset.nativePlugin)) {
      delete slot.dataset.nativeCaptureHidden;
      continue;
    }
    let hide = on;
    if (hide && over) {
      const r = slot.getBoundingClientRect();
      hide = over.x < r.right - area.left && over.x + over.w > r.left - area.left
          && over.y < r.bottom - area.top && over.y + over.h > r.top - area.top;
    }
    if (hide) slot.dataset.nativeCaptureHidden = "true";
    else delete slot.dataset.nativeCaptureHidden;
    emptySlot(slot);
    if (!hide) continue;

    // Clones what the surface last showed. Rebuilding from the model would show the current model, not the one at
    // the time of hiding, and the two differ when the model changed after the last commit.
    const id = slot.dataset.nativeSurfaceId;
    const shown = drawn.get(id);
    if (!shown) continue;
    const el = cardBodyStandInElement(document, { html: shown.innerHTML });
    // Placed at the position where the surface was. At the declared position it would be off by the applied error.
    const rec = latestRecord?.surfaces.find((x) => x.id === id);
    if (rec) el.style.transform =
      `translate(${rec.applied.x - rec.declared.x}px,${rec.applied.y - rec.declared.y}px)`;
    slot.appendChild(el);
  }
  publish();
}
