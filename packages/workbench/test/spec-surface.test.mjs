// The shadow tree of a spec surface on the page (docs/spec/spec-renderer.md), the structure of spec_surface.go of mygo: the messages of
// the service apply once per frame with the reader of the protocol, the tree resolves slots, tests, switches and formats, lists are
// windowed, the node cap undoes a frame, and presses and commits run nothing while the surface is inert.
import assert from "node:assert/strict";
import test from "node:test";
import { JSDOM } from "jsdom";
import { SPEC_EMPTY_ROW, SpecDispatcher, SpecSurface, checkSpecNode, specLoadOf, specTimesOf } from "../spec-surface.js";
import { generatedSpecKinds } from "../spec-kinds.js";

const SPEC = {
  kind: "Column",
  children: [
    { kind: "statusText", expose: "probe.title", props: { text: "/title" } },
    { kind: "statusText", when: { empty: "/title" }, props: { text: { text: "/none" } } },
    { kind: "Switch", on: "/mode", cases: { a: { kind: "statusText", props: { text: "A" } } }, default: { kind: "statusText", props: { text: "other" } } },
    { kind: "statusText", props: { text: { format: "{n} items of {who}", values: { n: "/count", who: "/title" } } } },
    { kind: "chromeAct", expose: "probe.go", props: { label: "Go", icon: "settings" }, press: { command: "probe.go", params: { at: "/count" } } },
    { kind: "TextArea", expose: "probe.text", commit: { command: "probe.send", params: { to: "/title" } } },
    { kind: "List", id: "lines", item: { kind: "statusText", expose: "probe.line", props: { text: "item:/text" }, press: { command: "probe.open", params: { id: "item:/id" } } } },
  ],
};

function events() {
  const seen = [];
  return { seen, emit: (level, event, fields) => seen.push({ level, event, fields }) };
}

function mounted(spec = SPEC, options = {}) {
  const log = events();
  const surface = new SpecSurface("probe", "tab-1", spec, { events: log, ...options });
  return { surface, log };
}

function offer(surface, call, params) {
  const answers = [];
  surface.offer(call, params, (reply, error) => answers.push(error ? { error: error.message } : reply));
  return answers;
}

const STATE = { surface: "tab-1", revision: 1, state: { title: "Room", mode: "a", count: 2 },
  lists: { lines: { length: 3, from: 0, rows: [{ key: "x", value: { id: "x", text: "one" } }, { key: "y", value: { id: "y", text: "two" } }] } } };

test("messages wait for the frame, apply in order once, and answer each", () => {
  const { surface, log } = mounted();
  const first = offer(surface, "ui.state", STATE);
  const again = offer(surface, "ui.state", STATE);
  assert.deepEqual(first, [], "nothing applies before the frame");
  const frame = surface.frame();
  assert.equal(frame.applied, true);
  assert.deepEqual(first, [{ outcome: "applied", current: 1 }]);
  assert.deepEqual(again, [{ outcome: "unchanged", current: 1 }]);
  assert.equal(surface.builds, 1, "the tree builds once per frame");
  assert.deepEqual(log.seen.map((e) => e.event), ["workbench.ui.applied"]);
  surface.presented();
  surface.presented();
  assert.deepEqual(log.seen.map((e) => [e.event, e.fields.revision]), [["workbench.ui.applied", 1], ["workbench.ui.presented", 1]]);
});

test("the tree resolves pointers, literal texts, when, Switch, format and rows", () => {
  const { surface } = mounted();
  offer(surface, "ui.state", STATE);
  surface.frame();
  const [root] = surface.tree();
  const texts = root.children.filter((n) => n.kind === "statusText").map((n) => n.props.text);
  assert.deepEqual(texts, ["Room", "A", "2 items of Room"], "the when of an empty title drops its node");
  const list = root.children.find((n) => n.kind === "List");
  assert.deepEqual(list.children.map((n) => [n.kind, n.item, n.props.text]), [["statusText", "x", "one"], ["statusText", "y", "two"]]);
  assert.deepEqual(list.children[0].events.press, { command: "probe.open", params: { id: "x" }, revision: 1 });
});

test("a patch on another base answers need-state, and a reader refusal is counted by its reason", () => {
  const { surface } = mounted();
  offer(surface, "ui.state", STATE);
  surface.frame();
  const stale = offer(surface, "ui.patch", { surface: "tab-1", base: 0, revision: 2, ops: [] });
  const bad = offer(surface, "ui.patch", { surface: "tab-1" });
  const frame = surface.frame();
  assert.equal(frame.needState, true);
  assert.deepEqual(stale, [{ outcome: "need-state", current: 1 }]);
  assert.deepEqual(bad, [{ error: "view call ui.patch params must be {surface, base, revision, ops}" }]);
  assert.equal(surface.refused.shape, 1);
});

test("a tree over the node cap undoes the messages of the frame and answers each with the refusal", () => {
  const { surface } = mounted(SPEC, { caps: { nodes: 4, stateBytes: 4194304, patchOps: 4096, windowRows: 512 } });
  const answers = offer(surface, "ui.state", STATE);
  surface.frame();
  assert.equal(surface.revision, 0, "the state of before the frame stays");
  assert.match(answers[0].error, /^ui tab-1: \d+ nodes exceed the cap 4$/);
  assert.equal(surface.refused.nodes, 1);
});

