// The host of the spec surfaces of the page (docs/spec/plugin-ui.md#messages, docs/spec/spec-renderer.md), the structure of spec_host.go
// of mygo: mount and unmount with ui.mounted and ui.unmounted to a subscribed service, the view calls ui.on, ui.state, ui.patch and
// ui.rows.reply answered at the next frame, the tree drawn in the slot, workbench.ui.presented after the frame that drew it, presses and
// commits run on the service with ui {surface, revision}, and inert surfaces when the service ends. This test spawns cargo.
import assert from "node:assert/strict";
import test from "node:test";
import { JSDOM } from "jsdom";
import { readFileSync } from "node:fs";
import { layoutWasm } from "../../../scripts/layout-wasm.mjs";
import { layoutEngine } from "../layout-engine.js";
import { createSpecHost } from "../spec-host.js";

// The layout engine of the page, which places the drawn nodes; JSDOM lays out nothing, so it places them at the boxes of no size, and no
// size of a root changes.
const LAYOUT = () => layoutEngine(readFileSync(layoutWasm()));
const RESIZED = () => () => {};

const SPEC = {
  kind: "statusBar",
  children: [
    { kind: "statusText", expose: "probe.title", props: { text: "/title" } },
    { kind: "chromeAct", expose: "probe.go", props: { label: "Go", icon: "settings" }, press: { command: "probe.go", params: { at: "/count" } } },
    { kind: "TextArea", expose: "probe.text", commit: { command: "probe.send" } },
  ],
};

function harness() {
  const { window } = new JSDOM("<!doctype html><body></body>");
  const frames = [];
  const pushed = [];
  const ran = [];
  const shown = [];
  const emitted = [];
  const reports = [];
  // The host places a surface when its engine is loaded; a test that reads a placement awaits the same promise.
  const engine = LAYOUT();
  const host = createSpecHost({
    requestFrame: (run) => frames.push(run),
    emit: (level, event, fields) => emitted.push({ event, fields }),
    report: (text) => reports.push(text),
    showError: (place, text) => shown.push({ place, text }),
    runUI: (command, params, owner, caller, marks) => {
      ran.push({ command, params, owner, caller, marks });
      return Promise.resolve(null);
    },
    layout: () => engine,
    resized: RESIZED,
  });
  const slot = window.document.createElement("div");
  window.document.body.append(slot);
  const flush = () => {
    while (frames.length > 0) frames.shift()();
  };
  const push = (event, data) => pushed.push({ event, data });
  return { engine, window, host, slot, frames, flush, pushed, ran, shown, emitted, reports, push };
}

test("ui.on sends ui.mounted for each mounted surface of the plugin, and a mount after it sends its own", () => {
  const h = harness();
  h.host.mount(h.slot, { surfaceId: "tab-1", pluginId: "probe", ui: "room", spec: SPEC });
  assert.equal(h.host.call("ui.on", {}, "probe", true, h.push), null);
  assert.deepEqual(h.pushed, [{ event: "ui.mounted", data: { surface: "tab-1", ui: "room", start: null, revision: 0 } }]);
  const other = h.window.document.createElement("div");
  h.host.mount(other, { surfaceId: "tab-2", pluginId: "probe", ui: "room", spec: SPEC, start: { params: null } });
  assert.deepEqual(h.pushed.at(-1), { event: "ui.mounted", data: { surface: "tab-2", ui: "room", start: { params: null }, revision: 0 } });
  h.host.unmount("tab-2");
  assert.deepEqual(h.pushed.at(-1), { event: "ui.unmounted", data: { surface: "tab-2" } });
});

test("the calls of the protocol are served only to a service and only for a mounted surface of its plugin", async () => {
  const h = harness();
  assert.equal(h.host.call("tab.state.read", {}, "probe", true, h.push), undefined, "another call is not a call of the protocol");
  await assert.rejects(h.host.call("ui.state", { surface: "tab-1" }, "probe", false, h.push), /^Error: view call ui.state is served only to a service$/);
  await assert.rejects(h.host.call("ui.state", { surface: "tab-9" }, "probe", true, h.push), /^Error: ui tab-9: not a mounted spec surface of probe$/);
  await assert.rejects(h.host.call("ui.state", {}, "probe", true, h.push), /^Error: view call ui.state params must name a surface$/);
});

