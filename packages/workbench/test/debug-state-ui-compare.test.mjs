// The state view of the debug view (docs/spec/debug.md): a state file is shown as a tree, and two state files are compared line by line.
// The host calls of the test are the page-wire case of the test (docs/spec/cases/page-wire/README.md).
import assert from "node:assert/strict";
import test from "node:test";
import { diffText, linesText, openState } from "./support/debug-state.mjs";

test("a state file is shown as a tree and two state files are compared", async () => {
  // The logs folder holds the two state files that the test shows and compares; each file is read once, in the order of the test.
  const replies = {
    debugRecord: { result: { path: "logs/state-2.json" } },
    debugFiles: {
      result: [
        { path: "logs/state-1.json", size: 98, modified: 1 },
        { path: "logs/state-2.json", size: 101, modified: 1 },
        { path: "logs/host-a.stderr", size: 9, modified: 1 },
        { path: "logs/host-a.crash", size: 12, modified: 1 },
      ],
    },
    debugRead: [
      {
        result: {
          path: "logs/state-1.json",
          size: 98,
          truncated: false,
          kind: "text",
          text: '{"time":"t","host":"tauriv2","versions":{"core":"0.0.10","os":"26.1","installed":{}},"windows":[],"workbench":{"modal":null}}',
        },
      },
      {
        result: {
          path: "logs/state-2.json",
          size: 101,
          truncated: false,
          kind: "text",
          text: '{"time":"t","host":"tauriv2","versions":{"core":"0.0.11","os":"26.1","installed":{}},"windows":[],"workbench":{"modal":"debug"}}',
        },
      },
    ],
  };
  const { ui, wire, close } = await openState("debug-state-ui-compare", { replies });
  try {
    await ui.showDebugState("logs/state-1.json");
    assert.ok(linesText().some((line) => line.endsWith('core: "0.0.10"')));
    assert.deepEqual(ui.debugState().state, { path: "logs/state-1.json", lines: 9, with: null, differences: 0 });
    assert.equal(ui.debugState().viewing, null);
    await ui.compareDebugState("logs/state-2.json");
    assert.deepEqual(diffText(), ['versions.core: "0.0.10" -> "0.0.11"', 'workbench.modal: null -> "debug"']);
    assert.deepEqual(ui.debugState().state, { path: "logs/state-1.json", lines: 9, with: "logs/state-2.json", differences: 2 });
    const select = document.querySelector('[data-expose="core.debug.state.with"]');
    assert.equal(select.dataset.command, "core.debug.state.compare");
    assert.equal(select.dataset.value, "with");
    // The options are the list of the select, which its box opens and closes.
    select.click();
    assert.deepEqual([...document.querySelectorAll('[data-expose="core.debug.option"]')].map((option) => option.textContent), ["비교 안 함", "logs/state-2.json"]);
    select.click();
    await ui.compareDebugState("");
    assert.equal(ui.debugState().state.with, null);
    assert.deepEqual(diffText(), []);
    ui.listDebugFiles();
    assert.equal(ui.debugState().state, null);
  } finally {
    await close();
  }
  await wire.finish();
});
