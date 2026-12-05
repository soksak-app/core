// The errors of the state view (docs/spec/debug.md): a state file that is not a state, a comparison without a shown state, and a file that is
// not a state file are errors that the view shows through the notice path and writes to the application log.
// The host calls of the test are the page-wire case of the test (docs/spec/cases/page-wire/README.md).
import assert from "node:assert/strict";
import test from "node:test";
import { openState, shownText } from "./support/debug-state.mjs";

test("a state file that is not a state or a comparison without a shown state is an error that is shown", async () => {
  // The logs folder holds three state files and host files. The host reads the two files that the test shows: state-3 holds the array [1],
  // which is not a state object, and state-1 holds a state object.
  const replies = {
    debugRecord: { result: { path: "logs/state-2.json" } },
    debugFiles: {
      result: [
        { path: "logs/state-1.json", size: 98, modified: 1 },
        { path: "logs/state-2.json", size: 101, modified: 1 },
        { path: "logs/host-a.stderr", size: 9, modified: 1 },
        { path: "logs/host-a.crash", size: 12, modified: 1 },
        { path: "logs/state-3.json", size: 3, modified: 1 },
      ],
    },
    debugRead: [
      { result: { path: "logs/state-3.json", size: 3, truncated: false, kind: "text", text: "[1]" } },
      {
        result: {
          path: "logs/state-1.json",
          size: 98,
          truncated: false,
          kind: "text",
          text: '{"time":"t","host":"tauriv2","versions":{"core":"0.0.10","os":"26.1","installed":{}},"windows":[],"workbench":{"modal":null}}',
        },
      },
    ],
  };
  const { ui, wire, calls, flushEvents, close } = await openState("debug-state-ui-errors", { replies });
  try {
    await assert.rejects(ui.compareDebugState("logs/state-2.json"), /the debug state is not shown/);
    await assert.rejects(ui.showDebugState("logs/state-3.json"), /logs\/state-3\.json: not a state object: \[1\]/);
    assert.notEqual(shownText(), null, "the failure is shown as an error notice");
    assert.match(shownText(), /^state: logs\/state-3\.json: not a state object/);
    // The error record leaves in a batch of the page log, after the ordered calls of the view.
    await calls();
    await flushEvents();
    await assert.rejects(ui.showDebugState("logs/host-a.stderr"), /logs\/host-a\.stderr is not a state file/);
    await ui.showDebugState("logs/state-1.json");
    await assert.rejects(ui.compareDebugState("logs/state-9.json"), /logs\/state-9\.json is not a state file/);
  } finally {
    await close();
  }
  await wire.finish();
});