test("a state answers at the next frame, draws the tree into the slot, and is presented by the frame after it", async () => {
  const h = harness();
  h.host.mount(h.slot, { surfaceId: "tab-1", pluginId: "probe", ui: "room", spec: SPEC });
  const reply = h.host.call("ui.state", { surface: "tab-1", revision: 1, state: { title: "Room", count: 2 } }, "probe", true, h.push);
  assert.equal(h.frames.length, 1, "one frame is asked for");
  h.frames.shift()();
  assert.deepEqual(await reply, { outcome: "applied", current: 1 });
  assert.equal(h.slot.querySelector('[data-expose="probe.title"]').textContent, "Room");
  assert.deepEqual(h.emitted.map((e) => e.event), ["workbench.ui.applied"]);
  h.flush();
  assert.deepEqual(h.emitted.map((e) => [e.event, e.fields.revision]), [["workbench.ui.applied", 1], ["workbench.ui.presented", 1]]);
  assert.deepEqual(h.reports, [], "every kind of the spec has a generated component");
});

test("a press runs the command on the service with the surface as caller and the drawn revision, and a commit sends the draft", async () => {
  const h = harness();
  h.host.mount(h.slot, { surfaceId: "tab-1", pluginId: "probe", ui: "room", spec: SPEC });
  h.host.call("ui.state", { surface: "tab-1", revision: 1, state: { title: "Room", count: 2 } }, "probe", true, h.push);
  h.flush();
  h.slot.querySelector('[data-expose="probe.go"]').click();
  assert.deepEqual(h.ran, [{ command: "probe.go", params: { at: 2 }, owner: "probe", caller: "tab-1", marks: { surface: "tab-1", revision: 1 } }]);
  assert.equal(h.host.declares("probe.text"), true);
  h.host.setDraft("probe.text", "", "hi");
  assert.equal(h.host.commit("probe.text", "", "enter", false), true);
  assert.deepEqual(h.ran.at(-1), { command: "probe.send", params: { value: "hi" }, owner: "probe", caller: "tab-1", marks: { surface: "tab-1", revision: 1 } });
  await Promise.resolve();
  await Promise.resolve();
  assert.equal(h.host.draft("probe.text", ""), "", "a commit that ran clears the draft");
  const area = h.slot.querySelector('[data-expose="probe.text"]');
  area.value = "line";
  area.dispatchEvent(new h.window.Event("input"));
  const shifted = new h.window.KeyboardEvent("keydown", { key: "Enter", shiftKey: true, cancelable: true });
  area.dispatchEvent(shifted);
  assert.equal(shifted.defaultPrevented, false, "Shift+Enter breaks the line");
  assert.equal(h.ran.length, 2);
  const enter = new h.window.KeyboardEvent("keydown", { key: "Enter", cancelable: true });
  area.dispatchEvent(enter);
  assert.equal(enter.defaultPrevented, true, "Enter commits and types no newline");
  assert.deepEqual(h.ran.at(-1).params, { value: "line" });
});

test("when the service ends its surfaces stay drawn and inert, show the error once, and run nothing", () => {
  const h = harness();
  h.host.mount(h.slot, { surfaceId: "tab-1", pluginId: "probe", ui: "room", spec: SPEC });
  h.host.call("ui.on", {}, "probe", true, h.push);
  h.host.call("ui.state", { surface: "tab-1", revision: 1, state: { title: "Room", count: 2 } }, "probe", true, h.push);
  h.flush();
  h.host.serviceEnded("probe");
  h.flush();
  assert.deepEqual(h.shown, [{ place: "ui probe", text: "the service of probe ended; its screens wait for it to start again" }]);
  const act = h.slot.querySelector('[data-expose="probe.go"]');
  assert.equal(act.dataset.inert, "true");
  act.click();
  assert.deepEqual(h.ran, []);
  assert.deepEqual(h.emitted.filter((e) => e.event === "workbench.ui.inert").map((e) => e.fields), [{ surface: "tab-1", plugin: "probe" }]);
  h.host.serviceEnded("probe");
  assert.equal(h.shown.length, 1, "an end of a service that serves no live surface shows nothing again");
  h.host.mount(h.window.document.createElement("div"), { surfaceId: "tab-2", pluginId: "probe", ui: "room", spec: SPEC });
  assert.equal(h.pushed.filter((p) => p.data.surface === "tab-2").length, 0, "the ended service is no longer subscribed");
});

