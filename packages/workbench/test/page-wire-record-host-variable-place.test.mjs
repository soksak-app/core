// A host variable of the page wire names the value that the host chose in the reply of one call: appearance in the reply of appearance,
// tab-bytes in the reply of a tab state put and notices-bytes in the reply of a notices put. A recording writes every other value as
// recorded, also a value that equals the example of a host variable, and the reader refuses a host variable in another place
// (docs/spec/cases/page-wire/README.md).
import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import test from "node:test";
import { openPageWire } from "./runtime/page-wire.js";

// Runs the body with PAGE_WIRE_RECORD set to the name, or unset when the name is undefined, and restores the variable afterwards.
async function withRecord(name, body) {
  const saved = process.env.PAGE_WIRE_RECORD;
  if (name === undefined) delete process.env.PAGE_WIRE_RECORD;
  else process.env.PAGE_WIRE_RECORD = name;
  try {
    return await body();
  } finally {
    if (saved === undefined) delete process.env.PAGE_WIRE_RECORD;
    else process.env.PAGE_WIRE_RECORD = saved;
  }
}

function writeCase(directory, name, steps, variables) {
  const kase = { name, description: "A case of the host variable place test.", replay: true, ...(variables === undefined ? {} : { variables }), steps };
  writeFileSync(join(directory, `${name}.json`), `${JSON.stringify(kase, null, 2)}\n`);
}

test("a recording writes a value that equals the example of a host variable as recorded outside the reply of its call", async () => {
  const directory = mkdtempSync(join(tmpdir(), "page-wire-host-place-"));
  try {
    // The case holds the steps that the recording writes again, so each value of the recording is compared with the value of the case.
    writeCase(directory, "host-place-record", [
      { call: { name: "windowState", payload: {} } },
      { reply: { result: { x: 0, y: 2, w: 800, h: 600 } } },
      { call: { name: "workspace", payload: { kind: "tabStatePut", tab: "t", entry: { a: 1 } } } },
      { reply: { result: "$tab-bytes" } },
    ], { "tab-bytes": { type: "number", example: 2, source: "host" } });
    await withRecord("host-place-record", async () => {
      const wire = openPageWire("host-place-record", pathToFileURL(`${directory}/`));
      wire.declareReply("windowState", { result: { x: 0, y: 2, w: 800, h: 600 } });
      assert.deepEqual(await wire.call("windowState", {}), { x: 0, y: 2, w: 800, h: 600 });
      assert.equal(await wire.call("workspace", { kind: "tabStatePut", tab: "t", entry: { a: 1 } }), 2);
      await wire.finish();
    });
    const written = JSON.parse(readFileSync(join(directory, "host-place-record.json"), "utf8"));
    assert.deepEqual(written.steps[1], { reply: { result: { x: 0, y: 2, w: 800, h: 600 } } });
    assert.deepEqual(written.steps[3], { reply: { result: "$tab-bytes" } });
    assert.deepEqual(Object.keys(written.variables), ["tab-bytes"]);
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
});

test("the reader refuses a host variable outside the reply of its call", async () => {
  const directory = mkdtempSync(join(tmpdir(), "page-wire-host-place-"));
  try {
    writeCase(directory, "host-place-refused", [
      { call: { name: "windowState", payload: {} } },
      { reply: { result: { x: 0, y: "$tab-bytes", w: 800, h: 600 } } },
    ], { "tab-bytes": { type: "number", example: 2, source: "host" } });
    await withRecord(undefined, async () => {
      assert.throws(() => openPageWire("host-place-refused", pathToFileURL(`${directory}/`)), {
        message: /step 1 holds the host variable \$tab-bytes, which names only the whole result of the reply of workspace:tabStatePut/,
      });
    });
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
});
