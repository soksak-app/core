// The captures of a new recording (docs/spec/debug.md): a new record clears the capture ownership of the previous one when the host returns
// none or fails. The host calls of the test are the page-wire case of the test (docs/spec/cases/page-wire/README.md).
import assert from "node:assert/strict";
import test from "node:test";
import { openState } from "./support/debug-state.mjs";

test("a new debug record clears previous capture ownership when the host returns none or fails", async () => {
  // The three recordings are the first one that names a capture, the second one that names none, and the third one that fails. The
  // logs folder holds the state files of the two recordings and the host files.
  const replies = {
    debugRecord: [
      { result: { path: "logs/state-2.json", captures: ["/config/logs/captures/still-main-1/window.png"] } },
      { result: { path: "logs/state-2.json" } },
      { error: "recording failed" },
    ],
    debugFiles: {
      result: [
        { path: "logs/state-1.json", size: 98, modified: 1 },
        { path: "logs/state-2.json", size: 101, modified: 1 },
        { path: "logs/host-a.stderr", size: 9, modified: 1 },
        { path: "logs/host-a.crash", size: 12, modified: 1 },
      ],
    },
  };
  const { ui, wire, close } = await openState("debug-state-ui-captures-cleared", { replies });
  try {
    assert.deepEqual(ui.debugState().captures, ["/config/logs/captures/still-main-1/window.png"]);
    ui.closeDebug();
    await ui.openDebug();
    assert.deepEqual(ui.debugState().captures, []);
    ui.closeDebug();
    await ui.openDebug();
    assert.deepEqual(ui.debugState().captures, []);
    assert.match(ui.debugState().error, /record: recording failed/);
  } finally {
    await close();
  }
  await wire.finish();
});