test("a spec that the renderer refuses is the error of the mount", () => {
  const h = harness();
  assert.throws(() => h.host.mount(h.slot, { surfaceId: "tab-1", pluginId: "probe", ui: "room", spec: { kind: "A", style: 1 } }), /ui tab-1: node at  has no member style/);
  assert.equal(h.host.mounted("tab-1"), false);
});

test("the elapsed texts of a window tick through one timer of the host, armed at the next change of a label and none while none is drawn", () => {
  const { window } = new JSDOM("<!doctype html><body></body>");
  const frames = [];
  const timers = [];
  let clock = 6200;
  const host = createSpecHost({
    requestFrame: (run) => frames.push(run),
    emit: () => {},
    report: () => {},
    showError: () => {},
    runUI: () => Promise.resolve(null),
    now: () => clock,
    layout: LAYOUT,
    resized: RESIZED,
    after: (ms, run) => {
      const timer = { ms, run, live: true };
      timers.push(timer);
      return () => {
        timer.live = false;
      };
    },
  });
  const flush = () => {
    while (frames.length > 0) frames.shift()();
  };
  const live = () => timers.filter((timer) => timer.live);
  const fire = () => {
    const [timer] = live();
    clock += timer.ms;
    timer.live = false;
    timer.run();
    flush();
  };
  const slot = window.document.createElement("div");
  window.document.body.append(slot);
  const spec = { kind: "Column", children: [
    { kind: "ElapsedText", expose: "probe.a", when: { eq: ["/shown", true] }, props: { start: "/a", prefix: "a · " } },
    { kind: "ElapsedText", expose: "probe.b", when: { eq: ["/shown", true] }, props: { start: "/b", prefix: "b · " } },
    { kind: "ElapsedText", expose: "probe.idle", props: { start: null, prefix: "idle" } },
  ] };
  host.mount(slot, { surfaceId: "tab-1", pluginId: "probe", ui: "room", spec });
  host.call("ui.state", { surface: "tab-1", revision: 1, state: { shown: true, a: 1000, b: 1500 } }, "probe", true, () => {});
  flush();
  const text = (name) => slot.querySelector(`[data-expose="${name}"]`)?.textContent;
  assert.deepEqual([text("probe.a"), text("probe.b"), text("probe.idle")], ["a · 5s", "b · 4s", "idle"]);
  assert.deepEqual(live().map((timer) => timer.ms), [300], "one timer, at the next change of any label (b at 6500)");
  fire();
  assert.deepEqual([text("probe.a"), text("probe.b")], ["a · 5s", "b · 5s"]);
  assert.deepEqual(live().map((timer) => timer.ms), [500], "one timer again, at the next change (a at 7000)");
  fire();
  assert.deepEqual([text("probe.a"), text("probe.b")], ["a · 6s", "b · 5s"]);
  assert.equal(live().length, 1);
  host.call("ui.patch", { surface: "tab-1", base: 1, revision: 2, ops: [{ op: "replace", path: "/shown", value: false }] }, "probe", true, () => {});
  flush();
  assert.equal(text("probe.a"), undefined);
  assert.equal(text("probe.idle"), "idle");
  assert.equal(live().length, 0, "no timer while no elapsed text has a start");
});

