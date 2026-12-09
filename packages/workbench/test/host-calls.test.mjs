import assert from "node:assert/strict";
import test from "node:test";

import { callEvent, drawingChannel, observeHostCalls, postDrawingNotice, settlingCalls } from "../host-calls.js";

// A reloading page sends no call after the reload request, and each such call ends at once with its refusal instead of
// staying pending: nothing that the page asks after its end is swallowed without an answer (docs/spec/native-host.md#page-reload).
test("settling waits for the calls already sent and refuses every later call at once", { timeout: 1000 }, async () => {
  const sent = [];
  const answers = [];
  const seen = [];
  // sentBoth resolves when the transport has received the second call, which is sent after the first one.
  let arrived;
  const sentBoth = new Promise((resolve) => { arrived = resolve; });
  observeHostCalls((call) => seen.push(call));
  const calls = settlingCalls((name) => {
    sent.push(name);
    if (sent.length === 2) arrived();
    return new Promise((resolve, reject) => answers.push({ resolve, reject }));
  });
  const first = calls.call("first");
  const second = calls.call("second");
  await sentBoth;
  let settled = false;
  calls.settle().then(() => { settled = true; });
  await assert.rejects(calls.call("later"), { message: "host call later: the page is reloading" });
  answers[0].resolve("one");
  assert.equal(await first, "one");
  // The settling ends in the microtask that its last answer queues. One microtask passes after the answer of the first call, so a
  // settling that ended at that answer has set settled before the check (FIFO order of microtasks).
  await Promise.resolve();
  assert.equal(settled, false, "settling ended before every sent call was answered");
  answers[1].reject(new Error("refused"));
  await assert.rejects(second, /refused/);
  await calls.settle();
  observeHostCalls(null);
  assert.equal(settled, true);
  assert.deepEqual(sent, ["first", "second"], "a call after settling was sent");
  assert.deepEqual(seen.filter(({ name }) => name === "later").map(({ ok, error }) => ({ ok, error })),
    [{ ok: false, error: "host call later: the page is reloading" }], "the refused call was not recorded as refused");
});

test("settling without pending calls ends at once", async () => {
  const calls = settlingCalls(() => Promise.resolve(null));
  await calls.settle();
});

test("a call with a number that JSON cannot carry is refused before it is sent", async () => {
  const sent = [];
  const calls = settlingCalls((name, arg) => {
    sent.push([name, arg]);
    return Promise.resolve(null);
  });
  await assert.rejects(calls.call("syncSurfaces", { surfaces: [{ id: "a", x: 0, y: Number.NaN }] }),
    { name: "TypeError", message: "host call syncSurfaces: surfaces[0].y is NaN, which JSON sends as null" });
  await assert.rejects(calls.call("overlayPlace", { rect: { w: Infinity } }),
    { name: "TypeError", message: "host call overlayPlace: rect.w is Infinity, which JSON sends as null" });
  await assert.rejects(calls.call("waitPresented", -Infinity),
    { name: "TypeError", message: "host call waitPresented: the argument is -Infinity, which JSON sends as null" });
  await calls.call("syncSurfaces", { surfaces: [{ id: "a", x: 0, y: 1.5, hidden: null }] });
  assert.deepEqual(sent.map(([name]) => name), ["syncSurfaces"], "a call with a non-finite number was sent");
  await calls.settle();
});

test("an observer sees every call with its arguments, its duration and its outcome", async () => {
  const seen = [];
  observeHostCalls((call) => seen.push(call));
  const calls = settlingCalls((name) => (name === "bad" ? Promise.reject(new Error("refused")) : Promise.resolve("done")));
  await calls.call("good", { a: 1 });
  await assert.rejects(calls.call("bad"), /refused/);
  await assert.rejects(calls.call("nan", { x: NaN }), /NaN/);
  observeHostCalls(null);
  await calls.call("unobserved");
  assert.deepEqual(seen.map(({ name, args, ok, error }) => ({ name, args, ok, error })), [
    { name: "good", args: [{ a: 1 }], ok: true, error: undefined },
    { name: "bad", args: [], ok: false, error: "refused" },
    { name: "nan", args: [{ x: NaN }], ok: false, error: "host call nan: x is NaN, which JSON sends as null" },
  ]);
  for (const { micros } of seen) assert.ok(Number.isInteger(micros) && micros >= 0, `duration ${micros}`);
});