test("a view of a list asks once for the rows that core does not hold and drops a reply of another range as stale", () => {
  const { surface } = mounted();
  offer(surface, "ui.state", STATE);
  surface.frame();
  surface.view("lines", 0, 3);
  const frame = surface.frame();
  assert.deepEqual(frame.rows, [{ surface: "tab-1", list: "lines", from: 0, count: 3, revision: 1 }]);
  assert.deepEqual(surface.frame().rows, [], "a window in flight is not asked again");
  const [root] = surface.tree();
  assert.equal(root.children.find((n) => n.kind === "List").children[2].kind, SPEC_EMPTY_ROW);
  const stale = offer(surface, "ui.rows.reply", { surface: "tab-1", list: "lines", revision: 1, from: 1, rows: [] });
  surface.frame();
  assert.deepEqual(stale, [{ outcome: "stale", current: 1 }]);
});

test("a commit sends the draft under valueName on its triggers, never on an Enter of a composition", () => {
  const { surface } = mounted();
  offer(surface, "ui.state", STATE);
  surface.frame();
  surface.setDraft("probe.text", "", "hello");
  assert.equal(surface.commit("probe.text", "", "enter", true), null);
  assert.deepEqual(surface.commit("probe.text", "", "enter"), { command: "probe.send", params: { to: "Room", value: "hello" }, revision: 1 });
  assert.equal(surface.draft("probe.text", ""), "hello", "the draft stays");
});

test("after the service ends the tree stays drawn and inert, a press runs nothing and records inert, and a state makes it live", () => {
  const { surface, log } = mounted();
  offer(surface, "ui.state", STATE);
  surface.frame();
  assert.deepEqual(surface.press("probe.go", "", "press"), { command: "probe.go", params: { at: 2 }, revision: 1 });
  assert.deepEqual(surface.serviceEnded(), { place: "ui probe", text: "the service of probe ended; its screens wait for it to start again" });
  assert.equal(surface.tree()[0].children[0].inert, true);
  assert.equal(surface.press("probe.go", "", "press"), null);
  assert.equal(surface.commit("probe.text", "", "blur"), null);
  assert.deepEqual(log.seen.filter((e) => e.event === "workbench.ui.inert").map((e) => e.fields), [{ surface: "tab-1", plugin: "probe" }, { surface: "tab-1", plugin: "probe" }]);
  offer(surface, "ui.state", { ...STATE, revision: 2 });
  surface.frame();
  assert.equal(surface.inert, false);
});

test("a spec with an unknown member, a when of two tests or a format of a lone brace is refused at mount", () => {
  assert.throws(() => checkSpecNode("s", { kind: "A", style: {} }), /^Error: ui s: node at  has no member style$/);
  assert.throws(() => checkSpecNode("s", { kind: "A", children: [{ kind: "B", when: { eq: [1, 1], ne: [1, 2] } }] }), /ui s: when at \/children\/0 must be one of eq, ne, in, empty, not/);
  assert.throws(() => checkSpecNode("s", { kind: "A", props: { t: { format: "{a", values: {} } } }), /ui s: format at \/props\/t has an unclosed brace/);
  assert.throws(() => checkSpecNode("s", { kind: "A", props: { t: { format: "{a}", values: {} } } }), /ui s: format at \/props\/t names no value a/);
});

test("a format of an object value is reported once and keeps its last text", () => {
  const { surface } = mounted();
  offer(surface, "ui.state", STATE);
  surface.frame();
  offer(surface, "ui.patch", { surface: "tab-1", base: 1, revision: 2, ops: [{ op: "replace", path: "/count", value: { many: true } }] });
  surface.frame();
  surface.tree();
  const texts = surface.tree()[0].children.filter((n) => n.kind === "statusText").map((n) => n.props.text);
  assert.equal(texts.at(-1), "2 items of Room");
  assert.deepEqual(surface.problems(), ["ui tab-1: format at /children/3/props/text value n is not a text, number, boolean or null"]);
});

test("the elements of Select and ChoiceGroup include their parts", () => {
  const { surface } = mounted({ kind: "Column", children: [
    { kind: "Select", expose: "probe.select", props: { options: [] } },
    { kind: "ChoiceGroup", expose: "probe.group", props: { options: [] } },
  ] });
  assert.deepEqual(surface.elements(), [
    "probe.group", "probe.group.choice", "probe.select", "probe.select.current", "probe.select.option",
  ]);
});

test("the elements of a spec and the load of its plugin", () => {
  const { surface } = mounted();
  assert.deepEqual(surface.elements(), ["probe.go", "probe.line", "probe.text", "probe.title"]);
  offer(surface, "ui.state", STATE);
  surface.frame();
  const [load] = specLoadOf([surface], () => "service", surface.now());
  assert.equal(load.plugin, "probe");
  assert.equal(load.surfaces, 1);
  assert.equal(load.appliedPerSecond, 1);
  assert.ok(load.stateBytes > 0);
});

