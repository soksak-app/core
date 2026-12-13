// Requests native surfaces and modal views from the application.
//
// Plugin modules mount into the application DOM. A page declares the frame of a logical surface, and the host places
// the native document and image regions on that surface.
// A modal document is shown in a separate native web view inside the main window.
//
// This file is not duplicated per application. The only difference between applications is the transport, which the
// runtime module (@soksak/runtime) handles.
import { errorText } from "./error-text.js";
import { menuFrame } from "./menu-view.js";
import { emitEvent, reportRecord } from "./page-log.js";
import { trace } from "./performance.js";
import { host as bridge } from "@soksak/runtime";
import { surfacePlugins } from "./registry.js";
import { createClipboardBridge, createExpose, createLinkBridge, orderedSidecar } from "@soksak/plugin-api";
import { gatedExposureReply, registerSurfacePort, registry } from "./exposure.js";
import { logGate } from "./log-gate.js";
import { errorToasts } from "./shown-errors.js";
import { pageIdentity } from "./page-identity.js";
import { surfaceSyncRequestDifference, surfaceSyncRequestWithDeclarationTable } from "./surface-sync-request.js";
import { programsOfSurface } from "./program-runs.js";
import { createTopLayer, elementAt, partDrawings, topLayerParts, topLayerRequest } from "./top-layer.js";
// The readers of the dialog of the window, which the dialog module gives at its load (useDialogs). The dialog module reads the modules
// of the surfaces, which read this module, so this module imports none of it; without the dialog module no dialog is open.
let dialogs = { surface: () => null, state: () => null, refusal: () => null };
const dialogSurface = () => dialogs.surface();
const dialogState = () => dialogs.state();
const dialogRefusal = () => dialogs.refusal();

/** Gives this module the readers {surface, state, refusal} of the dialog of the window (dialogs.js). */
export function useDialogs(readers) {
  dialogs = readers;
}

/**
 * Returns the computed CSS color as [r, g, b, a]. The alpha is 1 when the color has none.
 *
 * The browser serializes the result of color-mix as color(srgb r g b / a), whose channels range over 0..1. The
 * channels of the rgb() notation range over 0..255, so this function scales them to match. The host receives colors
 * as 0..255.
 */
function rgba(css) {
  const text = String(css).trim();
  const n = text.match(/[\d.]+/g)?.map(Number);
  if (!n || n.length < 3) throw new Error(`the CSS color ${JSON.stringify(text)} has no red, green, and blue channels`);
  const unit = text.startsWith("color(") ? 255 : 1;
  return [n[0] * unit, n[1] * unit, n[2] * unit, n[3] === undefined ? 1 : n[3]];
}

/**
 * Returns the opaque color that results from compositing colour over ground.
 *
 * Some colors of the page are translucent and are composited over the plane inside the page. A native modal is
 * composited over the surfaces below it, so a translucent border would vanish over a white page.
 */
function over(colour, ground) {
  const [r, g, b, a] = rgba(colour);
  const [br, bg, bb] = rgba(ground);
  const mix = (c, d) => Math.round(c * a + d * (1 - a));
  return `rgb(${mix(r, br)}, ${mix(g, bg)}, ${mix(b, bb)})`;
}

/** The position of the plane in the page. */
function planeOrigin() {
  const plane = document.getElementById("plane").getBoundingClientRect();
  return { left: plane.left, top: plane.top };
}

/** Converts a rectangle relative to the plane into one relative to the page, from the plane origin of this moment unless origin is given. */
function toPage(rect, origin = planeOrigin()) {
  return { x: origin.left + rect.x, y: origin.top + rect.y, w: rect.w, h: rect.h };
}

/**
 * Converts a rectangle relative to the page back into one relative to the plane. The application answers in page coordinates the placement
 * of a request, so the answer is converted with the plane origin of that request: the plane can move in the page before the answer arrives.
 */
function toPlane(rect, origin) {
  return { x: rect.x - origin.left, y: rect.y - origin.top, w: rect.w, h: rect.h };
}

/**
 * The values that modal rendering needs. show and update send the same shape.
 *
 * The style sheets read the rules that the document actually holds. Collecting only `<style>` elements would miss
 * sheets attached by link, and the modal would receive markup without rules.
 */
function drawing(el) {
  const style = getComputedStyle(el);
  return {
    mode: el.dataset.nativeModal,
    card: cardFrame(el),
    // default: a modal without a label has an empty string as its title.
    title: el.getAttribute("aria-label") || "",
    className: el.className,
    html: el.innerHTML,
    // The native paint clip of the main document is the inline style of its background element, so the style sheets carry no clip into the dialog document (docs/spec/native-modals.md).
    css: [...document.styleSheets]
      .filter((sheet) => !document.adoptedStyleSheets.includes(sheet))
      .map((sheet) => [...sheet.cssRules].map((rule) => rule.cssText).join("\n"))
      .join("\n"),
    border: over(style.borderTopColor, style.backgroundColor),
  };
}

/* The place of the card in the native view of the open menu (menuFrame), which stays until the menu moves. */
let menuCard = null;

function cardFrame(el) {
  if (el.dataset.nativeModal !== "dialog") return menuCard;
  const r = el.getBoundingClientRect();
  return { x: r.left, y: r.top, w: r.width, h: r.height };
}

/** The frame of the native view of el, whose card stands at rect. The view of a menu also holds the shadow of its card, and cardFrame names the place of the card in it. */
function overlayFrame(el, rect) {
  if (el.dataset.nativeModal === "dialog") return { x: 0, y: 0, w: innerWidth, h: innerHeight };
  const { innerWidth: width, innerHeight: height } = el.ownerDocument.defaultView;
  const frame = menuFrame(toPage(rect), getComputedStyle(el).boxShadow, { width, height });
  menuCard = frame.card;
  return frame.rect;
}

/**
 * Keeps native input that passed through an application DOM modal from reaching the native surfaces. While a dialog surface is open
 * this document takes no point of the window, so every point of the content is a point of the dialog (docs/spec/plugins.md#dialogs).
 */
function windowOverlays() {
  if (dialogSurface() !== null) return [];
  if (!shown) return [];
  const el = document.getElementById(shown);
  if (!el || el.hidden) return [];
  if (el.dataset.nativeModal === "dialog") {
    return [{ x: 0, y: 0, w: innerWidth, h: innerHeight, cut: false }];
  }
  const rect = el.getBoundingClientRect();
  return [{ x: rect.left, y: rect.top, w: rect.width, h: rect.height, cut: false }];
}

/**
 * The error toasts and the open notice center panel of this document as window overlays that the host cuts out of the container of the
 * surface hosts, so each is drawn above the native surfaces and takes the pointer (docs/spec/native-surfaces.md#surface-host-container).
 * A shown modal or dialog surface holds the toasts in its own document or decides the pointer of the window, so no cut is sent while one
 * is open.
 */
// Whether the element is in an error toast of the main document.
function inErrorToast(element) {
  const holder = document.getElementById("toasts");
  return holder !== null && holder.parentElement === document.body && holder.contains(element);
}

export function toastCuts() {
  if (shown) return [];
  const holder = document.getElementById("toasts");
  const toasts = holder && holder.parentElement === document.body ? [...holder.querySelectorAll(":scope > .toast")] : [];
  // The open notice center panel, the popover or the drawer, is an overlay of the window too (docs/spec/native-modals.md#toast-overlay).
  const panels = [...document.body.querySelectorAll(":scope > section.notice-center")];
  return [...toasts, ...panels]
    .map((node) => node.getBoundingClientRect())
    .filter((rect) => rect.width > 0 && rect.height > 0)
    .map((rect) => ({ x: rect.left, y: rect.top, w: rect.width, h: rect.height, cut: true }));
}

/**
 * The top layer of the page hosts (docs/spec/native-surfaces.md#top-layer): the host states with top-layer-ready that it draws the
 * layer, the layer document reports each drawn revision with top-layer-drawn, which lays the window out again so the drawn parts
 * become items, and relays a click in a copy with top-layer-pick, which clicks the same element of the real part.
 */
let topLayerReady = false;
const pageTopLayer = createTopLayer((argument) => tellInTurn("topLayerDraw", argument));
let topLayerDrawn = () => {};

/** Registers the function that lays the window out again when the layer document drew a revision. */
export function onTopLayerDrawn(fn) {
  topLayerDrawn = fn;
}

// The style sheets text of the copies, read as a modal reads it (drawing()).
const topLayerCss = () => [...document.styleSheets]
  .filter((sheet) => !document.adoptedStyleSheets.includes(sheet))
  .map((sheet) => [...sheet.cssRules].map((rule) => rule.cssText).join("\n"))
  .join("\n");

