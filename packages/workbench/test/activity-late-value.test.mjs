// A watch can deliver a value after the page ended the follow of its status, as the end of the watch and a value that the surface
// already sent cross. The page drops such a late value: it changes no activity and no program state, shows no error and is recorded
// by the port late (docs/spec/activity.md#activity-of-a-tab, docs/spec/program-state.md#following).
import assert from "node:assert/strict";
import test from "node:test";
import { JSDOM } from "jsdom";

const dom = new JSDOM("<body></body>", { url: "https://example.test/" });
globalThis.window = dom.window;
globalThis.document = dom.window.document;

const { createActivity } = await import("../activity.js");

/** The window of one project whose one space holds the tabs in one card, in the stored form. */
const windowOf = (tabs) => [{ id: "p1", spaces: [{ id: "s1", layout: { state: { root: { card: "card-1", data: { tabs } } } } }] }];

test("a value that a watch delivers after the follow of its status ended changes no state, shows no error and is recorded as late", () => {
  // The receiver of each watch by status and tab, which stays callable after its end, as a value in flight does.
  const receivers = new Map();
  let projects = windowOf([{ id: "tab-a", plugin: "probe" }, { id: "tab-b", plugin: "probe" }]);
  let declared = ["probe.state"];
  const errors = [];
  const late = [];
  const activity = createActivity({
    observe: (name, surface, fn) => {
      receivers.set(`${name} ${surface}`, fn);
      return { stop: () => {}, leave: () => {} };
    },
    statuses: (plugin) => (plugin === "probe" ? declared : []),
    programStatus: (plugin) => (plugin === "probe" ? "probe.program" : null),
    projects: () => projects,
    changed: () => {},
    failed: (tab, text) => errors.push(["activity", tab, text]),
    programFailed: (tab, text) => errors.push(["program", tab, text]),
    publish: () => {},
    late: (tab, status) => late.push([tab, status]),
  });
  activity.sync();
  const leftState = receivers.get("probe.state tab-a");
  const leftProgram = receivers.get("probe.program tab-a");
  receivers.get("probe.state tab-b")("running");
  // tab-a leaves the layouts, and its two watches deliver a value each after their follow ended.
  projects = windowOf([{ id: "tab-b", plugin: "probe" }]);
  activity.sync();
  leftState("busy");
  leftProgram({ state: "working", pid: 7, app: null });
  // The plugin of tab-b no longer declares its activity status, and the released watch delivers a value after its end.
  const replaced = receivers.get("probe.state tab-b");
  declared = [];
  activity.sync();
  replaced("attention");
  assert.deepEqual(late, [["tab-a", "probe.state"], ["tab-a", "probe.program"], ["tab-b", "probe.state"]]);
  assert.deepEqual(errors, [], "a late value shows no error");
  assert.deepEqual(activity.state().tabs, {}, "a late value gives no activity");
  assert.deepEqual(activity.programs(), {}, "a late value gives no program state");
});