test("ui.scroll is served for a drawn list of a mounted surface of the service, and each frame pushes ui.scrolled", async () => {
  const h = harness();
  const spec = { kind: "List", id: "lines", item: { kind: "statusText", props: { text: "item:/text" } } };
  h.host.mount(h.slot, { surfaceId: "tab-1", pluginId: "probe", ui: "room", spec });
  h.host.call("ui.on", {}, "probe", true, h.push);
  await assert.rejects(h.host.call("ui.scroll", { surface: "tab-1", list: "lines", to: "end" }, "probe", false, h.push),
    /^Error: view call ui.scroll is served only to a service$/);
  await assert.rejects(h.host.call("ui.scroll", { surface: "tab-9", list: "lines", to: "end" }, "probe", true, h.push),
    /^Error: ui tab-9: not a mounted spec surface of probe$/);
  await assert.rejects(h.host.call("ui.scroll", { surface: "tab-1", list: "lines", to: "end", more: 1 }, "probe", true, h.push),
    /^Error: view call ui.scroll params must be \{surface, list, to\} with to start or end$/);
  await assert.rejects(h.host.call("ui.scroll", { surface: "tab-1", list: "lines", to: "end" }, "probe", true, h.push),
    /^Error: ui tab-1: list lines is not drawn$/);
  h.host.call("ui.state", { surface: "tab-1", revision: 1, state: {}, lists: { lines: { length: 1, from: 0, rows: [{ key: "a", value: { text: "a" } }] } } },
    "probe", true, h.push);
  h.flush();
  h.host.view("tab-1", "lines", 0, 1);
  h.flush();
  assert.deepEqual(h.pushed.at(-1), { event: "ui.scrolled", data: { surface: "tab-1", list: "lines", first: 0, visible: 1, length: 1, atEnd: true } });
  assert.equal(await h.host.call("ui.scroll", { surface: "tab-1", list: "lines", to: "end" }, "probe", true, h.push), null);
  assert.equal(h.host.scrollRequest("tab-1", "lines"), "end");
});

test("a drawn List reports its view, which pushes ui.scrolled, takes the ui.scroll of the service and forgets its view when not drawn", async () => {
  const h = harness();
  const spec = { kind: "List", id: "lines", stick: "end", when: { eq: ["/show", true] }, item: { kind: "Text", props: { text: "item:/text" } } };
  h.host.mount(h.slot, { surfaceId: "tab-1", pluginId: "probe", ui: "room", spec });
  h.host.call("ui.on", {}, "probe", true, h.push);
  const rows = ["a", "b", "c"].map((key) => ({ key, value: { text: key } }));
  h.host.call("ui.state", { surface: "tab-1", revision: 1, state: { show: true }, lists: { lines: { length: 3, from: 0, rows } } }, "probe", true, h.push);
  h.flush();
  // Each row of the window is drawn in a row of the generated list box, inside the scroller of the list.
  const box = h.slot.querySelector(".spec-list");
  assert.ok(box !== null, "the list box");
  assert.equal(box.querySelectorAll(".spec-list__row").length, 3);
  h.flush();
  // The page lays nothing out here: no row height is known, so the view is the drawn rows.
  assert.deepEqual(h.pushed.filter((each) => each.event === "ui.scrolled").at(-1),
    { event: "ui.scrolled", data: { surface: "tab-1", list: "lines", first: 0, visible: 3, length: 3, atEnd: true } });
  assert.equal(await h.host.call("ui.scroll", { surface: "tab-1", list: "lines", to: "start" }, "probe", true, h.push), null);
  h.flush();
  assert.equal(h.host.scrollRequest("tab-1", "lines"), "", "the drawer took the scroll");
  h.host.call("ui.state", { surface: "tab-1", revision: 2, state: { show: false }, lists: { lines: { length: 3, from: 0, rows } } }, "probe", true, h.push);
  h.flush();
  await assert.rejects(h.host.call("ui.scroll", { surface: "tab-1", list: "lines", to: "end" }, "probe", true, h.push),
    /^Error: ui tab-1: list lines is not drawn$/);
});

// Core registers the elements of a spec surface from the expose names of its drawn tree and answers their requests itself
// (docs/spec/plugin-ui.md#elements-and-statuses-of-a-spec-surface), so the host gives the drawn elements of a name on a surface (#F2181).
test("the drawn elements of a name are those of the requested spec surface, or of the first surface that declares it, with its inert state", () => {
  const h = harness();
  h.host.mount(h.slot, { surfaceId: "tab-1", pluginId: "probe", ui: "room", spec: SPEC });
  const other = h.window.document.createElement("div");
  h.window.document.body.append(other);
  h.host.mount(other, { surfaceId: "tab-2", pluginId: "probe", ui: "room", spec: SPEC });
  h.host.call("ui.state", { surface: "tab-1", revision: 1, state: { title: "One", count: 1 } }, "probe", true, h.push);
  h.host.call("ui.state", { surface: "tab-2", revision: 1, state: { title: "Two", count: 2 } }, "probe", true, h.push);
  h.flush();
  const two = h.host.elementsOf("probe.title", "tab-2");
  assert.deepEqual([two.surface, two.plugin, two.inert, two.elements.map((el) => el.textContent)], ["tab-2", "probe", false, ["Two"]]);
  assert.deepEqual(h.host.elementsOf("probe.title").elements.map((el) => el.textContent), ["One"], "without a surface the first mounted surface answers");
  assert.equal(h.host.elementsOf("probe.title", "tab-9"), null, "a surface that is no mounted spec surface has none");
  assert.equal(h.host.elementsOf("probe.other", "tab-1"), null, "a name that the spec does not declare has none");
  h.host.serviceEnded("probe");
  assert.equal(h.host.elementsOf("probe.go", "tab-1").inert, true, "the elements of a surface whose service ended are inert");
});

