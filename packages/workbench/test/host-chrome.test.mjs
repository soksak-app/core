// A preparation holds the title bar height, and the page reads the window button region of the preparation whose presentation it confirmed as the committed state. No call
// requests the title bar separately after drawing (docs/spec/native-surfaces.md#title-bar-height).
import assert from "node:assert/strict";
import { test } from "node:test";
import { JSDOM } from "jsdom";
import { selectPageWire } from "@soksak/runtime";
import { drained } from "./support/drained.mjs";
import { recordsOf } from "./support/records.mjs";

// The replies of the host to the preparation (syncSurfaces) and the presentation of the views: the chrome of the window is the default
// one unless a case names another row, and a reply of a refused call is its error.
const CHROME = { controls: { x: 13, y: 13, w: 54, h: 14 }, row: 40 };
const prepared = (ticket, placements, chrome = CHROME) => ({ result: { ticket, placements, chrome } });
const presented = (placements) => ({ result: placements });
const DECLARED = { result: null };

// The views of the tests below are real mounts of the surface modules over their page-wire cases: a view that is authorized declares
// its composition to the host, and the host answers the declaration after the test releases it when the case holds the reply.
const emptySurfaceDeclarations = { status: [], commands: [], element: [] };
const descriptor = (id) => ({ surfaceId: id, pluginId: "probe", declarations: emptySurfaceDeclarations, sidecars: [],
  composition: { kind: "view", page: "ui/page.html" }, params: null, diagnostics: null, unload: false });

let instance = 0;
let pluginRegistered = false;
/**
 * Opens a document, sends the theme of the host and returns a new host module with the surface modules. mount(id) mounts the view id in
 * its own slot, and the surface becomes declared only after authorize(id) and the host answer of its declaration.
 */
async function openViews(t, tokens = {}) {
  const dom = new JSDOM('<div id="plane"></div>', { url: "http://localhost/" });
  globalThis.document = dom.window.document;
  dom.window.ResizeObserver = class { observe() {} disconnect() {} };
  dom.window.requestAnimationFrame = () => 1;
  dom.window.cancelAnimationFrame = () => {};
  const { registerPlugin } = await import("../registry.js");
  const { seedSourceOrigins } = await import("../source-origins.js");
  const { recordOrigin } = await import("../tab-reports.js");
  const { setSurfaceTextSize } = await import("../text-size.js");
  const modules = await import("../surface-modules.js");
  const hostModule = await import(`../host.js?host-chrome-${++instance}`);
  const { surfaces } = hostModule;
  setSurfaceTextSize(() => 1);
  if (!pluginRegistered) {
    registerPlugin({ id: "probe", surface: () => null });
    pluginRegistered = true;
  }
  await surfaces.theme({ scheme: "dark", tokens });
  const mounted = [];
  const mount = (id) => {
    seedSourceOrigins({ floor: 1, views: { [id]: 1 } });
    recordOrigin(id, null, "test fixture");
    const slot = document.createElement("div");
    document.querySelector("#plane").append(slot);
    mounted.push(id);
    return modules.mountSurface(slot, descriptor(id));
  };
  t.after(async () => {
    for (const id of mounted) await modules.disposeSurface(id);
    dom.window.close();
  });
  return { surfaces, modules, mount, onSurfacePrepared: hostModule.onSurfacePrepared };
}

const names = (wire) => wire.calls.map(({ name }) => name);
const syncedViews = (wire) => wire.calls.filter(({ name }) => name === "syncSurfaces").map(({ payload }) => payload.surfaces.map(({ id }) => id));
const view = (id, applied = { x: 0, y: 0, w: 3, h: 4 }, extra = {}) => ({ id, dim: false, visible: true,
  surface: { module: null, pluginId: "probe", composition: { kind: "view", page: "ui/page.html" } },
  applied, start: { origin: { directory: null }, declarations: emptySurfaceDeclarations }, ...extra });

