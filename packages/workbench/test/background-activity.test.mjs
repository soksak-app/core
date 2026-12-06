// A tab that holds a background session has no mounted surface, so no status of its plugin gives its activity; the sidecar of the
// session reports it with the event activity, which the window takes as the activity of the tab, of its card, its space and its project
// until the surface of the tab mounts (docs/spec/activity.md#activity-of-a-tab). The shared cases of docs/spec/cases/activity.json give
// the activity of each value of the event, which the Go workbench of packages/workbench-mygo meets too.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import { selectPageWire } from "@soksak/runtime";

const dom = new JSDOM("<body></body>", { url: "https://example.test/" });
globalThis.window = dom.window;
globalThis.document = dom.window.document;

const imports = selectPageWire("exposure-none-background-activity");
const { backgroundActivity, createActivity } = await import("../activity.js");
await imports.finish();

const table = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/activity.json", import.meta.url), "utf8"));

for (const kase of table.backgrounds) {
  test(`activity of a background session: ${kase.name}`, { timeout: 5000 }, () => {
    assert.deepEqual(backgroundActivity(kase.sidecar, kase.tab, kase.value), kase.returns);
  });
}

test("the activity of a background session is the activity of its hidden tab, its card, its space and its project", { timeout: 5000 }, () => {
  const projects = [{ id: "p1", spaces: [{ id: "s1", layout: { state: { root: { card: "card-1", data: { tabs: [
    { id: "tab-a", plugin: "term" }, { id: "tab-b", plugin: "term" }] } } } } }] }];
  const background = new Map();
  const published = [];
  let changes = 0;
  const activity = createActivity({
    observe: () => assert.fail("a plugin without activity statuses is not watched"),
    statuses: () => [],
    background: () => background,
    projects: () => projects,
    changed: () => { changes += 1; },
    failed: () => assert.fail("a background activity shows no error of a status"),
    publish: (id, spaces) => published.push([id, spaces]),
    late: (tab, status) => assert.fail(`a value of ${status} on ${tab} arrived after its follow ended`),
  });
  activity.sync();
  assert.deepEqual(activity.state(), { spaces: {}, tabs: {} });
  background.set("tab-b", "attention");
  activity.refresh();
  const attention = { s1: { activity: "attention", cards: { "card-1": "attention" }, groups: {} } };
  assert.deepEqual(activity.state(), { spaces: { p1: attention }, tabs: { "tab-b": "attention" } });
  assert.deepEqual(published, [["p1", attention]]);
  assert.equal(changes, 1);
  // A tab outside the layouts gives no activity, and the end of the session withdraws the activity of the tab.
  background.set("tab-z", "running");
  background.delete("tab-b");
  activity.refresh();
  assert.deepEqual(activity.state(), { spaces: {}, tabs: {} });
  assert.deepEqual(published, [["p1", attention], ["p1", {}]]);
});