/** The {items, cuts} of the toasts and the notice center for the placement being built. */
function topLayerOfPlacement() {
  return topLayerRequest({
    ready: topLayerReady,
    held: Boolean(shown),
    drawings: partDrawings(topLayerParts(document)),
    layer: pageTopLayer,
    css: topLayerCss,
    // The viewport is the window of the document whose parts the request draws.
    viewport: { w: document.defaultView.innerWidth, h: document.defaultView.innerHeight },
  });
}

/**
 * Whether the application runs this page.
 *
 * This value decides who draws surfaces, modals and shapes. When the application draws them they are native views;
 * otherwise this document imitates them with DOM. The way of drawing really differs, so the branch itself remains,
 * and this value is the single place where it branches.
 */
export const native = Boolean(bridge);

// The reduced motion of the page: the override of the application when one is set by a diagnostic build, else the platform value.
export function reduceMotionValue(override, platformReduces) {
  // default: a null override is the platform value, per the reduced motion override of docs/spec/endpoint.md: "`null` restores the platform value".
  return override ?? platformReduces;
}

// Sets the reduced motion attribute of root to the effective value, which app.css reads.
export function applyReduceMotion(root, override, platformReduces) {
  root.dataset.reduceMotion = String(reduceMotionValue(override, platformReduces));
}

// The override of a motion answer or event: a boolean, or null for the platform value. Any other value is refused, so that a
// malformed answer never reads as the platform value.
function motionOverrideOf(value) {
  const reduce = value?.reduce;
  if (reduce !== null && typeof reduce !== "boolean") throw new TypeError("motion carries no boolean or null reduce");
  return reduce;
}

// Follows the override of the application: the motion call reads it at start and the motion event carries each later change. The
// platform value is followed through the media query. A failed call is reported to the application log.
export function watchReduceMotion(root = document.documentElement, motionHost = bridge) {
  const query = window.matchMedia("(prefers-reduced-motion: reduce)");
  let override = null;
  const apply = () => applyReduceMotion(root, override, query.matches);
  query.addEventListener("change", apply);
  if (motionHost) {
    motionHost.on("motion", (value) => {
      override = motionOverrideOf(value);
      apply();
    });
    motionHost.call("motion").then((value) => {
      override = motionOverrideOf(value);
      apply();
    }, (error) => report(`motion: ${error}`));
  }
  apply();
}

// The reload request of the host, which names its cause. The page is read again after every call it sent has received its reply
// (docs/spec/native-host.md#page-reload).
if (bridge) bridge.on("page-reload", (event) => reloadPage(pageReloadCause(event)));

/** The cause that the page-reload event of the host names; an event without a cause is refused. */
export function pageReloadCause(event) {
  const cause = event?.cause;
  if (typeof cause !== "string" || cause === "") throw new Error(`the page-reload event names no cause: ${JSON.stringify(event)}`);
  return cause;
}

/*
 * One ordered port per sidecar name. The host can process send calls concurrently, so the next send must be called
 * only after the previous one has finished; then the sidecar receives the messages in the order they were sent. All
 * surfaces that use the same sidecar share this order.
 */
const orderedSidecars = new Map();
function orderedSidecarPort(name) {
  if (!orderedSidecars.has(name)) {
    let failureOwner;
    orderedSidecars.set(name, orderedSidecar({
      send: (surface, request, cids) => {
        // orderedSidecar finishes its failure callback before starting the next
        // transport, so this owner belongs to this exact serialized operation.
        failureOwner = request.kind;
        return listenSidecarFailures().then(() => {
          // A request that waits for its reply carries answer true (docs/spec/persistent-services.md#owned-session-messages).
          const answer = request.answer ? { answer: true } : {};
          if (request.kind === "window") return bridge.call("sidecarSend", { sidecar: name, surface, body: request.body, cids, ...answer });
          if (request.kind === "view") return bridge.call("viewSidecarSend", {
            source: request.source, generation: request.generation, sidecar: name, surface, body: request.body, cids, ...answer,
            ...(request.grant === undefined ? {} : { grant: request.grant }),
          });
          throw new TypeError("ordered sidecar request has no declared owner");
        });
      },
    }, (error) => {
      // View calls return this rejection to their original source owner, which
      // records a real failure or expected retirement cancellation. Do not also
      // mislabel a retired view as a window/background application error.
      if (failureOwner === "view") return;
      // default: the thrown value may not be an Error, so without message the value itself is written.
      report(`sidecar ${name}: send failed: ${error?.message ?? error}`);
    }));
  }
  return orderedSidecars.get(name);
}

/** Private native-view bridge. Authority comes from the validated host view-call
 * envelope, never public plugin parameters or a later current-source lookup. */
export function sendViewSidecar(request) {
  if (!request || typeof request !== "object" || Array.isArray(request)
    || Object.keys(request).some(key => !["source","generation","sidecar","surface","body","cids","answer","grant"].includes(key)))
    throw new TypeError("view sidecar authority has undeclared fields");
  const { source, generation, sidecar, surface, body, cids = [], answer = false, grant } = request;
  if (typeof source !== "string" || !source || surface !== source)
    throw new TypeError("view sidecar source authority must equal its session surface");
  if (!Number.isSafeInteger(generation) || generation < 1)
    throw new TypeError("view sidecar generation authority must be a positive safe integer");
  if (typeof sidecar !== "string" || !sidecar || !Array.isArray(cids) || cids.some(cid => typeof cid !== "string"))
    throw new TypeError("view sidecar authority requires a sidecar and correlation identifiers");
  if (typeof answer !== "boolean") throw new TypeError("view sidecar answer must be a boolean");
  // A grant names the folder setting of the request (docs/spec/sidecars.md#folder-grant); absent is a project request.
  if (grant !== undefined && (typeof grant !== "string" || grant === "")) throw new TypeError("view sidecar grant must be a non-empty setting key");
  // Capture immutable primitive authority before entering the shared queue.
  return orderedSidecarPort(sidecar).send(surface, { kind: "view", source, generation, body, answer, grant }, [...cids]);
}

/*
 * Sidecar failure handlers. The key is the sidecar name and the surface. One sidecar-failure listener per document
 * calls the handler, and a failure without a handler is reported as a page error (docs/spec/sidecars.md#page-interface).
 */
const failureHandlers = new Map();
const failureKey = (name, surface) => JSON.stringify([name, surface]);
let failureListener = null;
function listenSidecarFailures() {
  // default: the first request or subscription of a document installs the listener, and later ones wait for the same installation.
  failureListener ??= Promise.resolve(bridge.on("sidecar-failure", (failure) => {
    // default: a surface without a registered handler has nowhere to receive the failure, so the failure is reported as a page error.
    const handlers = [...(failureHandlers.get(failureKey(failure.sidecar, failure.surface)) ?? [])];
    if (handlers.length === 0) {
      dispatchEvent(new ErrorEvent("error", {
        message: `sidecar ${failure.sidecar} failed for surface ${failure.surface}: ${failure.reason}`,
      }));
      return;
    }
    for (const handler of handlers) handler(failure.reason);
  }));
  return failureListener;
}

/*
 * The listeners of this document for each pair of a sidecar and a session id. The host sends sidecar-message only for the pairs that
 * the main page listens to (docs/spec/native-surfaces.md#view-surfaces), so the first listener of a pair registers the page with
 * sidecarListen and the last one removes it. The calls run one after another, so a removal and a later registration of the same pair
 * reach the host in that order.
 */
const sidecarListens = new Map();
let sidecarListenOrder = Promise.resolve();
const applySidecarListen = (sidecar, id, on) => {
  const applied = sidecarListenOrder.then(() => bridge.call("sidecarListen", { sidecar, id, on }));
  // A refused call rejects its caller, which reports it; the order waits for the call to settle and continues with the next call.
  sidecarListenOrder = Promise.allSettled([applied]);
  return applied;
};
/** Calls fn(body, cids) for each message of the session id of the sidecar name; cids are the identifiers of the requests that it answers. The returned promise of the off function resolves after the host applied the registration. */
function onSidecarMessage(name, id, fn) {
  const key = JSON.stringify([name, id]);
  let entry = sidecarListens.get(key);
  if (!entry) sidecarListens.set(key, entry = { count: 0, applied: null });
  entry.count += 1;
  if (entry.count === 1) entry.applied = applySidecarListen(name, id, true);
  const registered = Promise.resolve(bridge.on("sidecar-message", (event) => {
    // default: the host leaves out cids when the line of the message names none (docs/spec/sidecars.md), so fn receives no identifiers.
    if (event?.sidecar === name && event?.surface === id) fn(event.body, event.cids ?? []);
  }));
  const listening = entry;
  return Promise.all([registered, listening.applied]).then(([off]) => () => {
    off();
    listening.count -= 1;
    if (listening.count > 0) return;
    sidecarListens.delete(key);
    applySidecarListen(name, id, false).catch((error) => {
      // default: the thrown value may not be an Error, so when it has no message the value itself is written as it is.
      report(`sidecar ${name}: listen end failed: ${error?.message ?? error}`);
    });
  });
}