test("the preparation carries the title bar height and the presented chrome is the committed one", async () => {
  // The host replies of the case give the window button region of each preparation, which the page reads after its presentation.
  const wire = selectPageWire("host-chrome-title-bar");
  const surface = { id: "surface", x: 1, y: 2, w: 3, h: 4, visible: true, scale: 2 };
  wire.declareReply("syncSurfaces", [
    prepared(1, [surface], { controls: { x: 13, y: 20, w: 54, h: 14 }, row: 54 }),
    prepared(2, [surface]),
    prepared(3, [surface]),
  ]);
  wire.declareReply("presentSurfaces", [presented([surface]), presented([surface]), presented([surface])]);
  const dom = new JSDOM('<div id="plane"></div>');
  globalThis.document = dom.window.document;
  const { chrome, surfaces } = await import("../host.js");
  const calls = wire.calls;
  const record = (titlebar, drawn, viewport = { width: 800, height: 600 }) => ({
    surfaces: [{
      id: "surface", layer: 20, raise: 2, dim: false, visible: true,
      surface: { module: "surface-module", composition: { kind: "dom" } },
      applied: { x: 1, y: 2, w: 3, h: 4 },
    }],
    grabs: [], shapes: [], settled: true, drawn, requested() {}, titlebar, viewport,
  });
  try {
    assert.equal("titlebar" in chrome, false, "the page has no title bar request apart from the preparation");
    assert.equal(chrome.presented(), null, "no preparation has been presented");

    const prepared = await surfaces.place(record(54, false));
    assert.deepEqual(prepared.placements, [{ id: "surface", visible: true, scale: 2, x: 1, y: 2, w: 3, h: 4 }],
      "the answer keeps the scale whose device pixels the host fitted the surface to");
    assert.deepEqual(calls.map((c) => c.name), ["syncSurfaces"]);
    assert.equal(calls[0].payload.titlebar, 54, "the preparation carries the row of the next draw");
    // The host orders the surface hosts by the layer of their seats (docs/spec/native-surfaces.md#surface-host-container).
    assert.equal(calls[0].payload.surfaces[0].layer, 20, "the preparation carries the layer of the seat of each surface");
    assert.equal(calls[0].payload.surfaces[0].raise, 2, "the preparation carries the raise of a raised layer");
    assert.deepEqual(calls[0].payload.viewport, { width: 800, height: 600 }, "the preparation carries the viewport of its layout");
    assert.deepEqual(calls[0].payload.declarations, [], "a request without views must carry its empty declaration table");
    assert.equal(chrome.presented(), null, "a preparation is not the committed state before its presentation");

    await surfaces.place(record(54, true));
    assert.deepEqual(calls.map((c) => c.name), ["syncSurfaces", "presentSurfaces"],
      "the draw makes no request other than the presentation");
    assert.deepEqual(Object.keys(calls[1].payload).sort(), ["placements", "settled", "ticket"],
      "the presentation sends the prepared ticket and placements");
    assert.deepEqual(chrome.presented(), { controls: { x: 13, y: 20, w: 54, h: 14 }, row: 54 });

    // The preparation of the next layout does not change the committed state until its presentation is confirmed.
    await surfaces.place(record(40, false));
    assert.equal(calls.at(-1).payload.titlebar, 40);
    assert.equal(chrome.presented().row, 54, "an unpresented preparation replaced the committed chrome");
    await surfaces.place(record(40, true));
    assert.equal(chrome.presented().row, 40);

    // The same request is not sent again. When the state of the window changed without a request (a window that left full screen), the same
    // request is sent after forget.
    calls.length = 0;
    await surfaces.place(record(40, false));
    assert.deepEqual(calls, [], "an unchanged request was sent");
    // The viewport tells the host the size that the layout was made at; a layout at another size that places the same is no change.
    await surfaces.place(record(40, false, { width: 900, height: 600 }));
    assert.deepEqual(calls, [], "a request that changed only its viewport was sent");
    surfaces.forget();
    await surfaces.place(record(40, false));
    await surfaces.place(record(40, true));
    assert.deepEqual(calls.map((c) => c.name), ["syncSurfaces", "presentSurfaces"],
      "a forgotten request was not sent again");
    assert.equal(calls[0].payload.titlebar, 40);
  } finally {
    dom.window.close();
  }
  await wire.finish();
});