// An array whose reads are counted, to show how much of a value the event reads before it cuts.
function countedArray(length) {
  const reads = { count: 0 };
  const array = new Proxy(new Array(length).fill(1), {
    get(target, key, receiver) {
      if (typeof key === "string" && /^\d+$/.test(key)) reads.count += 1;
      return Reflect.get(target, key, receiver);
    },
  });
  return { array, reads };
}

test("the arguments of a call are cut while they are serialized, not after the whole value is", () => {
  const { array, reads } = countedArray(1_000_000);
  const { fields } = callEvent({ name: "big", args: [array], micros: 1, ok: true });
  assert.equal(fields.truncated, true);
  assert.ok(Buffer.byteLength(fields.args) <= 1024, `${Buffer.byteLength(fields.args)} bytes`);
  assert.ok(fields.args.startsWith("[[1,1,1,"), fields.args.slice(0, 20));
  assert.ok(reads.count < 1024, `${reads.count} elements were read`);
});

test("the arguments of a call are cut at 1024 bytes on a character boundary", () => {
  const { fields } = callEvent({ name: "text", args: ["é".repeat(2000)], micros: 1, ok: true });
  assert.equal(fields.truncated, true);
  assert.ok(Buffer.byteLength(fields.args) <= 1024 && Buffer.byteLength(fields.args) >= 1022, `${Buffer.byteLength(fields.args)} bytes`);
  assert.equal(fields.args.includes("\ufffd"), false);
  const exact = callEvent({ name: "text", args: ["a".repeat(1020)], micros: 1, ok: true }).fields;
  assert.equal(Buffer.byteLength(exact.args), 1024);
  assert.equal(exact.truncated, false);
});

test("the event of a sidecar send carries the correlation identifiers of the request, in the shape of either runtime", () => {
  const body = { operation: "input" };
  const object = callEvent({ name: "sidecarSend", args: [{ sidecar: "x", surface: "s1", body, cids: ["b1.7", "b1.8"] }], micros: 1, ok: true });
  assert.deepEqual(object.cids, ["b1.7", "b1.8"]);
  const positional = callEvent({ name: "sidecarSend", args: ["x", "s1", body, ["b1.9"]], micros: 1, ok: true });
  assert.deepEqual(positional.cids, ["b1.9"]);
  for (const args of [[{ sidecar: "x", surface: "s1", body, cids: [] }], ["x", "s1", body, []], ["x", "s1", body], [{ sidecar: "x" }]]) {
    assert.equal(callEvent({ name: "sidecarSend", args, micros: 1, ok: true }).cids, undefined, JSON.stringify(args));
  }
  assert.equal(callEvent({ name: "windowState", args: [{ cids: ["b1.7"] }], micros: 1, ok: true }).cids, undefined, "only a sidecar send continues inputs");
  // A value that is not a list is passed on as it is, so the batcher reports it instead of the event losing it silently.
  assert.equal(callEvent({ name: "sidecarSend", args: [{ cids: "b1.7" }], micros: 1, ok: true }).cids, "b1.7");
});

test("the event of the send that the page relays for a view carries the correlation identifiers of the request", () => {
  // A view sends its sidecar requests through the main page, which calls viewSidecarSend with the identifiers of the input
  // that the view continues (docs/spec/logging.md#operation-chains), so the page hop of that input names them as sidecarSend does.
  const body = { operation: "input", sequence: 2 };
  const relayed = { source: "tab-1", generation: 3, sidecar: "x", surface: "tab-1", body, cids: ["b1.6"] };
  assert.deepEqual(callEvent({ name: "viewSidecarSend", args: [relayed], micros: 1, ok: true }).cids, ["b1.6"]);
  assert.equal(callEvent({ name: "viewSidecarSend", args: [{ ...relayed, cids: [] }], micros: 1, ok: true }).cids, undefined);
});