/** Receives the failures of the surface surface of the sidecar name through fn(reason). The returned unsubscribe function completes after registration. */
function onSidecarFailure(name, surface, fn) {
  if (typeof fn !== "function") return Promise.reject(new TypeError("sidecar onFailure requires a listener"));
  const key = failureKey(name, surface);
  let handlers = failureHandlers.get(key);
  if (!handlers) failureHandlers.set(key, handlers = new Set());
  handlers.add(fn);
  return listenSidecarFailures().then(() => () => {
    handlers.delete(fn);
    if (handlers.size === 0 && failureHandlers.get(key) === handlers) failureHandlers.delete(key);
  });
}

/**
 * Sends a declared background session command without creating a native surface.
 * The tab id stays the sidecar surface key so that a surface shown later reattaches to the same persistent
 * actor.
 */
export function windowSidecar(name) {
  if (!bridge) return null;
  return {
    // cids are the correlation identifiers of the inputs that the request continues (docs/spec/sidecars.md#messages).
    send: (surface, body, cids) => orderedSidecarPort(name).send(surface, { kind: "window", body, answer: false }, cids),
    // ask resolves with the reply of the service that names the surface and the cids, which must not be empty.
    ask: (surface, body, cids) => orderedSidecarPort(name).send(surface, { kind: "window", body, answer: true }, cids),
    on: (surface, listener) => onSidecarMessage(name, surface, listener),
    onFailure: (surface, listener) => onSidecarFailure(name, surface, listener),
  };
}

/**
 * Makes the persistent sidecar service close the sessions of this application that are not in surfaces, and returns {closed}.
 * A page without a host has no sidecar sessions, so the function returns null.
 */
export function retainSidecarSessions(surfaces) {
  if (!bridge) return Promise.resolve(null);
  return bridge.call("sidecarsRetain", { surfaces });
}

/**
 * Reads the owned sessions that the persistent sidecar holds for this application, and resolves with {sessions: [{session, surface,
 * root, creation, cols, rows}]} (docs/spec/persistent-services.md#owned-session-messages). A page without a host has no sidecar sessions,
 * so the function returns null.
 */
export function sidecarSessions(sidecar) {
  if (!bridge) return Promise.resolve(null);
  return bridge.call("sidecarSessions", { sidecar });
}

/* Surface modules mount into this document, so every native operation is limited to an explicit surface scope
   before it crosses the host boundary. */
export function surfaceContextRuntime(surface, declarations = {}) {
  const { surfaceId } = surface;
  if (typeof surfaceId !== "string" || !surfaceId) throw new TypeError("surface runtime requires surface.surfaceId");
  // default: a call without parameters omits the payload.
  const call = (name, payload) => bridge.call(name, { ...(payload ?? {}), surface: surfaceId });
  const invoke = (name, payload) => {
    if (name === "report") return reportRecord("error", payload);
    // A view answers a forwarded exposure request through this call, so its reply passes the gate of the surface replies.
    if (name === "exposureReply") return gatedExposureReply(surfaceId, () => call(name, payload));
    return call(name, payload);
  };
  const listeners = new Map();
  const on = (name, fn) => {
    let set = listeners.get(name);
    if (!set) listeners.set(name, set = new Set());
    set.add(fn);
    const registered = bridge.on(name, (event) => {
      if (event?.surface === surfaceId) fn(event);
    });
    return Promise.resolve(registered).then((off) => () => {
      set.delete(fn);
      off();
    });
  };
  const theme = (fn) => {
    if (typeof fn !== "function") throw new TypeError("surface theme requires a listener");
    const initial = bridge.call("theme").then(fn);
    const registration = bridge.on("theme", fn);
    return {
      ready: initial,
      dispose: Promise.resolve(registration),
    };
  };
  let removeExposurePort = null;
  // A view relays its status and element registrations to the registry without a request callback of this port, so the end of the
  // port removes the registrations of the surface whether or not a callback was added. It removes them once: a later mount of the
  // same surface owns the registrations made after it (docs/spec/exposure.md).
  let unregistered = false;
  // The caller of the commands that this surface runs: a press on a bound element of the surface and a call of its context
  // (docs/spec/exposure.md#the-caller-of-a-command).
  const caller = Object.freeze({ kind: "surface", surface: surfaceId });
  const port = {
    caller,
    register: (kind, name) => registry.registered({ surface: surfaceId, kind, name }),
    // A surface module in this document gives each value of a watched status to the registry (docs/spec/exposure.md#relay).
    changed: (name, value, version) => registry.changed({ surface: surfaceId, name, value, version }),
    onRequest: (fn) => {
      removeExposurePort = registerSurfacePort(surfaceId, fn);
      return removeExposurePort;
    },
    reply: (id, payload) => {
      const send = () => bridge.call("exposureReply", { id, ...payload, surface: surfaceId });
      return gatedExposureReply(surfaceId, send);
    },
    report: (message) => reportRecord("error", message),
    unregister: () => {
      if (unregistered) return;
      unregistered = true;
      if (removeExposurePort !== null) removeExposurePort();
      removeExposurePort = null;
      registry.unregisterSurface(surfaceId);
    },
  };
  return {
    native: {
      call: invoke,
      on,
    },
    theme,
    call(name, payload, cids) {
      if (name.includes(".")) {
        // default: a command without parameters omits the payload. cids are the correlation identifiers of the cause of the command, and
        // the request carries them only when there are some.
        const params = { name, params: payload ?? {}, surface: surfaceId, caller, ...(cids === undefined ? {} : { cids }) };
        return registry.handle({ method: "command.run", params })
          .then((reply) => reply.error ? Promise.reject(new Error(reply.error.message)) : reply.result);
      }
      // A call that names no command carries no identifiers, so identifiers given to it are refused rather than dropped.
      if (cids !== undefined) throw new TypeError(`surface call ${name} takes no cids: only a command carries them`);
      return invoke(name, payload);
    },
    sidecar(name) {
      // default: sidecars is an optional field of plugin.json, and without it the plugin has no sidecars (docs/spec/plugins.md).
      const declared = surface.sidecars ?? [];
      if (name !== undefined) throw new Error("surface runtime sidecar() takes no argument; it uses the declared sidecar");
      if (declared.length !== 1) throw new Error(`surface runtime requires exactly one declared sidecar, got ${declared.length}`);
      const sidecarName = declared[0];
      const ordered = orderedSidecarPort(sidecarName);
      return {
        send: (id, body, cids) => id === surfaceId
          ? ordered.send(surfaceId, { kind: "window", body }, cids)
          : Promise.reject(new Error(`surface ${surfaceId} cannot send to sidecar surface ${id}`)),
        on: (id, fn) => id === surfaceId
          ? onSidecarMessage(sidecarName, surfaceId, fn)
          : Promise.reject(new Error(`surface ${surfaceId} cannot observe sidecar surface ${id}`)),
        onFailure: (id, fn) => id === surfaceId
          ? onSidecarFailure(sidecarName, surfaceId, fn)
          : Promise.reject(new Error(`surface ${surfaceId} cannot observe sidecar surface ${id}`)),
      };
    },
    exposure: createExpose(port, async () => {
      const core = registry.surfaceDeclarations();
      return {
        // default: a kind that the declaration file lacks (status, commands, element) means the plugin adds no entries of that kind.
        status: [...core.status, ...(declarations.status ?? [])],
        // default: a kind that the declaration file lacks means the plugin adds no entries of that kind.
        commands: [...core.commands, ...(declarations.commands ?? [])],
        // default: a kind that the declaration file lacks means the plugin adds no entries of that kind.
        element: [...core.element, ...(declarations.element ?? [])],
      };
    }),
    // The clipboard bridge payload follows the host contract, which is already typed. In particular,
    // writeText carries a string, not a surface-scoped object.
    clipboard: createClipboardBridge((name, payload) => bridge.call(name, payload), { allowPersist: true }),
    // The PNG calls of the view of the surface, whose binary store holds the PNG (docs/spec/plugin-processes.md#binary-path): readPNG puts
    // the PNG of the clipboard into the store and answers its id, and persistPNG persists the PNG of an id of the store.
    viewClipboard: {
      readPNG: () => call("clipboardReadViewPNG", { userInitiated: true }),
      persistPNG: (binary) => call("clipboardPersistViewPNG", { binary }),
    },
    // Opening a link notifies the call observer (watchCalls) like other host requests.
    links: createLinkBridge((name, payload) => tell(name, payload)),
  };
}

