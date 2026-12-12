import assert from "node:assert/strict";
import test from "node:test";
import { host, selectPageWire } from "@soksak/runtime";
import { createTranscript, transcriptSender } from "../transcript.js";
import { drained } from "./support/drained.mjs";

// The lines go to the host call log with the action transcript over the page-wire host of a case (docs/spec/cases/page-wire/README.md).
// A held reply of the case keeps a transmission outstanding until the test releases it.
const START = "start-1";
const sender = () => transcriptSender(host.call, START);
/** The lines that the page sent to the host so far. */
const lines = (wire) => wire.calls.map(({ payload }) => payload.line);

test("a line is not sent before the previous line has been delivered", async () => {
  const wire = selectPageWire("transcript-order");
  // The host holds the answer of the first line until the test releases it.
  wire.holdNext("log:transcript");
  wire.declareReply("log:transcript", [{ result: null }, { result: null }]);
  const transcript = createTranscript(sender());
  transcript.set(true);
  transcript.record("overlayUpdate", { id: "settings" }, Promise.resolve(null));
  transcript.record("overlayPlace", { id: "settings" }, Promise.resolve({}));
  await drained();
  assert.deepEqual(lines(wire), ['host overlayUpdate {"id":"settings"} -> null']);
  wire.release();
  await transcript.idle();
  await drained();
  assert.deepEqual(lines(wire), [
    'host overlayUpdate {"id":"settings"} -> null',
    'host overlayPlace {"id":"settings"} -> null',
  ]);
  await transcript.idle();
  await wire.finish();
});

test("lines follow the order in which answers arrive", async () => {
  const wire = selectPageWire("transcript-answer-order");
  // The host holds the answer of the first sent line until the test releases it.
  wire.holdNext("log:transcript");
  wire.declareReply("log:transcript", [{ result: null }, { result: null }]);
  const transcript = createTranscript(sender());
  transcript.set(true);
  let answerFirst;
  transcript.record("first", null, new Promise((resolve) => { answerFirst = resolve; }));
  transcript.record("second", [1], Promise.resolve(2));
  await drained();
  wire.release();
  answerFirst("done");
  await transcript.idle();
  await drained();
  await transcript.idle();
  assert.deepEqual(lines(wire), ["host second [1] -> 2", 'host first null -> "done"']);
  await wire.finish();
});

test("a failed send does not stop later lines", async () => {
  const wire = selectPageWire("transcript-failed-send");
  // The host refuses the first line and accepts the second one.
  wire.declareReply("log:transcript", [{ error: "closed" }, { result: null }]);
  const reported = [];
  const transcript = createTranscript(sender(), (error) => reported.push(error.message));
  transcript.set(true);
  transcript.record("a", null, Promise.resolve(null));
  transcript.record("b", null, Promise.resolve(null));
  await drained();
  await transcript.idle();
  await drained();
  await transcript.idle();
  assert.deepEqual(lines(wire), ["host a null -> null", "host b null -> null"]);
  assert.deepEqual(reported, ["closed"]);
  await wire.finish();
});

test("nothing is recorded while recording is off or for failed calls", async () => {
  const wire = selectPageWire("transcript-off-failed");
  let reported;
  const failure = new Promise((resolve) => { reported = resolve; });
  const transcript = createTranscript(sender(), () => reported());
  transcript.record("off", null, Promise.resolve(null));
  transcript.set(true);
  transcript.record("failed", null, Promise.reject(new Error("no")));
  await failure;
  assert.deepEqual(wire.calls, []);
  await wire.finish();
});

test("the sender passes the whole line of a call to the host call log with the action transcript and the start of the workbench", async () => {
  const wire = selectPageWire("transcript-whole-line");
  wire.declareReply("log:transcript", { result: null });
  const transcript = createTranscript(transcriptSender(host.call, START));
  transcript.set(true);
  // The payload holds ": " inside a value and is longer than the record bound of 8192 bytes.
  const payload = { description: "Sets the state: on or off", text: "x".repeat(9000) };
  transcript.record("syncSurfaces", payload, Promise.resolve(null));
  await transcript.idle();
  await drained();
  await transcript.idle();
  assert.deepEqual(wire.calls, [{ name: "log", payload: { action: "transcript", start: "start-1", line: `host syncSurfaces ${JSON.stringify(payload)} -> null` } }]);
  await wire.finish();
});

// A host call that carries a secret value (docs/spec/settings.md#secret-settings) writes the value as the secret mark, and the lines
// that the transcript sends are the only record of it.
test("the transcript writes the value of a secret host call as the secret mark", async () => {
  const sent = [];
  const transcript = createTranscript(async (line) => { sent.push(line); });
  transcript.set(true);
  transcript.record("secretSet", { plugin: "probe", key: "token", value: "SECRET-VALUE" }, Promise.resolve(null));
  transcript.record("secretGet", { plugin: "probe", key: "token" }, Promise.resolve({ found: true, value: "SECRET-VALUE" }));
  await drained();
  await transcript.idle();
  assert.deepEqual(sent, [
    'host secretSet {"plugin":"probe","key":"token","value":"<secret>"} -> null',
    'host secretGet {"plugin":"probe","key":"token"} -> {"found":true,"value":"<secret>"}',
  ]);
});

// The key of an account of a custom provider is a secret value too: accountKeySet carries it and accountKeyGet answers it
// (docs/spec/native-surfaces.md#account-runs).
test("the transcript writes the account key of accountKeySet and accountKeyGet as the secret mark", async () => {
  const sent = [];
  const transcript = createTranscript(async (line) => { sent.push(line); });
  transcript.set(true);
  transcript.record("accountKeySet", { plugin: "agents", id: "mesh", value: "fake-key-0000" }, Promise.resolve(null));
  transcript.record("accountKeyGet", { plugin: "agents", id: "mesh" }, Promise.resolve({ found: true, value: "fake-key-0000" }));
  await drained();
  await transcript.idle();
  assert.deepEqual(sent, [
    'host accountKeySet {"plugin":"agents","id":"mesh","value":"<secret>"} -> null',
    'host accountKeyGet {"plugin":"agents","id":"mesh"} -> {"found":true,"value":"<secret>"}',
  ]);
});

test("the transcript writes the env of an owned session open body as the secret mark", async () => {
  const sent = [];
  const transcript = createTranscript(async (line) => { sent.push(line); });
  transcript.set(true);
  const body = { operation: "open", env: [{ name: "TOKEN", value: "SECRET-VALUE" }] };
  transcript.record("sidecarSend", { sidecar: "@scope/x", surface: "tab-owner", body, cids: ["c1"], answer: true }, Promise.resolve({ session: "s-1" }));
  await drained();
  await transcript.idle();
  assert.deepEqual(sent, [
    'host sidecarSend {"sidecar":"@scope/x","surface":"tab-owner","body":{"operation":"open","env":"<secret>"},"cids":["c1"],"answer":true} -> {"session":"s-1"}',
  ]);
});