test("a refused call states its error as <code>: <text>, with the code of the error or the internal code", () => {
  const refused = callEvent({ name: "bad", args: [], micros: 1, ok: false, error: "refused" });
  assert.equal(refused.fields.error, "-32603: refused");
  assert.equal(refused.level, "warn");
  assert.equal(callEvent({ name: "bad", args: [], micros: 1, ok: false, error: "gone", code: 1003 }).fields.error, "1003: gone");
  assert.equal(callEvent({ name: "good", args: [], micros: 1, ok: true }).fields.error, undefined);
});

test("the observer of the calls receives the code of a failure that has one", async () => {
  const seen = [];
  observeHostCalls((call) => seen.push(call));
  const calls = settlingCalls(async (name) => {
    if (name === "coded") throw Object.assign(new Error("closed"), { code: 1003 });
    throw new Error("plain");
  });
  await assert.rejects(calls.call("coded"), /closed/);
  await assert.rejects(calls.call("plain"), /plain/);
  observeHostCalls(null);
  assert.deepEqual(seen.map(({ name, ok, error, code }) => ({ name, ok, error, code })), [
    { name: "coded", ok: false, error: "closed", code: 1003 },
    { name: "plain", ok: false, error: "plain", code: undefined },
  ]);
});

// The drawing notice goes through the channel of the engine in force (docs/spec/native-surfaces.md#drawing-presentation): the script
// message handler of WebKit on macOS and Linux, and the web message of WebView2 on Windows, which has no WebKit handler.
test("the drawing notice posts through the WebKit handler or the WebView2 web message", async () => {
  const frames = [];
  const posted = [];
  const webkit = {
    webkit: { messageHandlers: { surfaceDrawn: { postMessage: (ticket) => posted.push(["webkit", ticket]) } } },
    requestAnimationFrame: (frame) => frames.push(frame),
  };
  const webview2 = {
    chrome: { webview: { postMessage: (message) => posted.push(["webview2", message]) } },
    requestAnimationFrame: (frame) => frames.push(frame),
  };
  const first = postDrawingNotice(7, webkit);
  const second = postDrawingNotice(8, webview2);
  assert.deepEqual(posted, [], "the notice waits for the animation frame of the next rendering update");
  for (const frame of frames) frame();
  await Promise.all([first, second]);
  assert.deepEqual(posted, [["webkit", 7], ["webview2", { surfaceDrawn: 8 }]]);
  assert.equal(drawingChannel({}), null);
  assert.throws(() => postDrawingNotice(9, {}), /the main page has no handler of the drawing notice/);
});

// A ticket is a whole number from 0 that JSON carries: NaN and Infinity would reach the host as null, which names no ticket, and the
// wait of the ticket would never end (docs/spec/hosts.md#rules). The page refuses such a ticket before it posts, with its value.
test("the drawing notice refuses a ticket that is no whole number from 0 before it posts", () => {
  const posted = [];
  const frames = [];
  const engines = [
    { webkit: { messageHandlers: { surfaceDrawn: { postMessage: (ticket) => posted.push(ticket) } } }, requestAnimationFrame: (frame) => frames.push(frame) },
    { chrome: { webview: { postMessage: (message) => posted.push(message) } }, requestAnimationFrame: (frame) => frames.push(frame) },
  ];
  for (const scope of engines) {
    for (const ticket of [Number.NaN, Number.POSITIVE_INFINITY, -1, 1.5, 2 ** 53, "7", null]) {
      assert.throws(
        () => postDrawingNotice(ticket, scope),
        new TypeError(`the drawing notice ticket ${String(ticket)} is no whole number from 0 that JSON carries`),
      );
    }
  }
  assert.deepEqual(frames, [], "a refused ticket waits for no frame");
  assert.deepEqual(posted, [], "a refused ticket is not posted");
});