/* The function that receives calls and their replies. Only the diagnostic module of a diagnostic build installs it. */
let watcher = null;

/**
 * Notifies fn(name, payload, answered) of an application call. answered is the promise of the reply.
 * The report calls that fn sends are not notified.
 */
export function watchCalls(fn) {
  watcher = fn;
}

/** Sends one failure line to the application log. For a document without a host (the browser example), the log is the error level of the console. */
/**
 * Reloads this page after every sent call has its answer (docs/spec/native-host.md#page-reload). The record workbench.page.reload names
 * the operation that caused it, because the reload ends every view of the window (documents-reloaded) and the next page cannot tell why.
 * Only the page-reload event of the host runs it, because only the host ends the generation of the page.
 */
function reloadPage(cause) {
  recordPageReload(cause);
  return bridge.reload();
}

/** Writes workbench.page.reload with the operation that reloads this page; a reload without a named cause is refused. */
export function recordPageReload(cause) {
  if (typeof cause !== "string" || cause === "") throw new Error(`a page reload needs its cause, not ${JSON.stringify(cause)}`);
  emitEvent("info", "workbench.page.reload", { cause });
}

/**
 * Asks the host to reload this page for the operation cause that applies a plugin change; the host answers at once and sends the
 * event page-reload (docs/spec/native-host.md#page-reload).
 */
export const requestPageReload = (cause) => bridge.call("pageReload", { cause });
// The data file commands of a surface that a view names other than its own: a service names a tab file of a spec surface of its plugin, and
// the host keeps the tab files by the surface of the command, so the command carries that spec surface and not the service
// (docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface). The payload holds that surface; a scoped call would replace it.
const DATA_FILE_CALLS = new Set(["dataFileAppend", "dataFileRead", "dataFileRemove"]);
export function dataFileCall(name, payload) {
  if (!DATA_FILE_CALLS.has(name)) return Promise.reject(new Error(`host call ${name} is not a data file command`));
  if (typeof payload?.surface !== "string" || payload.surface === "") return Promise.reject(new TypeError(`host call ${name} names no surface`));
  return bridge.call(name, payload);
}
// The host calls of the secret settings (docs/spec/settings.md#secret-settings); the workbench page is the only view that the host serves them to.
export const secretCall = (name, argument) => bridge.call(name, argument);

/** Restarts the view of the tab surface through the host (core.tab.reload, docs/spec/native-surfaces.md#view-surfaces). */
export const reloadView = (surface) => {
  if (!native) throw new Error("the view of a tab restarts only in the application");
  return bridge.call("viewReload", { surface });
};

export const report = (line) => reportRecord("error", line);

/**
 * Sends one observation line to the application log. It is a record that is not a failure (a focus transition, a stored format conversion). A document
 * without a host (the browser example) writes it to the info level of the console. A failure is sent with report.
 */
export const log = (line) => reportRecord("info", line);

/* The application has no console. A failure caught here would not be recorded, so it is not caught.
   The unhandledrejection event of the document forwards it to the application log. */
const tell = (name, payload) => {
  const answered = bridge.call(name, payload);
  if (watcher) watcher(name, payload, answered);
  return answered;
};

/**
 * Sends after the previous call has finished.
 *
 * The calls of a modal must apply in the order they were sent. The call that creates the window is the slowest, and
 * depending on the application each call is processed on a different thread, so without waiting a later call
 * arrives first and tries to move a window that does not exist yet.
 */
let turn = Promise.resolve();
// A payload that is a function is read when the turn reaches the call, and a function that returns undefined sends nothing, so a call
// sends the state of its source at send time and never an older snapshot of it. Any other payload is sent as it is, and a call without an
// argument (windowControls) is sent with none.
let turnWaiting = false;
const tellInTurn = (name, payload) => {
  const send = () => {
    if (typeof payload !== "function") return tell(name, payload);
    const body = payload();
    return body === undefined ? undefined : tell(name, body);
  };
  // A call with no earlier ordered call unanswered is sent at once, in the same turn of the page, so that its position
  // among the direct calls of the page (the store reads) does not depend on the count of microtasks in between.
  let answered;
  if (!turnWaiting) {
    try { answered = Promise.resolve(send()); } catch (why) { answered = Promise.reject(why); }
  } else {
    answered = turn.then(send);
  }
  turnWaiting = true;
  // The next call is sent even when this one fails. Swallowing the failure here would leave no record anywhere, so
  // it is written to the application log.
  const last = answered.catch((why) => reportRecord("error", `host ${name} failed: ${why}`));
  turn = last;
  // The flag clears only when no later call has chained behind this one.
  last.then(() => { if (turn === last) turnWaiting = false; });
  return answered;
};

/**
 * Sends at once, ahead of the ordered calls that wait, and the ordered calls sent after it wait for its answer too. The decided
 * keyboard call answers the release in its dispatch and waits for no earlier call (docs/spec/native-surfaces.md#keyboard-of-a-surface).
 */
const tellAhead = (name, payload) => {
  const answered = tell(name, payload);
  const before = turn;
  const ended = Promise.resolve(answered).catch((why) => reportRecord("error", `host ${name} failed: ${why}`));
  turn = Promise.all([before, ended]);
  return answered;
};

/**
 * Ends when the host answered every ordered call sent so far, also a call that failed, whose failure tellInTurn wrote to the
 * application log. A core command answers after it, so the key wait of a modal that the command opened is open when the command
 * answers (docs/spec/native-modals.md#keyboard).
 */
export function orderedCallsAnswered() {
  return turn;
}

let last = "";
// The request of the preparation that the next drawn commit presents, kept only to name what a second request changes.
let lastRequest = null;
// The serialized start values that the host holds for each view surface of this page, by surface id. A refused request empties it.
let heldStarts = new Map();
let themeReply = null;
// The values of the latest theme and whether the host refused them: a refused theme is not held, so the next placement with a view sends
// it again before its layout (docs/spec/native-surfaces.md#view-surfaces).
let themeValues = null;
let themeRefused = false;

/** Sends the theme values with setTheme and keeps its reply as the latest one, which records whether the host refused it. */
function sendTheme(values) {
  const reply = tellInTurn("setTheme", values);
  themeValues = values;
  themeRefused = false;
  themeReply = reply;
  // The caller of the theme and the placement that waits for it read the refusal; this records it only.
  reply.catch(() => {
    if (themeReply === reply) themeRefused = true;
  });
  return reply;
}
// The view surfaces that the last placement deferred because they had not declared their composition.
const waitingDeclaration = new Set();
// Layout preparation and display form one transaction. The native compositor has only one active ticket per window, so the next
// preparation is sent only after the drawing notice and the presentation request of the layout before it: the host then holds that
// preparation until the presentation before it commits (docs/spec/native-surfaces.md#layout-transaction).
let layoutTurn = Promise.resolve();
const layoutTurnStart = layoutTurn;
let layoutFrame = layoutTurn;
let layoutResult = layoutTurn;
let surfacePlacementTurn = Promise.resolve();
let nextSurfaceSyncRequestId = 0;

/**
 * The ordering promise that is fulfilled when layout step step ends. It is fulfilled on failure too, so that a failed transaction does not block the next independent layout.
 * The caller receives that failure as the reply of the place that contains this step and reports it, so it is not written again here (docs/spec/hosts.md#application-log).
 */
const layoutStepEnd = (step) => step.then(() => undefined, () => undefined);

/* Records the settled presentation of ticket while the frame log gate stores it: sent is the page time at which the presentation request
   was handed to the runtime, posted the page time at which the drawing notice was posted (null before it), updated the page time at
   which the rendering update that posted the notice ended (null before it), and answered the time at which the request settled. */
function tracePresentation(ticket, { sent, posted, updated }, outcome) {
  if (!logGate.enabled("frame", "debug")) return;
  trace("surface.present", { ticket, outcome, sent, posted, updated, answered: performance.now() });
}

