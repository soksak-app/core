// The start case that a recording writes is named start-<hash>, where hash is the first eight hex digits of the SHA-256 of the canonical
// JSON of the case name, its steps and its variables. Each case writes its own start file, even when another case has equal start steps
// (docs/spec/cases/page-wire/README.md).
import assert from "node:assert/strict";
import { existsSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import test from "node:test";
import { openPageWire, startCaseName } from "./runtime/page-wire.js";

const PING = [{ call: { name: "ping", payload: {} } }, { reply: { result: "pong" } }];
const PONG = [{ call: { name: "pong", payload: {} } }, { reply: { result: "ok" } }];

/** A case folder with the cases of the object; the folder is removed by the caller. */
function folder(cases) {
  const dir = mkdtempSync(join(tmpdir(), "page-wire-start-naming-"));
  for (const [name, steps] of Object.entries(cases)) {
    writeFileSync(join(dir, `${name}.json`), `${JSON.stringify({ name, description: "d", replay: true, steps }, null, 2)}\n`);
  }
  return { dir, url: pathToFileURL(`${dir}/`) };
}

/** Records the case of the name: the calls before the start mark are its start, the calls after it are its own steps. */
async function record(url, name, startCalls, ownCalls) {
  const saved = process.env.PAGE_WIRE_RECORD;
  process.env.PAGE_WIRE_RECORD = name;
  try {
    const wire = openPageWire(name, url);
    wire.declareReply("ping", { result: "pong" });
    wire.declareReply("pong", { result: "ok" });
    for (const call of startCalls) await wire.call(call, {});
    wire.markStart();
    for (const call of ownCalls) await wire.call(call, {});
    await wire.finish();
  } finally {
    if (saved === undefined) delete process.env.PAGE_WIRE_RECORD;
    else process.env.PAGE_WIRE_RECORD = saved;
  }
}

const startFiles = (dir) => readdirSync(dir).filter((file) => file.startsWith("start-"));

test("a recording names its start case start-<hash> with eight hex digits", async () => {
  const { dir, url } = folder({ "own-a": [...PING, ...PONG] });
  try {
    await record(url, "own-a", ["ping"], ["pong"]);
    const start = JSON.parse(readFileSync(join(dir, "own-a.json"), "utf8")).start;
    assert.match(start, /^start-[0-9a-f]{8}$/);
    assert.deepEqual(JSON.parse(readFileSync(join(dir, `${start}.json`), "utf8")).steps, PING);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("two cases with equal start steps write one start file each", async () => {
  const { dir, url } = folder({ "own-a": [...PING, ...PONG], "own-b": [...PING, ...PONG] });
  try {
    await record(url, "own-a", ["ping"], ["pong"]);
    await record(url, "own-b", ["ping"], ["pong"]);
    const first = JSON.parse(readFileSync(join(dir, "own-a.json"), "utf8")).start;
    const second = JSON.parse(readFileSync(join(dir, "own-b.json"), "utf8")).start;
    assert.notEqual(second, first, "two cases with equal start steps share a start case");
    assert.equal(startFiles(dir).length, 2);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("two cases with different start steps write two start files", async () => {
  const { dir, url } = folder({ "own-a": [...PING, ...PONG], "own-c": [...PONG, ...PING] });
  try {
    await record(url, "own-a", ["ping"], ["pong"]);
    await record(url, "own-c", ["pong"], ["ping"]);
    const first = JSON.parse(readFileSync(join(dir, "own-a.json"), "utf8")).start;
    const second = JSON.parse(readFileSync(join(dir, "own-c.json"), "utf8")).start;
    assert.notEqual(second, first);
    assert.ok(existsSync(join(dir, `${first}.json`)) && existsSync(join(dir, `${second}.json`)));
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

// The name of a start case is the hash of its canonical content, so a stored start case of that name with the same content in another
// key order is the same start case: a recording keeps it, and only other content is a collision.
test("a stored start case with the same content in another key order is no collision", async () => {
  const { dir, url } = folder({ "own-a": [...PING, ...PONG] });
  try {
    const name = startCaseName("own-a", PING, {});
    const reordered = `${JSON.stringify({ name, description: "The page start of the tests that compose it, written by PAGE_WIRE_RECORD.",
      steps: [{ call: { payload: {}, name: "ping" } }, { reply: { result: "pong" } }], window: true, replay: true }, null, 2)}\n`;
    writeFileSync(join(dir, `${name}.json`), reordered);
    await record(url, "own-a", ["ping"], ["pong"]);
    assert.equal(JSON.parse(readFileSync(join(dir, "own-a.json"), "utf8")).start, name);
    assert.equal(readFileSync(join(dir, `${name}.json`), "utf8"), reordered, "the recording rewrote the stored start case");
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