// The host answers in page coordinates the placement of a request that the page made in page coordinates from the plane origin of that
// moment, so the answer is converted with that origin: a plane that moved after the request, such as at the start of a rename that
// changes the height of a bar above it, does not move the recorded seat of a surface (docs/spec/native-surfaces.md).
test("the answer of a placement is converted with the plane origin of its request", { timeout: 5000 }, async () => {
  const wire = selectPageWire("host-place-plane-moved");
  wire.declareReply("syncSurfaces", [prepared(1, [{ id: "surface", x: 1, y: 2, w: 3, h: 4, visible: true, scale: 2 }])]);
  const dom = new JSDOM('<div id="plane"></div>');
  globalThis.document = dom.window.document;
  const calls = wire.calls;
  // The plane stands at the page origin until the request is sent and 4 px lower after it.
  document.getElementById("plane").getBoundingClientRect = () => {
    const top = calls.length ? 4 : 0;
    return { left: 0, top, right: 800, bottom: 600 + top, width: 800, height: 600, x: 0, y: top };
  };
  const { surfaces } = await import("../host.js?plane-moved");
  const record = {
    surfaces: [{
      id: "surface", dim: false, visible: true,
      surface: { module: "surface-module", composition: { kind: "dom" } },
      applied: { x: 1, y: 2, w: 3, h: 4 },
    }],
    grabs: [], shapes: [], settled: true, drawn: false, titlebar: 54, viewport: { width: 800, height: 600 },
  };
  try {
    const prepared = await surfaces.place(record);
    assert.equal(calls[0].payload.surfaces[0].y, 2, "the request places the surface from the plane origin of its moment");
    assert.deepEqual(prepared.placements, [{ id: "surface", visible: true, scale: 2, x: 1, y: 2, w: 3, h: 4 }],
      "the answer was converted with the plane origin after the request");
  } finally {
    dom.window.close();
  }
  await wire.finish();
});

test("a release during an open preparation presents that preparation as settled without a second synchronization", { timeout: 5000 }, async () => {
  const wire = selectPageWire("host-chrome-release-open");
  wire.declareReply("syncSurfaces", [prepared(1, []), prepared(2, []), prepared(3, [])]);
  wire.declareReply("presentSurfaces", [presented([]), presented([]), presented([])]);
  const dom = new JSDOM('<div id="plane"></div>');
  globalThis.document = dom.window.document;
  const { surfaces } = await import("../host.js?release");
  const calls = wire.calls;
  const record = (drawn, settled) => ({ grabs: [], shapes: [], surfaces: [], settled, drawn, requested() {}, titlebar: 40 });
  try {
    await surfaces.place(record(false, false));
    // The page names a preparation in the drawing notice once its layout is drawn, not at the preparation, so the host presents the
    // layout at the rendering update that shows the drawing (docs/spec/native-surfaces.md#drawing-presentation).
    assert.deepEqual(wire.drawn, [], "the preparation named a drawing before its layout was drawn");
    await surfaces.place(record(true, true));
    assert.deepEqual(wire.drawn, [1], "the drawn layout did not name the ticket of its preparation once");
    assert.deepEqual(calls.map((c) => c.name), ["syncSurfaces", "presentSurfaces"],
      "the settled value alone sent a second synchronization of an open preparation");
    assert.deepEqual([calls[1].payload.ticket, calls[1].payload.settled], [1, true],
      "the open preparation was not presented as settled");
    await surfaces.place(record(false, false));
    await surfaces.place(record(true, false));
    calls.length = 0;
    await surfaces.place(record(true, true));
    assert.deepEqual(calls.map((c) => c.name), ["syncSurfaces", "presentSurfaces"],
      "a release after the presentation of an equal placement did not end the run");
    assert.equal(calls[1].payload.settled, true);
    assert.deepEqual(wire.drawn, [1, 2, 3], "each presented preparation was not named once in the order of its drawing");
  } finally {
    dom.window.close();
  }
  await wire.finish();
});