async function syncSurfaces(request, surfaceModules, declarationBytes) {
  // The times of the page clock at which the request was handed to the runtime and at which it settled, so a trace places the
  // transport and the host of each preparation against the layout trace (docs/spec/performance-trace.md).
  const sent = performance.now();
  const record = (outcome, ticket) => {
    if (!logGate.enabled("frame", "debug")) return;
    const answered = performance.now();
    const requestId = ++nextSurfaceSyncRequestId;
    const views = request.surfaces
      .filter(({ composition }) => composition?.kind === "view")
      // default: a surface can unmount before the sync reply; null records the absent current mount registration.
      .map(({ id }) => ({ surface: id, attempt: surfaceModules.mountedSurface(id)?.mountRegistration?.attempt ?? null }));
    const bytes = declarationBytes();
    trace("surface.sync", {
      page: pageIdentity, requestId, views, outcome, sent, answered, ...(ticket === undefined ? {} : { ticket }),
      declarationInlineBytes: bytes.declarationInlineBytes,
      declarationTableBytes: bytes.declarationTableBytes,
    });
  };
  try {
    const answer = await tell("syncSurfaces", request);
    record("accepted", answer.ticket);
    return answer;
  } catch (error) {
    record("rejected");
    throw error;
  }
}

/* Runs operation after the placement operations before it. operation receives release, which lets the next placement operation run
   before operation ends: a drawn placement releases its turn once its presentation request is sent, so the next preparation is sent
   while that presentation waits for its drawing (docs/spec/native-surfaces.md#placement-sequence). */
function orderedSurfacePlacement(operation) {
  const previous = surfacePlacementTurn;
  let release;
  surfacePlacementTurn = new Promise((resolve) => { release = resolve; });
  return previous.then(() => operation(release)).finally(release);
}
let layoutPresented = false;
/* The keyboard calls (surfaceFocus) that the host has not answered, by their surface: each entry ends when the host answered or
   refused the call. They go in the order of the other host calls, which no placement waits for, and a placement that leaves a
   surface out removes it, so that placement waits for the calls to that surface sent before it; the host would refuse a call that
   reaches it after the removal (docs/spec/native-surfaces.md#keyboard-of-a-surface). */
const keyboardCalls = new Map();
/** The end of every unanswered keyboard call to a surface that surfaces (the ids of a placement request) leaves out. */
function keyboardCallsLeftOut(surfaces) {
  const kept = new Set(surfaces.map(({ id }) => id));
  return Promise.all([...keyboardCalls].filter(([surface]) => !kept.has(surface)).flatMap(([, calls]) => [...calls]));
}
/* The ticket of a preparation whose draw a layout epoch change cancelled. Its transaction stays open, and the next preparation of the window
   extends it: that preparation places every surface again and commits both with its own presentation, because a commit of the undrawn
   preparation would show its native frames over the DOM of the earlier layout. A failed next preparation or a cancel without a handover
   cancels it (docs/spec/native-surfaces.md#placement-sequence). */
let handedTicket = null;
/* The window button area and title bar height ({controls, row}) of the most recent preparation whose display the host confirmed. It is committed state, and
   it is null before a display is confirmed (docs/spec/native-surfaces.md#title-bar-height). */
let presentedChrome = null;
const surfacePreparedListeners = new Set();
let lastPreparedSurfaces = [];

/** Registers the workbench lifecycle listener for prepared native surfaces. */
/** Receives the files dropped on the window {urls, x, y} (page coordinates). Without an application there are no dropped files. */
/** Asks through the save panel of the window where to save a new document of its project (docs/spec/plugins.md#pluginjson). */
export function filePlace(name) {
  return tell("filePlace", { name });
}

export function onFilesDropped(listener) {
  if (native) bridge.on("files-dropped", listener);
}

/** Receives each window-responder event `{owner, surface, document}` of the host (docs/spec/exposure.md#keyboard-focus). */
export function onWindowResponder(listener) {
  if (native) bridge.on("window-responder", listener);
}

/** Receives each image-detach-ended event `{surface, error}` of the host (docs/spec/sidecars.md). */
export function onImageDetachEnded(listener) {
  if (native) bridge.on("image-detach-ended", listener);
}

/**
 * The notification center of the operating system (docs/spec/plugins.md#tab-reports). It is null without an application.
 * onState receives {authorization, error}, onPosted receives the notification that the notification center accepted, and onActivated receives the
 * {surface} of the notification that was clicked.
 */
export const notificationCenter = native ? {
  post: (request) => tell("notify", request),
  remove: (request) => tell("notificationRemove", request),
  state: () => tell("notificationState"),
  onState: (listener) => bridge.on("notification-state", listener),
  onPosted: (listener) => bridge.on("notification-posted", listener),
  onActivated: (listener) => bridge.on("notification-activated", listener),
} : null;

/**
 * The host calls of the debug view (docs/spec/debug.md). Null without the application host, which has no logs folder.
 */
export const debug = native ? {
  files: () => tell("debugFiles"),
  record: (workbench) => tell("debugRecord", { workbench }),
  save: (request) => tell("debugSave", request),
  saveAll: () => tell("debugSaveAll"),
  saveText: (request) => tell("debugSaveText", request),
  read: (request) => tell("debugRead", request),
  query: (request) => tell("logQuery", request),
  follow: (following) => tell("debugFollow", { following }),
  onChanged: (listener) => bridge.on("debug-log-changed", listener),
  onSaveProgress: (listener) => bridge.on("debug-save-progress", listener),
  onSaveDone: (listener) => bridge.on("debug-save-done", listener),
} : null;

export function onSurfacePrepared(listener) {
  if (typeof listener !== "function") throw new TypeError("surface preparation listener must be a function");
  surfacePreparedListeners.add(listener);
  if (lastPreparedSurfaces.length) listener(lastPreparedSurfaces);
  return () => surfacePreparedListeners.delete(listener);
}

/** Validates the window button area and title bar height contained in the reply of a preparation. Check W compares this value with the first row. */
function checkChrome(chrome) {
  const area = chrome?.controls;
  if (!area || ![area.x, area.y, area.w, area.h, chrome.row].every(Number.isFinite) || chrome.row < 0) {
    throw new Error(`the surface preparation answered no window chrome: ${JSON.stringify(chrome)}`);
  }
}

function notifySurfacePrepared(placements) {
  lastPreparedSurfaces = placements;
  for (const listener of surfacePreparedListeners) listener(placements);
}

/**
 * The interface that handles the window itself. It is null without an application.
 *
 * The OS draws the frame of the window. This example does not recreate the corners, shadow, resizing or buttons. Only the title bar is
 * transparent and the content fills the whole window, so the buttons that the window draws are placed over the page. This interface handles
 * that area and the area for dragging.
 */
export const chrome = native ? {
  draggable: (el) => bridge.draggable(el),
  /** The area that the buttons drawn by the window occupy, and the title bar height. For a window that draws no buttons the width is 0. */
  controls: () => tellInTurn("windowControls"),
  /**
   * The {controls, row} of the most recent preparation whose display was confirmed. The preparation carries the title bar height and the host decides it in that transaction,
   * so this is the button area committed to the screen. It is null when no preparation has been confirmed.
   */
  presented: () => presentedChrome,
} : null;

/**
 * The document region reads of the memory saver (docs/spec/hosts.md#memory-pressure): the query {media, capture, form} and
 * the base64 interactionState of the region `document` of `surface`. Without an application there are no regions.
 */
export const documents = native ? {
  query: (surface, document) => bridge.call("documentQuery", { surface, document }),
  interactionState: (surface, document) => bridge.call("documentInteractionState", { surface, document }),
} : null;

