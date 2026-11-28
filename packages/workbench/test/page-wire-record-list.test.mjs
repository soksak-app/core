// The run list (PAGE_WIRE_RECORD_LIST): each case file that a test opens is listed as open <path>, each case file that a recording writes
// as write <path>, and each case that a recording leaves unwritten because its wire recorded no call as skip <path>. The path is the case
// file itself, so the batch recorder attributes a case to the test files by its folder, without a search of the test sources.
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

// One step pair that the page sends: a call of ping and its reply.
const PING = [{ call: { name: "ping", payload: {} } }, { reply: { result: "pong" } }];

/** A case folder of one case named probe with the steps; the folder is removed by the caller. */
function caseFolder(steps = []) {
  const dir = mkdtempSync(join(tmpdir(), "page-wire-list-"));
  const file = join(dir, "probe.json");
  writeFileSync(file, `${JSON.stringify({ name: "probe", description: "d", replay: true, steps }, null, 2)}\n`);
  return { dir, file, url: pathToFileURL(`${dir}/`), list: join(dir, "list.txt") };
}

test("a run that records another case lists the case file it opens and writes no case file", async () => {
  const { dir, file, url, list } = caseFolder();
  try {
    await withEnv({ PAGE_WIRE_RECORD: "other", PAGE_WIRE_RECORD_LIST: list }, () => openPageWire("probe", url).finish());
    assert.equal(readFileSync(list, "utf8"), `open ${file}\n`);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("a recording of the case lists its open and the write of its case file, with the calls that the test drives", async () => {
  const { dir, file, url, list } = caseFolder(PING);
  try {
    await withEnv({ PAGE_WIRE_RECORD: "probe", PAGE_WIRE_RECORD_LIST: list }, async () => {
      const wire = openPageWire("probe", url);
      wire.declareReply("ping", { result: "pong" });
      assert.equal(await wire.call("ping", {}), "pong");
      await wire.finish();
    });
    assert.equal(readFileSync(list, "utf8"), `open ${file}\nwrite ${file}\n`);
    assert.deepEqual(JSON.parse(readFileSync(file, "utf8")).steps, PING);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("a recording of every case ('*') writes each case that the test opens with the calls that it drives", async () => {
  const { dir, file, url, list } = caseFolder(PING);
  try {
    await withEnv({ PAGE_WIRE_RECORD: "*", PAGE_WIRE_RECORD_LIST: list }, async () => {
      const wire = openPageWire("probe", url);
      wire.declareReply("ping", { result: "pong" });
      assert.equal(await wire.call("ping", {}), "pong");
      await wire.finish();
    });
    assert.equal(readFileSync(list, "utf8"), `open ${file}\nwrite ${file}\n`);
    assert.deepEqual(JSON.parse(readFileSync(file, "utf8")).steps, PING);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("a recording whose test drives no call of the case writes no case file and lists it as skip", async () => {
  const { dir, file, url, list } = caseFolder(PING);
  const before = readFileSync(file, "utf8");
  try {
    await withEnv({ PAGE_WIRE_RECORD: "*", PAGE_WIRE_RECORD_LIST: list }, () => openPageWire("probe", url).finish());
    assert.equal(readFileSync(list, "utf8"), `open ${file}\nskip ${file}\n`);
    assert.equal(readFileSync(file, "utf8"), before, "the case keeps the steps that HEAD holds");
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("a recording answers the calls of a key with a declared sequence in the order of its replies", async () => {
  const { dir, url } = caseFolder(PING);
  try {
    await withEnv({ PAGE_WIRE_RECORD: "probe" }, async () => {
      const wire = openPageWire("probe", url);
      wire.declareReply("ping", [{ result: "first" }, { result: "second" }]);
      assert.equal(await wire.call("ping", {}), "first");
      assert.equal(await wire.call("ping", {}), "second");
      await wire.finish();
    });
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("a recording that the file ends without finishing is written when the file ends", async () => {
  const { closeOpenRecordings } = await import("./runtime/page-wire.js");
  const { dir, file, url, list } = caseFolder(PING);
  try {
    await withEnv({ PAGE_WIRE_RECORD: "probe", PAGE_WIRE_RECORD_LIST: list }, async () => {
      const wire = openPageWire("probe", url);
      wire.declareReply("ping", { result: "pong" });
      assert.equal(await wire.call("ping", {}), "pong");
      await closeOpenRecordings();
    });
    assert.equal(readFileSync(list, "utf8"), `open ${file}\nwrite ${file}\n`);
    assert.deepEqual(JSON.parse(readFileSync(file, "utf8")).steps, PING);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("a recording holds the reply of the test's call that a release settles, not the reply of the page start", async () => {
  const { dir, file, url } = caseFolder(PING);
  try {
    await withEnv({ PAGE_WIRE_RECORD: "probe" }, async () => {
      const wire = openPageWire("probe", url);
      wire.declareReply("ping", { result: "pong" });
      await wire.call("notificationState", {});
      assert.equal(await wire.call("ping", {}), "pong");
      wire.release();
      await wire.finish();
    });
    const replies = JSON.parse(readFileSync(file, "utf8")).steps.filter((step) => "reply" in step).map((step) => step.reply.held === true);
    assert.deepEqual(replies, [false, true]);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
