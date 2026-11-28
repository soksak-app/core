// The run list (PAGE_WIRE_RECORD_LIST): each case that a test opens is listed as open, and each case file that a recording writes is listed
// as write. The batch recorder attributes the cases to the test files from this list, without a search of the test sources.
import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import test from "node:test";
import { openPageWire } from "./runtime/page-wire.js";

/** Runs the function with the variables set, and restores the variables afterwards. */
async function withEnv(values, run) {
  const saved = Object.fromEntries(Object.keys(values).map((key) => [key, process.env[key]]));
  Object.assign(process.env, values);
  try {
    return await run();
  } finally {
    for (const [key, value] of Object.entries(saved)) {
      if (value === undefined) delete process.env[key];
      else process.env[key] = value;
    }
  }
}

/** A case folder of one case without steps; the folder is removed by the caller. */
function caseFolder() {
  const dir = mkdtempSync(join(tmpdir(), "page-wire-list-"));
  writeFileSync(join(dir, "probe.json"), `${JSON.stringify({ name: "probe", description: "d", replay: true, steps: [] }, null, 2)}\n`);
  return { dir, url: pathToFileURL(`${dir}/`), list: join(dir, "list.txt") };
}

test("a run that records another case lists the case it opens and writes no case file", async () => {
  const { dir, url, list } = caseFolder();
  try {
    await withEnv({ PAGE_WIRE_RECORD: "other", PAGE_WIRE_RECORD_LIST: list }, () => openPageWire("probe", url).finish());
    assert.equal(readFileSync(list, "utf8"), "open probe\n");
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("a recording of the case lists its open and the write of its case file", async () => {
  const { dir, url, list } = caseFolder();
  try {
    await withEnv({ PAGE_WIRE_RECORD: "probe", PAGE_WIRE_RECORD_LIST: list }, () => openPageWire("probe", url).finish());
    assert.equal(readFileSync(list, "utf8"), "open probe\nwrite probe\n");
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("a recording of every case ('*') lists the write of each case that the test opens", async () => {
  const { dir, url, list } = caseFolder();
  try {
    await withEnv({ PAGE_WIRE_RECORD: "*", PAGE_WIRE_RECORD_LIST: list }, () => openPageWire("probe", url).finish());
    assert.equal(readFileSync(list, "utf8"), "open probe\nwrite probe\n");
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