/** The surface interface. Without an application it does nothing. */
export const surfaces = native ? {
    /* The plugin kinds that the application draws. Every plugin that has a tab surface or a section surface is drawn here, so the
       registry is that list. Writing names here would require editing this file whenever a plugin is added. */
    get kinds() {
      return surfacePlugins();
    },

    /** Sends one failure line to the application log. */
    report: (line) => reportRecord("error", line),

    /**
     * Gives the keyboard of the window to a surface, and to the workbench for null (docs/spec/native-surfaces.md#keyboard-of-a-surface).
     * A decided call answers a release and goes out at once; a call without decided follows the ordered calls.
     */
    focus(surface, decided = false) {
      const answered = decided ? tellAhead("surfaceFocus", { surface, decided: true }) : tellInTurn("surfaceFocus", { surface });
      if (surface !== null) {
        const ended = Promise.resolve(answered).then(() => undefined, () => undefined);
        // The first unanswered call to a surface starts its set; a later one joins it.
        let calls = keyboardCalls.get(surface);
        if (calls === undefined) {
          calls = new Set();
          keyboardCalls.set(surface, calls);
        }
        calls.add(ended);
        ended.then(() => {
          calls.delete(ended);
          if (calls.size === 0 && keyboardCalls.get(surface) === calls) keyboardCalls.delete(surface);
        });
      }
      return answered;
    },

    theme(values) {
      return sendTheme(values);
    },

    /** The language of the application menu. The host ignores a repeated send of the same language. */
    menuLanguage: (language) => tellInTurn("setMenuLanguage", language),

    place(record) {
      // The theme reply that the host had refused when the page asked for this placement; a theme that is refused while the placement
      // waits for it refuses that placement, and the next one sends it again.
      const refused = themeRefused ? themeReply : null;
      return orderedSurfacePlacement(async (release) => {
        const viewRecords = record.surfaces.filter(({ surface }) => surface?.composition?.kind === "view");
        const surfaceModules = viewRecords.length ? await import("./surface-modules.js") : null;
        const mountedSurface = surfaceModules?.mountedSurface;
        // The request and the conversion of its answer use one plane origin.
        const origin = planeOrigin();
        const surfaces = record.surfaces.map((s) => ({
          id: s.id,
          // The layer of the seat, which orders the surface host among the hosts of the window
          // (docs/spec/native-surfaces.md#surface-host-container).
          layer: s.layer,
          // The raise of a raised layer, which puts its host at the top of its layer; a surface that was never raised carries none
          // (docs/spec/native-surfaces.md#surface-host-container).
          ...(s.raise > 0 ? { raise: s.raise } : {}),
          dim: s.dim,
          plugin: s.surface.pluginId,
          composition: s.surface.composition,
          // The programs that the plugin of a view declares, which the host checks each run against (docs/spec/native-surfaces.md#program-runs).
          ...programsOfSurface(s.surface),
          visible: s.visible,
          ...toPage(s.applied, origin),
          // The start values of the view of a view surface (docs/spec/native-surfaces.md#view-surfaces); a surface of another
          // composition carries none.
          ...(s.start ? { start: s.start } : {}),
        }));

        // A preparation precedes the plane draw, which creates a new view's mount. Keep an unmounted view out of this native
        // request; the drawn commit sends it after mountSurface has registered the view and its listener setup can complete.
        const unmountedViews = new Set(record.drawn === false
          ? viewRecords.filter(({ id }) => {
            const mounted = mountedSurface(id);
            return !mounted || mounted.disposed; // default: an absent or disposed view mount stays deferred until it is ready.
          }).map(({ id }) => id)
          : []);
        // No placement waits for a view to declare its composition (docs/spec/native-surfaces.md#view-surfaces, placement): a view
        // that has not declared is kept out of this request and deferred, so only its place stays empty, and the page lays out again
        // at its declaration (waitsForDeclaration). A declaration in flight is a host call that the host answers in its own step, so
        // this placement waits for that answer and sends the view.
        const declaringViews = viewRecords.filter(({ id }) => !unmountedViews.has(id)).map(({ id }) => id);
        let declarations;
        for (;;) {
          declarations = new Map(declaringViews.map((id) => [id, surfaceModules.compositionState(id)]));
          const answers = [...declarations.values()].filter(({ state }) => state === "declaring").map(({ answered }) => answered);
          if (!answers.length) break;
          await Promise.all(answers);
        }
        const undeclaredViews = new Set(declaringViews.filter((id) => declarations.get(id).state !== "declared"));
        for (const { id } of viewRecords) {
          if (undeclaredViews.has(id)) waitingDeclaration.add(id);
          else waitingDeclaration.delete(id);
        }
        const isDeferred = (id) => unmountedViews.has(id) || undeclaredViews.has(id);
        const deferredViews = viewRecords.map(({ id }) => id).filter(isDeferred);
        const deferredIds = new Set(deferredViews);
        const requestedSurfaces = surfaces.filter(({ id }) => !deferredIds.has(id));

        // place is called on every render, and on every frame while a divider is dragged.
        // A request identical to the previous one is not sent.
        if (!Array.isArray(record.shapes)) throw new TypeError("a placement needs the shapes of its frame");
        // The shapes of the frame, which the host applies with the placements (docs/spec/hosts.md#platform-interface); the member is
        // absent while the window shows no shape.
        const shapes = record.shapes.map((shape) => ({
          id: shape.id,
          rect: toPage(shape.rect, origin),
          radius: shape.radius,
          lineWidth: shape.lineWidth,
          fill: rgba(shape.fill),
          line: rgba(shape.line),
        }));
        // The toasts and the notice center go to the top layer of a host that draws it, else they are cut out of the container.
        const topLayer = topLayerOfPlacement();
        const fullRequest = {
          // Every placement waits for the matching app DOM and required rasters;
          // settled distinguishes the final update from a continuing gesture.
          settled: record.settled !== false,
          // The window overlays: the bounds of a shown modal and the grab area of each divider of the layout, in which this document
          // takes the pointer before the native views (docs/spec/native-surfaces.md#surface-host-container).
          // While a dialog surface is open, the dividers take no pointer, so no grab area stands over the dialog.
          // Each error toast is cut out of the container of the surface hosts while no modal is open.
          overlays: [
            ...windowOverlays(),
            ...(dialogSurface() === null ? record.grabs.map((grab) => ({ ...toPage(grab, origin), cut: false })) : []),
            ...topLayer.cuts,
          ],
          ...(shapes.length ? { shapes } : {}),
          // The drawn copies of the top layer (docs/spec/native-surfaces.md#top-layer); a host that keeps the layer of a window
          // gives it the items of every request, so the member is absent only while the window has no item.
          ...(topLayer.items.length ? { topLayer: topLayer.items } : {}),
          surfaces: requestedSurfaces,
          // The height (pt) of the first row that the next drawing will show. The host sets the window title bar to this height in the transaction of this preparation.
          titlebar: record.titlebar,
        };
        const normalized = surfaceSyncRequestWithDeclarationTable(fullRequest, heldStarts);
        // The viewport is the size of the window that the layout was made at, which the host keeps with the layout transaction of this
        // preparation (docs/spec/native-surfaces.md#layout-transaction). It places nothing, so it is not part of the layout that tells
        // whether the request changed.
        const request = { ...normalized.request, viewport: record.viewport };
        const key = JSON.stringify({ layout: normalized.layout, deferredViews });
        const carriedStarts = request.surfaces.filter(({ start }) => start).map(({ id }) => `surfaces.${id}.start`);
        // A release while a preparation is open changes only settled. The host starts a run from a preparation and ends it from a
        // presentation, so the open preparation is presented as settled and a second synchronization would only delay the next layout.
        const released = record.drawn && !layoutPresented && record.settled !== false && carriedStarts.length === 0
          && last === JSON.stringify({ layout: { ...normalized.layout, settled: false }, deferredViews });
        if (released) {
          last = key;
          lastRequest = normalized.layout;
        } else if (key !== last || carriedStarts.length > 0) {
          if (record.drawn && lastRequest && !layoutPresented && logGate.enabled("frame", "debug")) {
            trace("surface.resend", { paths: [...surfaceSyncRequestDifference(lastRequest, normalized.layout), ...carriedStarts] });
          }
          last = key;
          lastRequest = normalized.layout;
          heldStarts = normalized.starts;
          // layoutTurn is the transaction order of surface preparation and display.
          // It does not also wait for the global command turn: doing so would let an unrelated
          // host call add one frame per divider step.
          const hasView = record.surfaces.some(({ surface }) => surface?.composition?.kind === "view");
          // A placement with a view after a refused theme sends that theme again, and waits for its reply before the layout.
          if (hasView && refused !== null && themeReply === refused) sendTheme(themeValues);
          // This preparation takes over a handed-over transaction: a successful one commits it, and a failed one cancels it.
          const handed = handedTicket;
          handedTicket = null;
          const keyboardAnswered = keyboardCallsLeftOut(request.surfaces);
          const scheduled = layoutTurn.then(async () => {
            await keyboardAnswered;
            if (hasView) {
              let reply;
              do {
                reply = themeReply;
                if (!reply) throw new Error("view placement has no host theme reply");
                try {
                  await reply;
                } catch (error) {
                  throw new Error(`setTheme: ${errorText(error)}`, { cause: error });
                }
              } while (reply !== themeReply);
            }
            return syncSurfaces(request, surfaceModules, normalized.declarationBytes);
          }).catch(async (error) => {
            heldStarts = new Map();
            // A rejected preparation leaves no begun transaction (the host cancels it), so no preparation is open to cancel.
            if (layoutFrame === scheduled) layoutFrame = layoutTurnStart;
            if (handed !== null) {
              try {
                await tell("cancelSurfaces", { ticket: handed });
              } catch (failure) {
                throw new Error(`${errorText(error)}; cancelling the handed-over layout: ${errorText(failure)}`, { cause: error });
              }
            }
            throw error;
          });
          // The host removes each surface that this request leaves out, its declaration included, so a deferred view declares after
          // the reply; otherwise the view of an earlier page under the same id takes the new declaration with it at a reload.
          if (deferredViews.length) surfaceModules.holdCompositionDeclarations(deferredViews, scheduled);
          layoutFrame = scheduled;
          layoutResult = scheduled.then((frame) => {
            checkChrome(frame.chrome);
            notifySurfacePrepared(frame.placements);
            return frame.placements;
          });
          layoutPresented = false;
          layoutTurn = layoutStepEnd(scheduled);
        }
        if (record.drawn && !layoutPresented) {
          const preparedLayout = Promise.all([layoutResult, layoutFrame]).then(([, frame]) => frame);
          const presentation = preparedLayout.then((frame) => {
            // The drawing of this layout is in the document and the reply of its preparation came, so the next rendering update shows
            // the drawing: the host presents this layout at the presentation of that update, which the drawing notice names
            // (docs/spec/native-surfaces.md#drawing-presentation). posted ends when the page has posted the notice.
            // The page times of the presentation, which the frame trace records when it settles (docs/spec/performance-trace.md).
            const times = { sent: performance.now(), posted: null, updated: null };
            const posted = Promise.resolve(bridge.drawn(frame.ticket)).then(() => {
              times.posted = performance.now();
              // The notice is posted in the animation frame of a rendering update, and no task runs inside a rendering update, so a
              // task posted here runs when that update has ended: updated divides the presentation into the work of the update in
              // the document and the work after it. The trace reads it only while the frame log gate stores it.
              if (!logGate.enabled("frame", "debug")) return;
              const channel = new MessageChannel();
              channel.port1.onmessage = () => {
                times.updated = performance.now();
                channel.port1.close();
              };
              channel.port2.postMessage(null);
            });
            const reply = tell("presentSurfaces", {
              ticket: frame.ticket,
              placements: frame.placements,
              settled: request.settled,
            });
            // The request is sent, so the page may prepare the next layout (docs/spec/native-surfaces.md#placement-sequence). A drawn
            // record carries requested (placeCompositorRecord of compositor.js).
            record.requested();
            const answered = reply.then((placed) => {
              presentedChrome = frame.chrome;
              tracePresentation(frame.ticket, times, "accepted");
              return placed;
            }, (error) => {
              tracePresentation(frame.ticket, times, "rejected");
              throw error;
            });
            return { posted, reply: answered };
          });
          const presentedLayout = presentation.then(({ posted, reply }) => Promise.all([posted, reply]).then(([, placed]) => placed));
          // The next preparation goes to the host after the drawing notice of this layout, so the host holds it until this layout commits
          // instead of taking over the transaction that this drawing presents.
          const sent = layoutStepEnd(presentation.then(({ posted }) => posted));
          layoutResult = presentedLayout;
          layoutPresented = true;
          layoutTurn = sent;
          sent.then(release);
        } else {
          // This placement sends no presentation request, so the page may prepare the next layout.
          // default: a record that drew nothing carries no requested, because no layout waits for its presentation request
          // (placeCompositorRecord of compositor.js).
          record.requested?.();
        }
        // Handles the synchronization and the display call together so that a new synchronization does not replace the native ticket
        // before the previous ticket is committed.
        const result = layoutResult;
        return result.then((placed) => ({
          // A visible placement names the backing scale whose device pixels the host fitted it to; a hidden one names none.
          placements: placed.map((p) => ({ id: p.id, visible: p.visible, ...(p.scale === undefined ? {} : { scale: p.scale }), ...toPlane(p, origin) })),
          deferred: deferredViews,
        })).catch((error) => {
          if (result === layoutResult) { last = ""; lastRequest = null; layoutPresented = false; }
          throw error;
        });
      });
    },
    /** Cancels the preparation that no presentation confirmed. A presentation that fails is cancelled by the host. */
    cancelPrepared({ handover }) {
      return orderedSurfacePlacement(async () => {
        if (!handover && handedTicket !== null) {
          const ticket = handedTicket;
          handedTicket = null;
          await tell("cancelSurfaces", { ticket });
        }
        if (layoutPresented || layoutFrame === layoutTurnStart) return;
        const frame = await layoutFrame;
        layoutPresented = true;
        last = ""; lastRequest = null;
        if (handover) handedTicket = frame.ticket;
        else await tell("cancelSurfaces", { ticket: frame.ticket });
      });
    },
    // Call it after the surface placement RPC has ended so that the page can keep handling native raster events.
    waitPresented: () => tell("waitPresented"),
    /**
     * Forgets the last sent request so that the next placement is sent even when it equals that request. The page calls it when the state of the window changed without a request
     * (when AppKit restored the title bar of a window that left full screen).
     */
    forget() {
      last = ""; lastRequest = null;
    },
    /** Whether the last placement deferred the view surface because it had not declared its composition; its declaration then calls for a new layout. */
    waitsForDeclaration: (surface) => waitingDeclaration.has(surface),
} : {
  kinds: [],
  // A failure of a document without a host is written to the error level of the console (docs/spec/plugins.md).
  report: (line) => console.error(line),
  focus: () => {},
  theme: () => {},
  menuLanguage: () => {},
  // Without a host, the place where this document seats the surface is the actual place. The compositor records that reply.
  place: (record) => ({ placements: record.surfaces.map((s) => ({ id: s.id, ...s.applied })), deferred: [] }),
  cancelPrepared: async () => {},
  waitPresented: async () => null,
  forget: () => {},
  waitsForDeclaration: () => false,
};