test("the load counts per second per service process and times the last 256 applies and layouts", () => {
  let now = 1000;
  const clock = () => now;
  const one = mounted(SPEC, { clock }).surface;
  const two = new SpecSurface("probe", "tab-2", SPEC, { clock });
  offer(one, "ui.state", STATE);
  offer(one, "ui.state", STATE);
  one.frame();
  now = 1500;
  offer(two, "ui.state", { ...STATE, surface: "tab-2" });
  two.frame();
  const process = (surface) => ({ "tab-1": "svc-a", "tab-2": "svc-b" })[surface.surface];
  const [load] = specLoadOf([two, one], process, 1500);
  assert.deepEqual([load.surfaces, load.updatesPerSecond, load.appliedPerSecond], [2, 3, 2]);
  assert.deepEqual(load.processes, [
    { surfaces: ["tab-1"], updatesPerSecond: 2, appliedPerSecond: 1 },
    { surfaces: ["tab-2"], updatesPerSecond: 1, appliedPerSecond: 1 },
  ]);
  const [later] = specLoadOf([one, two], process, 2200);
  assert.deepEqual([later.updatesPerSecond, later.appliedPerSecond, later.processes[0].updatesPerSecond], [1, 1, 0]);
  assert.deepEqual(Object.keys(later), ["plugin", "processes", "surfaces", "updatesPerSecond", "appliedPerSecond", "refused", "nodes", "stateBytes", "applyMs", "layoutMs"]);
  assert.deepEqual(Object.keys(later.layoutMs), ["p50", "p95"]);
  // The last 256 of 300 samples are 45..300: p50 is the 128th (172), p95 the 244th (288), max 300.
  assert.deepEqual(specTimesOf(Array.from({ length: 300 }, (_, i) => i + 1)), { p50: 172, p95: 288, max: 300 });
  assert.deepEqual(specTimesOf([]), { p50: 0, p95: 0, max: 0 });
});

test("the dispatcher draws each kind with its generated factory, marks names, keys and presses, and reports a gap once", () => {
  const { window } = new JSDOM("<!doctype html><body></body>");
  const reports = [];
  const pressed = [];
  const dispatcher = new SpecDispatcher("page", (text) => reports.push(text), generatedSpecKinds());
  const { surface } = mounted();
  offer(surface, "ui.state", STATE);
  surface.frame();
  const ctx = { report: () => {}, press: (n) => pressed.push(n.expose), select: () => {}, draft: () => {}, commit: () => {} };
  const elements = dispatcher.draw(window.document, "tab-1", surface.tree()[0].children, ctx);
  dispatcher.draw(window.document, "tab-1", surface.tree()[0].children, ctx);
  // TextArea and List are generic kinds (docs/spec/spec-renderer.md#generic-kinds), so no kind of the spec is a gap.
  assert.deepEqual(reports, []);
  assert.equal(elements[0].dataset.expose, "probe.title");
  assert.equal(elements[0].textContent, "Room");
  const act = elements.find((el) => el.dataset.expose === "probe.go");
  act.click();
  assert.deepEqual(pressed, ["probe.go"]);
});

test("a frame reports ui.scrolled of each drawn list whose view or length changed, and keeps a ui.scroll for its drawer", () => {
  const { surface } = mounted();
  offer(surface, "ui.state", STATE);
  surface.frame();
  assert.throws(() => surface.scroll("lines", "end"), /^Error: ui tab-1: list lines is not drawn$/);
  surface.view("lines", 0, 2);
  assert.deepEqual(surface.frame().scrolled, [{ surface: "tab-1", list: "lines", first: 0, visible: 2, length: 3, atEnd: false }]);
  assert.deepEqual(surface.frame().scrolled, [], "an unchanged view is not reported again");
  surface.view("lines", 1, 2);
  assert.deepEqual(surface.frame().scrolled, [{ surface: "tab-1", list: "lines", first: 1, visible: 2, length: 3, atEnd: true }]);
  assert.throws(() => surface.scroll("lines", "middle"), /^Error: view call ui\.scroll params must be \{surface, list, to\} with to start or end$/);
  surface.scroll("lines", "start");
  assert.equal(surface.scrollRequest("lines"), "start");
  assert.equal(surface.scrollRequest("lines"), "", "the drawer takes a scroll once");
  surface.unview("lines");
  assert.deepEqual(surface.frame().scrolled, []);
  surface.view("lines", 1, 2);
  assert.equal(surface.frame().scrolled.length, 1, "a list drawn again is reported again");
});

test("core.ui.field.set sets the draft of a drawn text field only, and commits nothing", () => {
  const { surface } = mounted();
  offer(surface, "ui.state", STATE);
  surface.frame();
  surface.setField("probe.text", "", "메모");
  assert.equal(surface.draft("probe.text", ""), "메모");
  assert.throws(() => surface.setField("probe.title", "", "x"), /^Error: ui tab-1: probe.title is no drawn text field$/);
  assert.throws(() => surface.setField("probe.text", "r9", "x"), /^Error: ui tab-1: probe.text of row r9 is no drawn text field$/);
});
