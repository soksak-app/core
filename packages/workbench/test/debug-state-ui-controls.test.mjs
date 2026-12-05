// The bound controls of the state view (docs/spec/exposure.md): every interactive element points to a declared command and has an element
// name. The host calls of the test are the page-wire case of the test (docs/spec/cases/page-wire/README.md).
import assert from "node:assert/strict";
import test from "node:test";
import { openState } from "./support/debug-state.mjs";

test("every interactive element of the state view points to a declared command and has an element name", async () => {
  // The logs folder holds two state files; the test shows the first one, which the host reads with its text.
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
    debugRead: {
      result: {
        path: "logs/state-1.json",
        size: 98,
        truncated: false,
        kind: "text",
        text: '{"time":"t","host":"tauriv2","versions":{"core":"0.0.10","os":"26.1","installed":{}},"windows":[],"workbench":{"modal":null}}',
      },
    },
  };
  const { ui, wire, close } = await openState("debug-state-ui-controls", { replies });
  try {
    await ui.showDebugState("logs/state-1.json");
    const controls = [...document.querySelectorAll(".dbg-card button, .dbg-card input, .dbg-card select")];
    assert.ok(controls.some((el) => el.dataset.command === "core.debug.state.compare"));
    for (const el of controls) {
      assert.ok(el.dataset.command, `${el.outerHTML} has no command`);
      assert.ok(el.dataset.expose, `${el.outerHTML} has no element name`);
    }
  } finally {
    await close();
  }
  await wire.finish();
});