let pick = null;
let shown = null;
// The show of the modal on display: a later show, also of the same element, is another one.
let showing = null;
// The drawing that the host last received for the shown modal. An update that equals it changes nothing on the host, so it is not sent.
let sentDrawing = null;
let updateWaiting = null;
let restoreErrorToasts = null;

/* The state that the open modal document reported last. It is core.modal of docs/spec/exposure.md. */
let modalDocument = null;
const modalListeners = new Set();
const modalChanged = () => { for (const fn of modalListeners) fn(); };

/* The frame of the open modal that the page last gave the host, which applies it as given. */
let modalFrame = null;

/**
 * The place of an element of the open modal when a native modal draws the copy of it that the person sees
 * (docs/spec/exposure.md): the rectangle that the modal document reported, with the frame of the modal as its document origin.
 * The copy scrolls and redraws apart from the main document, so the rectangle of the main document would name a place the person
 * does not see. The root of the modal answers the rectangle of the root of the copy, because the main document hides a menu. It is
 * null for any other element, and refuses when the modal document reported no rectangle for the element.
 */
export function overlayElementRect(element) {
  const el = shown ? document.getElementById(shown) : null;
  if (!el || !el.contains(element)) return null;
  if (!modalDocument?.elements) throw new Error(`modal ${shown} has not reported its elements`);
  const origin = { x: modalFrame.x, y: modalFrame.y };
  if (el === element) return { ...modalDocument.rect, document: origin };
  const name = element.dataset.expose;
  const index = [...el.querySelectorAll("[data-expose]")].filter((other) => other.dataset.expose === name).indexOf(element);
  const reported = modalDocument.elements.filter((other) => other.name === name)[index];
  if (!reported) throw new Error(`modal ${shown} has reported no element ${name} at index ${index}`);
  const { x, y, width, height } = reported;
  return { x, y, width, height, document: origin };
}

/**
 * Whether the open dialog stands over the element, which makes the element inert (docs/spec/exposure.md). null names the document
 * of the surface, which a dialog covers as a whole. A modal of the kind menu makes no element inert. A dialog surface stands over
 * every element of this document but an error toast, and over the document of every other surface (docs/spec/plugins.md#dialogs).
 */
export function behindDialog(element, surface) {
  const dialog = dialogSurface();
  // An error toast is the topmost layer of the window, above a dialog surface too (docs/spec/native-modals.md#toast-overlay).
  if (dialog !== null) return element !== null ? !inErrorToast(element) : surface !== dialog;
  const el = shown ? document.getElementById(shown) : null;
  if (el?.dataset.nativeModal !== "dialog") return false;
  return !el.contains(element);
}

/**
 * The open modal and the state its document reported, with plugin null; an open dialog surface is the modal of the mode dialog
 * with document null and the plugin of the dialog (docs/spec/plugins.md#dialogs). It is null when no modal is open.
 */
export function modalState() {
  const dialog = dialogState();
  if (dialog !== null) return { id: dialog.surface, mode: "dialog", document: null, plugin: dialog.plugin };
  if (!shown) return null;
  const el = document.getElementById(shown);
  if (!el) throw new Error(`the shown modal ${shown} is not in the document`);
  return { id: shown, mode: el.dataset.nativeModal, document: modalDocument, plugin: null };
}

