// Checks that a window check marks the start and the end of a test in the log of the application when a run identifier is
// set, records each mark in marks.jsonl of the run folder, and does nothing without a run identifier.
import assert from "node:assert/strict";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";

import { connectThroughSok } from "@soksak/client";
import { builtSok } from "@soksak/client/testing/sok-build";
import { startCasePlayer } from "@soksak/client/testing";

import { finishSession, Session } from "../app.mjs";

// Starts the case player of the case and connects the client of the package to it. Closing the player throws when the case was not
// played to its end.
async function play(t, name) {
  const server = await startCasePlayer(name);
  t.after(() => server.close());
  const client = await connectThroughSok({ configDir: server.configDir, sok: builtSok() });
  t.after(() => client.close());
  return { server, client };
}

// The requests that the client sent to the player, each as the object of its method and params.
const sent = (server) => server.requests.map(({ method, params }) => ({ method, ...params }));

/** Runs body with the run variables set (or removed) and restores them afterwards. */
async function withRun(run, folder, body) {
  const saved = { id: process.env.SOKSAK_RUN_ID, folder: process.env.SOKSAK_RUN_FOLDER };
  const put = (key, value) => (value === undefined ? delete process.env[key] : (process.env[key] = value));
  put("SOKSAK_RUN_ID", run);
  put("SOKSAK_RUN_FOLDER", folder);
  try {
    return await body();
  } finally {
    put("SOKSAK_RUN_ID", saved.id);
    put("SOKSAK_RUN_FOLDER", saved.folder);
  }
}

const marks = (folder) => readFileSync(join(folder, "marks.jsonl"), "utf8").trim().split("\n").map((line) => JSON.parse(line));

test("markTest sends the mark with the run identifier and appends its position to marks.jsonl", async (t) => {
  const folder = mkdtempSync(join(tmpdir(), "soksak-marks-"));
  t.after(() => rmSync(folder, { recursive: true }));
  const { server, client } = await play(t, "window-check-test-mark-start-end");
  const session = new Session({ name: "fixture", configDir: "/config/a" }, client);
  await withRun("run-1", folder, async () => {
    assert.deepEqual(await session.markTest("start", "check a"), { boot: "1-2", seq: 7 });
    await session.markTest("end", "check a", "fail");
  });
  assert.deepEqual(sent(server).map(({ window, ...rest }) => rest), [
    { method: "diagnostics.test.mark", kind: "start", name: "check a", run: "run-1" },
    { method: "diagnostics.test.mark", kind: "end", name: "check a", run: "run-1", result: "fail" },
  ]);
  const lines = marks(folder);
  assert.deepEqual(lines.map(({ ts_us, ...rest }) => rest), [
    { run: "run-1", app: "fixture", config: "/config/a", name: "check a", kind: "start", boot: "1-2", seq: 7 },
    { run: "run-1", app: "fixture", config: "/config/a", name: "check a", kind: "end", boot: "1-2", seq: 9 },
  ]);
  assert.ok(lines.every((line) => Number.isInteger(line.ts_us) && line.ts_us > 1e15), JSON.stringify(lines));
});

test("expectError and expectEvent append their declaration to marks.jsonl while a run is kept, and only then", async (t) => {
  const folder = mkdtempSync(join(tmpdir(), "soksak-marks-"));
  t.after(() => rmSync(folder, { recursive: true }));
  const { client } = await play(t, "window-check-test-mark-start");
  const session = new Session({ name: "fixture", configDir: "/config/a" }, client);
  await withRun("run-1", folder, async () => {
    await session.markTest("start", "check a");
    session.expectError(/cannot open: .*/i, "the check opens a missing file");
    session.expectEvent("host.window.event");
    session.on("second").expectEvent("host.update.start");
  });
  assert.deepEqual(marks(folder).slice(1).map(({ ts_us, ...rest }) => rest), [
    { run: "run-1", app: "fixture", config: "/config/a", name: "check a", kind: "expect_error", pattern: "cannot open: .*", flags: "i", reason: "the check opens a missing file" },
    { run: "run-1", app: "fixture", config: "/config/a", name: "check a", kind: "expect_event", event: "host.window.event" },
    { run: "run-1", app: "fixture", config: "/config/a", name: "check a", kind: "expect_event", event: "host.update.start" },
  ]);
  assert.equal(session.expectedErrors.length, 1);
  // Without a run identifier the declaration is kept in the session only; the runner of this file may set one in the environment.
  await withRun(undefined, undefined, async () => {
    const other = new Session({ name: "fixture", configDir: "/config/a" }, client);
    other.expectError(/x/, "the check causes the line x");
    assert.equal(other.expectedErrors.length, 1);
    assert.throws(() => other.expectError(/y/), /needs a reason/);
    assert.throws(() => other.expectEvent(""), /event name/);
  });
});

test("markTest does nothing without a run identifier", async (t) => {
  const folder = mkdtempSync(join(tmpdir(), "soksak-marks-"));
  t.after(() => rmSync(folder, { recursive: true }));
  const { server, client } = await play(t, "window-check-no-mark");
  const session = new Session({ name: "fixture", configDir: "/config/a" }, client);
  await withRun(undefined, folder, async () => {
    assert.equal(await session.markTest("start", "check a"), null);
  });
  assert.equal(sent(server).length, 0);
  assert.equal(existsSync(join(folder, "marks.jsonl")), false);
});

test("a run identifier without a run folder is an error", async (t) => {
  const { server, client } = await play(t, "window-check-no-mark");
  const session = new Session({ name: "fixture" }, client);
  await withRun("run-1", undefined, async () => {
    await assert.rejects(session.markTest("start", "check a"), /SOKSAK_RUN_FOLDER/);
  });
  assert.equal(sent(server).length, 0);
});

/** A configuration folder whose event log holds only log.open, so the error audit of finishSession finds nothing. */
function configWithLog(folder) {
  const config = join(folder, "config");
  mkdirSync(join(config, "logs"), { recursive: true });
  writeFileSync(join(config, "logs", "host-1-1.jsonl"),
    `${JSON.stringify({ ts_us: 1791000000000000, seq: 1, level: "info", layer: "host", event: "log.open", fields: { schema: 3 } })}\n`);
  return config;
}

for (const [passed, result] of [[true, "pass"], [false, "fail"]]) {
  test(`finishSession marks the end after the cleanups as ${result} when the check body ${passed ? "passed" : "failed"}`, async (t) => {
    const folder = mkdtempSync(join(tmpdir(), "soksak-marks-"));
    t.after(() => rmSync(folder, { recursive: true }));
    const { server, client } = await play(t, `window-check-test-mark-${result}`);
    const session = new Session({ name: "fixture", configDir: configWithLog(folder) }, client);
    const order = [];
    session.cleanup(() => order.push("cleanup"));
    session.eventStart = {};
    session.recordingsBefore = [];
    const probe = { name: "check a", passed, diagnostic() {} };
    // The session marked the start of the check; a session without a start mark marks no end (session-inactive.test.mjs).
    session.testName = probe.name;
    await withRun("run-1", folder, async () => {
      await finishSession(probe, session, () => order.push("close"));
    });
    assert.deepEqual(order, ["cleanup", "close"]);
    assert.equal(sent(server).at(-1).result, result);
    assert.equal(marks(folder)[0].kind, "end");
  });
}