test("the next preparation is sent after the drawing notice of the layout before it, while that presentation waits", { timeout: 5000 }, async () => {
  const wire = selectPageWire("host-chrome-next-preparation");
  wire.declareReply("syncSurfaces", [prepared(1, []), prepared(2, [])]);
  wire.declareReply("presentSurfaces", [presented([]), presented([])]);
  const dom = new JSDOM('<div id="plane"></div>');
  globalThis.document = dom.window.document;
  const { surfaces } = await import("../host.js?next-preparation");
  const record = (drawn, titlebar) => ({ grabs: [], shapes: [], surfaces: [], settled: false, drawn, requested() {}, titlebar });
  try {
    await surfaces.place(record(false, 40));
    wire.holdNext("presentSurfaces");
    // The drawn record names its presentation request when the request is sent, so the page prepares the next layout without waiting for
    // the reply (docs/spec/native-surfaces.md#placement-sequence).
    const requested = [];
    const first = surfaces.place({ ...record(true, 40), requested: () => requested.push(names(wire)) });
    // The host holds a preparation that arrives after the drawing notice of the open one until that one commits, so the page sends it
    // without waiting for the presentation reply (docs/spec/native-surfaces.md#placement-sequence).
    await surfaces.place(record(false, 41));
    assert.deepEqual(names(wire), ["syncSurfaces", "presentSurfaces", "syncSurfaces"],
      "the next preparation waited for the presentation reply of the layout before it");
    assert.deepEqual(requested, [["syncSurfaces", "presentSurfaces"]],
      "the drawn placement did not name its presentation request once it was sent");
    assert.deepEqual(wire.drawn, [1], "the next preparation was sent before the drawing notice of the layout before it");
    wire.release();
    await first;
    await surfaces.place(record(true, 41));
    assert.deepEqual(wire.drawn, [1, 2]);
  } finally {
    dom.window.close();
  }
  await wire.finish();
});

test("a cancelled preparation sends its ticket once and the next equal request is sent again", { timeout: 5000 }, async () => {
  const wire = selectPageWire("host-chrome-cancelled");
  wire.declareReply("syncSurfaces", [prepared(1, []), prepared(2, [])]);
  wire.declareReply("cancelSurfaces", { result: null });
  wire.declareReply("presentSurfaces", [presented([])]);
  const dom = new JSDOM('<div id="plane"></div>');
  globalThis.document = dom.window.document;
  const { surfaces } = await import("../host.js?cancel");
  const calls = wire.calls;
  const record = (drawn) => ({ surfaces: [], grabs: [], shapes: [], settled: true, drawn, requested() {}, titlebar: 40 });
  try {
    await surfaces.cancelPrepared({ handover: false });
    assert.deepEqual(calls, [], "no preparation is open");
    await surfaces.place(record(false));
    await surfaces.cancelPrepared({ handover: false });
    assert.deepEqual(calls.map((c) => c.name), ["syncSurfaces", "cancelSurfaces"]);
    assert.deepEqual(calls[1].payload, { ticket: 1 });
    await surfaces.cancelPrepared({ handover: false });
    assert.equal(calls.length, 2, "a cancelled preparation is not cancelled again");
    await surfaces.place(record(false));
    await surfaces.place(record(true));
    assert.deepEqual(calls.slice(2).map((c) => c.name), ["syncSurfaces", "presentSurfaces"], "the equal request after a cancellation was not sent");
    await surfaces.cancelPrepared({ handover: false });
    assert.equal(calls.length, 4, "a presented preparation is not cancelled");
  } finally {
    dom.window.close();
  }
  await wire.finish();
});

