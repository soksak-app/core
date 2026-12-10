// The replies that a recording answers without a case reply: appearance is a value the host chooses, so the case names it by the host
// variable appearance, and tabState follows the document of tab-state.json that the recording's own puts wrote
// (docs/spec/cases/page-wire/README.md, Reader semantics).
import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import test, { afterEach } from "node:test";
import { closeOpenWires, openPageWire } from "./runtime/page-wire.js";

afterEach(() => closeOpenWires());

test("a recording names appearance by its host variable and answers tabState from the puts it wrote", async () => {
  const directory = mkdtempSync(join(tmpdir(), "page-wire-known-replies-"));
  const saved = process.env.PAGE_WIRE_RECORD;
  try {
    writeFileSync(join(directory, "known-replies.json"), `${JSON.stringify({ name: "known-replies", description: "A case of the known replies test.", replay: false, reason: "A test case.", steps: [] }, null, 2)}\n`);
    process.env.PAGE_WIRE_RECORD = "known-replies";
    const wire = openPageWire("known-replies", pathToFileURL(`${directory}/`));
    await wire.call("appearance");
    assert.equal(await wire.call("workspace", { kind: "tabState" }), null);
    await wire.call("workspace", { kind: "tabStatePut", tab: "tab-one", entry: { x: 1 } });
    assert.deepEqual(await wire.call("workspace", { kind: "tabState" }), { format: 1, tabs: { "tab-one": { x: 1 } } });
    await wire.finish();
    const written = JSON.parse(readFileSync(join(directory, "known-replies.json"), "utf8"));
    assert.deepEqual(written.steps.filter((step) => "reply" in step).map((step) => step.reply), [
      { result: "$appearance" },
      { result: null },
      { result: "$tab-bytes" },
      { result: { format: 1, tabs: { "tab-one": { x: 1 } } } },
    ]);
    assert.equal(written.variables.appearance.type, "object");
    assert.equal(written.variables["tab-bytes"].type, "number");
  } finally {
    if (saved === undefined) delete process.env.PAGE_WIRE_RECORD;
    else process.env.PAGE_WIRE_RECORD = saved;
    rmSync(directory, { recursive: true, force: true });
  }
});

test("a recording answers tabSessions and tabSession from the tab sessions that its own puts wrote, as workspace.go lists them", async () => {
  const directory = mkdtempSync(join(tmpdir(), "page-wire-known-replies-"));
  const saved = process.env.PAGE_WIRE_RECORD;
  try {
    writeFileSync(join(directory, "known-sessions.json"), `${JSON.stringify({ name: "known-sessions", description: "A case of the known replies test.", replay: false, reason: "A test case.", steps: [] }, null, 2)}\n`);
    process.env.PAGE_WIRE_RECORD = "known-sessions";
    const wire = openPageWire("known-sessions", pathToFileURL(`${directory}/`));
    assert.deepEqual(await wire.call("workspace", { kind: "tabSessions" }), []);
    await wire.call("workspace", { kind: "tabSessionPut", tab: "tab-b", regions: { main: { session: "s-b" } } });
    await wire.call("workspace", { kind: "tabSessionPut", tab: "tab-a", regions: { main: { session: "s-a" } } });
    assert.deepEqual(await wire.call("workspace", { kind: "tabSessions" }), ["tab-a", "tab-b"]);
    assert.deepEqual(await wire.call("workspace", { kind: "tabSession", tab: "tab-a" }), { main: { session: "s-a" } });
    await wire.call("workspace", { kind: "tabSessionPut", tab: "tab-b", regions: null });
    assert.deepEqual(await wire.call("workspace", { kind: "tabSessions" }), ["tab-a"]);
    assert.equal(await wire.call("workspace", { kind: "tabSession", tab: "tab-b" }), null);
    await wire.finish();
  } finally {
    if (saved === undefined) delete process.env.PAGE_WIRE_RECORD;
    else process.env.PAGE_WIRE_RECORD = saved;
    rmSync(directory, { recursive: true, force: true });
  }
});

test("a recording answers tabFiles with no folder and the removal and the move of a folder with null, as workspace.go answers them", async () => {
  const directory = mkdtempSync(join(tmpdir(), "page-wire-known-replies-"));
  const saved = process.env.PAGE_WIRE_RECORD;
  try {
    writeFileSync(join(directory, "known-tab-files.json"), `${JSON.stringify({ name: "known-tab-files", description: "A case of the known replies test.", replay: false, reason: "A test case.", steps: [] }, null, 2)}\n`);
    process.env.PAGE_WIRE_RECORD = "known-tab-files";
    const wire = openPageWire("known-tab-files", pathToFileURL(`${directory}/`));
    // A recording writes no tab file, so the listing of its host holds no folder (docs/spec/projects.md#persistence).
    assert.deepEqual(await wire.call("workspace", { kind: "tabFiles" }), []);
    assert.equal(await wire.call("workspace", { kind: "tabFilesRemove", tab: "tab-a" }), null);
    assert.equal(await wire.call("workspace", { kind: "tabFilesMove", tab: "dialog/main/notes/@modal-1", to: "tab-a" }), null);
    await wire.finish();
  } finally {
    if (saved === undefined) delete process.env.PAGE_WIRE_RECORD;
    else process.env.PAGE_WIRE_RECORD = saved;
    rmSync(directory, { recursive: true, force: true });
  }
});
