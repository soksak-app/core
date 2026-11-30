// The host sends plugins-folders-changed when the count of the plugin folders changes, and the window reads the plugin state again, so
// the state that it shows holds the new count (docs/spec/installation.md#plugin-operations-in-the-application).
import assert from "node:assert/strict";
import { test } from "node:test";
import { selectPageWire } from "@soksak/runtime";

// The case is selected before the workbench modules are imported, because the page reads the host when it imports them.
const wire = selectPageWire("installed-plugins-folders-changed");
// Each read of the state answers with the folder count of the notice before it.
const state = (folders) => ({ result: { registry: null, index: null, installed: { plugins: {}, sidecars: {} }, folders } });
wire.declareReply("pluginsState", [state(1), state(0)]);
const { followFolderChanges, onPluginOperations, pluginOperations } = await import("../installed-plugins.js");

// The calls of the page to the host, without the log calls that carry its records.
const hostCalls = () => wire.calls.filter(({ name }) => name !== "log").map(({ name }) => name);
// The folder counts of the states that the page reported, in their order; each read of the state reports once.
const reported = [];
let reportedNext = () => {};
onPluginOperations(() => { reported.push(pluginOperations.state()?.folders); reportedNext(); });
// Resolves at the next report of the plugin operations.
const nextReport = () => new Promise((resolve) => { reportedNext = resolve; });

test("each plugins-folders-changed notice reads the plugin state again, which holds the new folder count", async () => {
  followFolderChanges();
  assert.deepEqual(hostCalls(), [], "the state was read before the folders changed");
  let report = nextReport();
  wire.deliverNotice({ event: "plugins-folders-changed", payload: { folders: 1 } });
  await report;
  assert.deepEqual(hostCalls(), ["pluginsState"]);
  report = nextReport();
  wire.deliverNotice({ event: "plugins-folders-changed", payload: { folders: 0 } });
  await report;
  assert.deepEqual(hostCalls(), ["pluginsState", "pluginsState"]);
  assert.deepEqual(reported, [1, 0], "the state that the page holds does not follow the folder count");
  await wire.finish();
});