// A handed-over preparation stays open for the next preparation of the window, which places every surface again and commits
// both with its own presentation (F484). Every exit ends it: a failed next preparation and a cancel without a handover cancel it.
test("a handed-over preparation sends no cancel and only a failed or cancelled next preparation ends it", { timeout: 5000 }, async () => {
  const wire = selectPageWire("host-chrome-handover");
  wire.declareReply("syncSurfaces", [
    prepared(1, []),
    prepared(2, []),
    prepared(3, [], { controls: { x: 13, y: 13, w: 54, h: 14 }, row: 41 }),
    { error: "preparation refused" },
    prepared(4, [], { controls: { x: 13, y: 13, w: 54, h: 14 }, row: 42 }),
  ]);
  wire.declareReply("cancelSurfaces", [{ result: null }, { result: null }]);
  wire.declareReply("presentSurfaces", [presented([])]);
  const dom = new JSDOM('<div id="plane"></div>');
  globalThis.document = dom.window.document;
  const { surfaces } = await import("../host.js?handover");
  const calls = wire.calls;
  const record = (drawn, titlebar = 40) => ({ surfaces: [], grabs: [], shapes: [], settled: true, drawn, requested() {}, titlebar });
  const names = () => calls.map((c) => c.name);
  try {
    await surfaces.place(record(false));
    await surfaces.cancelPrepared({ handover: true });
    assert.deepEqual(names(), ["syncSurfaces"], "a handed-over preparation was cancelled and committed");
    await surfaces.place(record(false));
    await surfaces.place(record(true));
    await surfaces.cancelPrepared({ handover: false });
    assert.deepEqual(names(), ["syncSurfaces", "syncSurfaces", "presentSurfaces"],
      "the next preparation did not take over the handed-over preparation");

    calls.length = 0;
    await surfaces.place(record(false, 41));
    await surfaces.cancelPrepared({ handover: true });
    await assert.rejects(surfaces.place(record(false, 99)), /preparation refused/);
    assert.deepEqual(names(), ["syncSurfaces", "syncSurfaces", "cancelSurfaces"], "a failed next preparation left the handed-over one open");
    assert.deepEqual(calls[2].payload, { ticket: 3 });
    await surfaces.cancelPrepared({ handover: false });
    assert.equal(calls.length, 3, "the cancel after a failed preparation sent a call or found an open preparation");

    calls.length = 0;
    await surfaces.place(record(false, 42));
    await surfaces.cancelPrepared({ handover: true });
    await surfaces.cancelPrepared({ handover: false });
    assert.deepEqual(names(), ["syncSurfaces", "cancelSurfaces"], "a cancel without a handover left the handed-over preparation open");
    assert.deepEqual(calls[1].payload, { ticket: 4 });
  } finally {
    dom.window.close();
  }
  await wire.finish();
});

test("a spec composition has no view start in the host wire request", async () => {
  const { surfaceSyncRequestWithDeclarationTable } = await import("../surface-sync-request.js");
  const normalized = surfaceSyncRequestWithDeclarationTable({
    surfaces: [{ id: "spec", composition: { kind: "spec", ui: "room" } }],
  }, new Map());
  assert.deepEqual(normalized.request.surfaces, [{ id: "spec", composition: { kind: "spec", ui: "room" } }]);
  assert.deepEqual(normalized.request.declarations, []);
});

test("a view surface carries its start values in the preparation and a surface without them carries none", async (t) => {
  const wire = selectPageWire("host-chrome-start-values");
  wire.declareReply("compositionDeclare", DECLARED);
  wire.declareReply("syncSurfaces", [prepared(1, [
    { id: "view", visible: true, scale: 2, x: 0, y: 0, w: 3, h: 4 },
    { id: "dom", visible: true, scale: 2, x: 0, y: 4, w: 3, h: 4 },
  ])]);
  const { surfaces, modules, mount } = await openViews(t, { "--bg": "#000" });
  mount("view");
  modules.authorizeSurface("view");
  await modules.waitSurfaceCompositionDeclared("view");
  const values = {
    params: { path: "a.md" },
    origin: { directory: "/work/one" },
    project: { root: "/work/one" },
    declarations: { commands: [] },
  };
  const record = {
    surfaces: [
      { id: "view", dim: false, visible: true,
        surface: { module: null, pluginId: "probe", composition: { kind: "view", page: "ui/page.html" },
          params: { path: "a.md" }, declarations: { commands: [] } },
        applied: { x: 0, y: 0, w: 3, h: 4 }, start: values },
      { id: "dom", dim: false, visible: true,
        surface: { module: "surface-module", pluginId: "other", composition: { kind: "dom" } },
        applied: { x: 0, y: 4, w: 3, h: 4 } },
    ],
    grabs: [], shapes: [], settled: true, drawn: false, titlebar: 40,
  };
  await surfaces.place(record);
  const request = wire.calls.find(({ name }) => name === "syncSurfaces").payload;
  assert.equal(request.surfaces[0].start.declarations, 0);
  assert.deepEqual(request.declarations, [values.declarations]);
  assert.deepEqual({ params: request.surfaces[0].start.params,
    origin: request.surfaces[0].start.origin, project: request.surfaces[0].start.project },
  { params: values.params, origin: values.origin, project: values.project });
  assert.equal("start" in request.surfaces[1], false);
  await wire.finish();
});

