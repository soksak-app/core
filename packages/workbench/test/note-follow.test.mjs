// The page follows each status that declares note on the surface of each tab of its window as it follows the statuses that declare
// activity, gives the note of each tab and shows the error of a refused note value at its own source (docs/spec/activity.md#note).
import assert from "node:assert/strict";
import test from "node:test";
import { createActivity } from "../activity.js";

/** The window of one project whose one space holds the tabs in one card, in the stored form. */
const windowOf = (tabs) => [{ id: "p1", spaces: [{ id: "s1", layout: { state: { root: { card: "card-1", data: { tabs } } } } }] }];

/** A watch of the statuses of each surface: send(surface, name, value) delivers a value to the follow of that status. */
function surfaces() {
  const watches = new Map();
  const ended = [];
  return {
    observe: (name, surface, fn) => {
      watches.set(`${surface} ${name}`, fn);
      return {
        stop: () => { watches.delete(`${surface} ${name}`); ended.push(["stop", surface, name]); },
        leave: () => { watches.delete(`${surface} ${name}`); ended.push(["leave", surface, name]); },
      };
    },
    send: (surface, name, value) => watches.get(`${surface} ${name}`)(value),
    watched: () => [...watches.keys()],
    ended,
  };
}

test("the note of a tab follows the statuses of its plugin that declare note, and a refused value shows its error until a valid one", () => {
  const watch = surfaces();
  let projects = windowOf([{ id: "tab-a", plugin: "probe" }, { id: "tab-b", plugin: "plain" }]);
  let changes = 0;
  const errors = [];
  const activity = createActivity({
    observe: watch.observe,
    statuses: () => [],
    noteStatuses: (plugin) => (plugin === "probe" ? ["probe.step", "probe.role"] : []),
    projects: () => projects,
    changed: () => { changes += 1; },
    failed: () => assert.fail("no status declares activity"),
    noteFailed: (tab, text) => errors.push([tab, text]),
    publish: () => {},
    late: (tab, status) => assert.fail(`a value of ${status} on ${tab} arrived after its follow ended`),
  });
  activity.sync();
  assert.deepEqual(watch.watched(), ["tab-a probe.step", "tab-a probe.role"], "a plugin without a note status is not followed");
  assert.deepEqual(activity.notes(), {});
  watch.send("tab-a", "probe.role", "리더");
  assert.deepEqual(activity.notes(), { "tab-a": "리더" }, "a later status gives the note while the first has no value");
  watch.send("tab-a", "probe.step", "2/4");
  assert.deepEqual(activity.notes(), { "tab-a": "2/4" }, "the first status in the order of the declaration gives the note");
  assert.equal(changes, 2, "each change of a note is announced once");
  watch.send("tab-a", "probe.step", 3);
  assert.deepEqual(activity.notes(), {});
  assert.deepEqual(errors, [["tab-a", "probe exposes probe.step on tab tab-a: note value 3 is not a text of 1 to 16 characters"]]);
  watch.send("tab-a", "probe.step", null);
  assert.deepEqual(activity.notes(), { "tab-a": "리더" });
  assert.deepEqual(errors.at(-1), ["tab-a", null], "a valid value withdraws the error");
  watch.send("tab-a", "probe.step", "");
  assert.equal(errors.length, 3);
  // tab-a leaves the layouts, so its follow ends with its surface, and its error is withdrawn.
  projects = windowOf([{ id: "tab-b", plugin: "plain" }]);
  activity.sync();
  assert.deepEqual(watch.ended, [["leave", "tab-a", "probe.step"], ["leave", "tab-a", "probe.role"]]);
  assert.deepEqual(errors.at(-1), ["tab-a", null]);
  assert.deepEqual(activity.notes(), {});
});

test("the plugin record of the environment lists the statuses that declare note in the order of their declaration", async () => {
  const { installEnvironment } = await import("../environment.js");
  const { plugin } = await import("../registry.js");
  const schema = { type: ["string", "null"] };
  const errors = installEnvironment({
    runtime: "runtime",
    workspace: { focus: "main", grid: { root: { card: "main", tabs: [{ plugin: "probe", title: "p" }] } } },
    sidebars: { sets: [], links: [] },
  }, { plugins: [{ id: "probe", package: "@fixture/probe", version: "0.0.1", folder: "/installed/plugin", manifest: {
    id: "probe", name: "probe", description: "검사용 표면.", maker: "soksak fixtures", mark: "p", icon: "<path/>",
    surface: { composition: { kind: "view", page: "ui/page.html" } },
    exposes: { status: [
      { name: "probe.step", description: "단계.", schema, note: true },
      { name: "probe.state", description: "상태.", schema, activity: true },
      { name: "probe.role", description: "역할.", schema, note: true },
    ] },
  } }] });
  assert.deepEqual(errors, []);
  assert.deepEqual(plugin("probe").note, ["probe.step", "probe.role"]);
  assert.deepEqual(plugin("probe").activity, ["probe.state"]);
});