// A Select is one element of its name, the box, as mygo and gpuikit draw it: the wrap that holds the box and its list carries no name
// (#F2181). The r15 room of tauriv2 and wailsv3 answered element rect of the group select at index 0 and 1 with the same box.
test("a Select of a spec surface draws its name on the box alone", () => {
  const h = harness();
  const spec = { kind: "Select", expose: "probe.group", props: { options: [{ value: "a", label: "A" }], now: "a" },
    select: { command: "probe.set", params: {} } };
  h.host.mount(h.slot, { surfaceId: "tab-1", pluginId: "probe", ui: "room", spec });
  h.host.call("ui.state", { surface: "tab-1", revision: 1, state: {} }, "probe", true, h.push);
  h.flush();
  const named = [...h.slot.querySelectorAll('[data-expose="probe.group"]')];
  assert.deepEqual(named.map((el) => el.className), ["spec-select"], "the select draws its name on more than its box");
  assert.equal(h.host.elementsOf("probe.group", "tab-1").elements.length, 1);
});

test("a redraw waits for the end of a composition and keeps the selection of the focused field", () => {
  const h = harness();
  h.host.mount(h.slot, { surfaceId: "tab-1", pluginId: "probe", ui: "room", spec: SPEC });
  const state = (revision, title) => {
    h.host.call("ui.state", { surface: "tab-1", revision, state: { title, count: 2 } }, "probe", true, h.push);
    h.flush();
  };
  state(1, "Room");
  const field = () => h.slot.querySelector('[data-expose="probe.text"]');
  const first = field();
  first.focus();
  first.value = "typed";
  first.dispatchEvent(new h.window.Event("input", { bubbles: true }));
  first.setSelectionRange(2, 3);
  first.dispatchEvent(new h.window.Event("compositionstart", { bubbles: true }));
  state(2, "Other");
  assert.equal(field(), first, "the field stays while the input method composes");
  first.dispatchEvent(new h.window.Event("compositionend", { bubbles: true }));
  h.flush();
  assert.notEqual(field(), first, "the draw that waited runs after the composition");
  assert.equal(field().value, "typed");
  assert.deepEqual([field().selectionStart, field().selectionEnd], [2, 3]);
});

test("core.ui.layout gives the last input of the engine and its refusal, which the host reports", async () => {
  const h = harness();
  assert.deepEqual(h.host.layout(), [], "a surface that is not drawn has no placement");
  h.host.mount(h.slot, { surfaceId: "tab-1", pluginId: "probe", ui: "room", spec: SPEC });
  h.host.call("ui.on", {}, "probe", true, h.push);
  h.host.call("ui.state", { surface: "tab-1", revision: 1, state: { title: "room", count: 1 } }, "probe", true, h.push);
  h.flush();
  const solver = await h.engine;
  const [placement, ...more] = h.host.layout();
  assert.equal(more.length, 0);
  assert.equal(placement.surface, "tab-1");
  assert.deepEqual(Object.keys(placement.input), ["drawn", "seat", "lengths", "measure", "heights"]);
  // JSDOM has no style sheet, so the document gives no token a length and the engine refuses the tree.
  assert.match(placement.answer.error, /the length .* is not given$/);
  assert.deepEqual(solver.solve(placement.input), placement.answer, "the engine answers the recorded input the same again");
  assert.deepEqual(h.reports, [`ui tab-1: ${placement.answer.error}`]);
});