// A declaration in flight is a host call that the host answers in its own step, so a placement waits for that answer and sends
// the view (docs/spec/native-surfaces.md#view-surfaces, placement).
test("native view placement waits for the answer of a composition declaration in flight", async (t) => {
  const wire = selectPageWire("host-chrome-declaration-in-flight");
  wire.declareReply("compositionDeclare", DECLARED);
  wire.declareReply("syncSurfaces", [prepared(1, [{ id: "view-ready-barrier", visible: true, scale: 2, x: 0, y: 0, w: 3, h: 4 }])]);
  const { surfaces, modules, mount } = await openViews(t);
  mount("view-ready-barrier");
  // The declaration is held until the test releases it.
  wire.holdNext("compositionDeclare");
  modules.authorizeSurface("view-ready-barrier");
  await drained();
  assert.deepEqual(names(wire), ["setTheme", "compositionDeclare"], "the view did not send its declaration");
  const placement = surfaces.place({ surfaces: [view("view-ready-barrier")], grabs: [], shapes: [], settled: true, drawn: false, titlebar: 40 });
  await drained();
  assert.equal(names(wire).includes("syncSurfaces"), false,
    "native view placement began before the host answered the declaration in flight");
  wire.release();
  assert.deepEqual(await placement, { placements: [{ id: "view-ready-barrier", visible: true, scale: 2, x: 0, y: 0, w: 3, h: 4 }], deferred: [] });
  assert.deepEqual(syncedViews(wire), [["view-ready-barrier"]], "the placement did not send the view after its declaration answered");
  await wire.finish();
});

// A surface disposed before its declaration was answered leaves no declaration in the host: the placement defers that view and sends
// the rest of the window (docs/spec/native-surfaces.md#view-surfaces, placement).
test("native view placement defers a view whose surface was disposed before its declaration answered", async (t) => {
  const wire = selectPageWire("host-chrome-declaration-disposed");
  wire.declareReply("compositionDeclare", DECLARED);
  wire.declareReply("syncSurfaces", [prepared(1, [])]);
  wire.declareReply("presentSurfaces", [presented([])]);
  const { surfaces, modules, mount } = await openViews(t);
  const mounting = mount("view-disposed");
  // The declaration is held until the test releases it.
  wire.holdNext("compositionDeclare");
  modules.authorizeSurface("view-disposed");
  await drained();
  assert.deepEqual(names(wire), ["setTheme", "compositionDeclare"], "the view did not send its declaration");
  const placement = surfaces.place({ surfaces: [view("view-disposed")], grabs: [], shapes: [], settled: true, drawn: true, requested() {}, titlebar: 40 });
  await drained();
  const disposing = modules.disposeSurface("view-disposed");
  wire.release();
  await mounting.catch(() => {});
  await disposing;
  assert.deepEqual(await placement, { placements: [], deferred: ["view-disposed"] },
    "the placement did not defer the view whose surface was disposed");
  assert.deepEqual(syncedViews(wire), [[]], "the placement sent a view that has no declaration");
  assert.equal(surfaces.waitsForDeclaration("view-disposed"), true);
  await wire.finish();
});