/** The id of the shown native modal, or null; a dialog surface is no native modal. */
export const nativeModal = () => shown;

/** The dialog of the window opened or ended, which changes the modal state (dialogs.js). */
export const dialogChanged = () => modalChanged();

/** Calls fn when the modal state changes, the open and the end of a dialog surface included. Returns an unsubscribe function. */
export function onModalState(fn) {
  modalListeners.add(fn);
  return () => modalListeners.delete(fn);
}

/* The receiver of input that the application sends to the page. The plane registers it. */
let onPress = () => {};
let onInput = () => {};

/**
 * Registers the function that receives input from the application.
 *
 *   press(id)   A press on a surface. A surface is a native view, so a click on it does not
 *               reach this document. The application passes the surface id.
 *               input(step) Press, move and release of the left button on a surface. The coordinates belong to this document. The
 *               grab area of a divider is a window overlay, so such a press lies outside every grab area.
 */
/* The command that the host application menu asked this window to run. */
let onMenu = () => {};

/** Registers the function to call when an application menu item sends a command name. */
export function onMenuCommand(fn) {
  onMenu = fn;
}

/* The receiver of the memory pressure reports {level, seq} of the host (docs/spec/hosts.md#memory-pressure). */
let onPressure = () => {};

/** Registers the function to call with each memory pressure report of the host. */
export function onMemoryPressure(fn) {
  onPressure = fn;
}

let onDocumentStateChange = () => {};
/** Receives each document state {surface, document, state} that a document region of any surface reports. */
export function onDocumentState(fn) {
  onDocumentStateChange = fn;
}

export function onSurfaceInput({ press, input }) {
  onPress = press;
  onInput = input;
}

if (native) {
  bridge.on("surface-pressed", (id) => onPress(id));
  bridge.on("menu-command", (message) => onMenu(message?.name));
  bridge.on("memory-pressure", (report) => onPressure(report));
  bridge.on("document-state", (event) => onDocumentStateChange(event));
  bridge.on("surface-input", (step) => onInput(step));
  bridge.on("top-layer-ready", () => {
    if (topLayerReady) return;
    topLayerReady = true;
    topLayerDrawn();
  });
  bridge.on("top-layer-drawn", ({ revision }) => {
    pageTopLayer.drawn(revision);
    topLayerDrawn();
  });
  // A click in a copy clicks the same element of the real part, so its command runs once, here; a pick of a copy that a later
  // drawing replaced is dropped.
  bridge.on("top-layer-pick", (event) => {
    const picked = pageTopLayer.pick(event);
    const part = picked && topLayerParts(document).find(({ id }) => id === picked.part);
    const target = part && elementAt(part.element, picked.path);
    if (!target) {
      // default: a drop notice without revision or part records revision 0 and no part.
      emitEvent("info", "workbench.top-layer.dropped", { revision: event?.revision ?? 0, part: String(event?.part ?? "") });
      return;
    }
    target.click();
  });
  // A modal replies several times, so the subscription is not released here but in hide.
  // The reply carries the modal it belongs to. It is used to filter out the last reply of a closed modal so that it
  // does not reach the receiver of the next modal.
  bridge.on("overlay-pick", ({ id, key, value }) => {
    if (id !== shown || errorToasts(document).obsoleteClose(key, document.getElementById(shown))) {
      // default: a page that shows no modal records the empty text as the shown one.
      emitEvent("info", "workbench.overlay.dropped", { id, shown: shown ?? "", key });
      return;
    }
    // The state report of a modal document is not a response. It is not forwarded to the receiver of the element.
    if (key === "document") {
      modalDocument = JSON.parse(value);
      modalChanged();
      return;
    }
    if (!pick) {
      emitEvent("info", "workbench.overlay.dropped", { id, shown: "", key });
      return;
    }
    // The answer is traced at its receipt: the overlay document has no trace switch, so the page writes this event for it
    // (docs/spec/performance-trace.md#producers).
    trace("modal.answer", { key });
    pick(key, value);
  });
}


/**
 * A modal drawn over a surface. The application receives the whole element and draws it in its own window.
 *
 * conceal is the way to hide the element of this document. It differs per element, so the caller supplies it.
 * Without an application the element is not hidden and this document draws it as it is.
 */
export const overlay = native ? {
    /**
     * The modal is open from this call (docs/spec/native-modals.md). When the host refuses its overlayShow and it is still the
     * modal on display, it closes as hide() does in the turn of the answer, and refused(reason) lets its owner close its layer.
     */
    show(el, rect, onPick, refused) {
      // A dialog surface and a native modal are never open together, so the command that opens the modal fails
      // (docs/spec/native-modals.md).
      const refusal = dialogRefusal();
      if (refusal !== null) throw new Error(refusal);
      // This interface shows one modal at a time. If the one on display is not closed, its window stays
      // in the application and nothing refers to it.
      if (shown) this.hide();
      pick = onPick;
      // The elements that arrive this way are [data-native-modal]. If only the marker is placed and not checked,
      // the markup and the behavior diverge, and an element without the marker silently gets a view.
      if (!["dialog", "menu"].includes(el.dataset.nativeModal)) {
        throw new Error(`${el.id || el.className} needs data-native-modal="dialog" or "menu"`);
      }
      // The view name is the element id. Two elements without an id share the same view.
      if (!el.id) throw new Error("a [data-native-modal] element needs an id");
      // The name by which assistive technology announces the overlay.
      const name = el.getAttribute("aria-label");
      if (!name) throw new Error(`${el.id} needs an aria-label to name its overlay`);
      shown = el.id;
      const show = {};
      showing = show;
      modalDocument = null;
      if (el.dataset.nativeModal === "dialog") {
        const errors = errorToasts(el.ownerDocument);
        errors.place(el);
        const stop = errors.watch(() => this.update(el));
        restoreErrorToasts = () => {
          stop();
          errors.place(el.ownerDocument.body);
        };
      }
      modalChanged();
      const style = getComputedStyle(el);
      modalFrame = overlayFrame(el, rect);
      // tellInTurn writes the failure to the application log; a refusal of a modal that was replaced or closed changes nothing.
      const answered = tellInTurn("overlayShow", {
        id: shown,
        title: name,
        rect: modalFrame,
        ...(() => { const drawn = drawing(el); sentDrawing = JSON.stringify(drawn); return drawn; })(),
        radius: el.dataset.nativeModal === "dialog" ? 0 : parseFloat(style.borderTopLeftRadius),
      });
      answered.then(undefined, (reason) => {
        if (showing !== show) return;
        this.hide();
        // default: hide() closed the modal, so an owner without a layer of its own to close passes no refused.
        refused?.(reason);
      });
      // The show settles when the host answers it, which can follow the calls queued before it. The owner waits for it
      // before it sends a request that must follow the modal (plane.js pickItem).
      return answered.then(() => true, () => false);
    },

    /**
     * Updates the position of the modal view of this element. The page decides the position.
     *
     * Does nothing when the one on display is not this element. This interface shows one at a
     * time, and a caller that moves or closes a window that is not its own touches the window of
     * another feature.
     */
    place(el, rect) {
      if (shown !== el.id) return;
      modalFrame = overlayFrame(el, rect);
      tellInTurn("overlayPlace", { id: shown, rect: modalFrame, card: cardFrame(el) });
    },

    /** Replaces the content of the modal view of this element. Recreating the view flickers. */
    update(el) {
      if (shown !== el.id) return;
      // One update per view waits at most in the turn: it reads the card when it is sent, so the states that change while it waits are its state.
      // The token of the view tells a waiting update that a hide or a later show ended its view.
      if (updateWaiting === showing) return;
      const token = showing;
      updateWaiting = token;
      tellInTurn("overlayUpdate", () => {
        if (updateWaiting === token) updateWaiting = null;
        if (showing !== token || shown !== el.id) return undefined;
        const drawn = drawing(el);
        const text = JSON.stringify(drawn);
        if (text === sentDrawing) return undefined;
        sentDrawing = text;
        return { id: shown, ...drawn };
      });
    },

    /** Closes the modal view of this element. */
    hide(el) {
      if (el && shown !== el.id) return;
      const id = shown;
// default: a host that keeps no error toasts restores none.
      restoreErrorToasts?.();
      restoreErrorToasts = null;
      shown = null;
      showing = null;
      sentDrawing = null;
      pick = null;
      modalDocument = null;
      modalChanged();
      if (id) tellInTurn("overlayHide", id);
    },
} : {
  show: () => {},
  place: () => {},
  update: () => {},
  hide: () => {},
};