// A preparation defers a view that has no mount yet; the drawn commit follows the plane draw that mounts it, and a declaration
// that is in flight then is answered before the commit sends the view (docs/spec/native-surfaces.md#view-surfaces).
test("an initial placement defers an unmounted view until its drawn commit", async (t) => {
  const wire = selectPageWire("host-chrome-unmounted-view");
  const mountOrder = { id: "view-mount-order", visible: true, scale: 2, x: 1, y: 2, w: 30, h: 40 };
  wire.declareReply("compositionDeclare", DECLARED);
  wire.declareReply("syncSurfaces", [prepared(1, []), prepared(2, [mountOrder])]);
  wire.declareReply("presentSurfaces", [presented([mountOrder])]);
  const { surfaces, modules, mount } = await openViews(t);
  const record = (drawn) => ({ surfaces: [view("view-mount-order", { x: 1, y: 2, w: 30, h: 40 })], grabs: [], shapes: [], settled: true, drawn, requested() {}, titlebar: 40 });
  const first = await surfaces.place(record(false));
  assert.deepEqual(first, { placements: [], deferred: ["view-mount-order"] },
    "the unmounted view must be explicitly deferred without a fabricated placement");
  assert.deepEqual(wire.calls.find(({ name }) => name === "syncSurfaces").payload.surfaces, [],
    "the host declaration fence must not receive an unmounted view");
  assert.equal(names(wire).includes("compositionDeclare"), false,
    "pre-draw placement waited for a replacement mount that drawing has not started");

  // The plane draw mounts the view, whose declaration is in flight when the drawn commit starts.
  mount("view-mount-order");
  // The declaration is held until the drawn commit releases it.
  wire.holdNext("compositionDeclare");
  modules.authorizeSurface("view-mount-order");
  await drained();
  assert.deepEqual(names(wire), ["setTheme", "syncSurfaces", "compositionDeclare"], "the mounted view did not declare after the first reply");
  const secondPending = surfaces.place(record(true));
  await drained();
  assert.equal(wire.calls.filter(({ name }) => name === "syncSurfaces").length, 1,
    "the drawn view was sent while its declaration was in flight");
  wire.release();
  const second = await secondPending;
  assert.deepEqual(second, {
    placements: [{ id: "view-mount-order", visible: true, scale: 2, x: 1, y: 2, w: 30, h: 40 }], deferred: [],
  });
  assert.deepEqual(syncedViews(wire).at(-1), ["view-mount-order"], "the declared view was not sent after mount registration");
  assert.deepEqual(names(wire), ["setTheme", "syncSurfaces", "compositionDeclare", "syncSurfaces", "presentSurfaces"]);
  await wire.finish();
});

// A preparation authorizes its surfaces through the prepared listeners only after it completes, and a listener added later receives the
// current preparation. The drawn commit presents each prepared ticket once with the visibility of its preparation. A rejected
// preparation or presentation is the failure of the placing caller, which reports it, and is not reused for the next request at the
// same geometry.
test("a view preparation notifies its prepared listeners, presents each ticket once, and a rejected stage is not reused", async (t) => {
  const wire = selectPageWire("host-chrome-presentation");
  const shown = { id: "shown", visible: true, scale: 2, x: 1, y: 2, w: 3, h: 4 };
  const hidden = { id: "hidden", visible: false, x: 0, y: 0, w: 1, h: 1 };
  const both = [shown, hidden];
  wire.declareReply("compositionDeclare", DECLARED);
  wire.declareReply("syncSurfaces", [
    { result: { ticket: 1, placements: both, chrome: CHROME } },
    { error: 'surface "shown" changed its composition declaration' },
    { result: { ticket: 2, placements: both, chrome: CHROME } },
    { result: { ticket: 3, placements: both, chrome: CHROME } },
    { result: { ticket: 4, placements: both, chrome: CHROME } },
  ]);
  wire.declareReply("presentSurfaces", [
    presented(both),
    presented(both),
    { error: 'surface "shown" closed before presentation' },
    presented(both),
  ]);
  const { surfaces, modules, mount, onSurfacePrepared } = await openViews(t);
  for (const id of ["shown", "hidden"]) {
    mount(id);
    modules.authorizeSurface(id);
    await modules.waitSurfaceCompositionDeclared(id);
  }
  const record = { surfaces: [view("shown"), { ...view("hidden"), visible: false }], grabs: [], shapes: [], settled: false, drawn: false, titlebar: 40 };
  const calls = wire.calls;
  const placing = () => calls.filter(({ name }) => name === "syncSurfaces" || name === "presentSurfaces");
  const prepared = [];
  const removePrepared = onSurfacePrepared((placements) => prepared.push(placements.map(({ id }) => id)));
  try {
    const preparation = await surfaces.place(record);
    assert.deepEqual(preparation.placements.map(({ id, visible }) => [id, visible]), [["shown", true], ["hidden", false]],
      "the preparation did not keep the visibility that the host placed");
    assert.deepEqual(placing().map(({ name }) => name), ["syncSurfaces"]);
    assert.deepEqual(prepared, [["shown", "hidden"]], "the prepared listeners were not told after the preparation completed");
    const latePrepared = [];
    const removeLatePrepared = onSurfacePrepared((placements) => latePrepared.push(placements.map(({ id }) => id)));
    assert.deepEqual(latePrepared, [["shown", "hidden"]], "a listener added after the preparation did not receive it");
    removeLatePrepared();
    await surfaces.place({ ...record, drawn: true, requested() {} });
    await surfaces.place({ ...record, drawn: true, requested() {} });
    assert.deepEqual(placing().map(({ name }) => name), ["syncSurfaces", "presentSurfaces"], "a prepared ticket was presented twice");
    const presented = placing()[1].payload;
    assert.equal(presented.ticket, 1);
    assert.deepEqual(presented.placements.map(({ id, visible }) => [id, visible]), [["shown", true], ["hidden", false]],
      "the presentation did not keep the visibility of its preparation");
    for (const stage of ["syncSurfaces", "presentSurfaces"]) {
      calls.length = 0;
      const changed = { ...record, settled: stage === "syncSurfaces" };
      if (stage === "syncSurfaces") {
        await assert.rejects(surfaces.place(changed), /surface "shown" changed its composition declaration/);
      } else {
        await surfaces.place(changed);
        await assert.rejects(surfaces.place({ ...changed, drawn: true, requested() {} }), /surface "shown" closed before presentation/);
      }
      // The page log that host.js loaded relays the records of the turn; a record of the rejection would be among them.
      await (await import("../page-log.js")).flushEvents();
      assert.deepEqual(calls.flatMap((call) => recordsOf(call.name, call.payload)), [],
        `the ${stage} rejection that the placing caller received was written again`);
      calls.length = 0;
      await surfaces.place(changed);
      await surfaces.place({ ...changed, drawn: true, requested() {} });
      assert.deepEqual(placing().map(({ name }) => name), ["syncSurfaces", "presentSurfaces"],
        `the ${stage} rejection was reused for the next request at the same geometry`);
    }
  } finally {
    removePrepared();
  }
  await wire.finish();
});

test("a call without an argument is sent in its turn and returns the reply of the host", { timeout: 5000 }, async () => {
  // The resize handler of index.html reads answer.controls of this reply (applyControls), so a call that is not sent leaves no answer to read.
  const wire = selectPageWire("host-chrome-window-controls");
  wire.declareReply("windowControls", { result: { controls: { x: 13, y: 20, w: 54, h: 14 }, row: 40 } });
  const dom = new JSDOM('<div id="plane"></div>');
  globalThis.document = dom.window.document;
  const { chrome } = await import("../host.js?window-controls");
  try {
    const answer = await chrome.controls();
    assert.deepEqual(wire.calls.map(({ name }) => name), ["windowControls"], "the call without an argument was not sent");
    assert.deepEqual(answer, { controls: { x: 13, y: 20, w: 54, h: 14 }, row: 40 });
  } finally {
    dom.window.close();
  }
  await wire.finish();
});

