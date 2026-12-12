// Checks the view channel over a jsdom window on soksak://probe/. The injected document-start script (view-start.js) is loaded
// into the window before any page code, as the application injects it; the view module reads it through window.sokView.
// Nothing in the module uses a timer.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import { createViewBridge, createViewChannel } from "../view.js";
import { createLogHost } from "./support/log-host.mjs";

const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;
const QUEUE_LIMIT = 256;

// The injected script runs in the realm of the window, so its objects carry other prototypes; the comparisons read plain copies.
const plain = (value) => JSON.parse(JSON.stringify(value));
const observeRejection = (promise) => { promise.catch(() => {}); return promise; };
// The handler of a view bridge: runtime.log goes to the log host, which answers it as the host does (support/log-host.mjs), and every
// other call goes to post.
const viewHandler = (post, log = createLogHost()) => ({
  log,
  postMessage: (message) => {
    if (!log.answer(message, (data) => globalThis.window.dispatchEvent(new globalThis.window.MessageEvent("message", { data, source: globalThis.window })))) post(message);
  },
});

// The id of the last call that the view posted to post. The log calls of the view share its call id counter and go to the log host,
// so a test reads the id of a call from the call instead of counting calls.
const lastId = (posted) => {
  const id = posted.at(-1)?.id;
  assert.ok(Number.isInteger(id) && id > 0, `the last posted message has no call id: ${JSON.stringify(posted.at(-1))}`);
  return id;
};

/**
 * Creates a page on url with the sok-view handler, loads the injected script when script is true, and makes the page window the
 * global window of the view module for the test.
 */
function setup(t, { url = "soksak://probe/", script = true, timeOrigins } = {}) {
  const dom = new JSDOM("", { url, runScripts: "outside-only" });
  t.after(() => dom.window.close());
  const posted = [];
  dom.window.webkit = { messageHandlers: { "sok-view": { postMessage: (message) => posted.push(message) } } };
  // The host gives every view the start theme script (docs/spec/native-surfaces.md#view-surfaces).
  dom.window.sokTheme = { scheme: "dark", tokens: {} };
  if (timeOrigins) {
    let index = 0;
    Object.defineProperty(dom.window.performance, "timeOrigin", {
      configurable: true,
      get: () => timeOrigins[Math.min(index++, timeOrigins.length - 1)],
    });
  }
  if (script) dom.window.eval(readFileSync(new URL("../view-start.js", import.meta.url), "utf8"));
  // The view module reads the global window, which Node does not define; the test defines it for the test only.
  Object.defineProperty(globalThis, "window", { value: dom.window, configurable: true, writable: true });
  t.after(() => { delete globalThis.window; });
  // A host message is a window message event whose source is the window; source replaces it for a foreign sender.
  const host = (data, source = dom.window) => {
    dom.window.dispatchEvent(new dom.window.MessageEvent("message", { data, source }));
  };
  return { posted, host };
}

test("the injected script posts the ready message with a document identifier at document start", (t) => {
  const { posted } = setup(t);
  assert.equal(posted.length, 1);
  assert.equal(posted[0].event, "view.ready");
  assert.equal(posted[0].plugin, "probe");
  assert.match(posted[0].document, UUID);
  assert.equal(posted[0].time_origin, globalThis.window.performance.timeOrigin);
  assert.equal("page" in posted[0], false, "the document identifier is the page identity");
});

test("two documents that start in the same millisecond have different page identities", (t) => {
  const first = setup(t, { timeOrigins: [1_700_000_000_000.5] });
  const firstPage = globalThis.window.sokView.page;
  const second = setup(t, { timeOrigins: [1_700_000_000_000.5] });
  assert.equal(first.posted[0].time_origin, second.posted[0].time_origin);
  assert.notEqual(firstPage, globalThis.window.sokView.page);
});

test("each page has its own document identifier", (t) => {
  const first = setup(t);
  const second = setup(t);
  assert.notEqual(first.posted[0].document, second.posted[0].document);
});

test("the injected script exposes one global, sokView, whose attach is the only reader of host messages", (t) => {
  const { host, posted } = setup(t);
  assert.deepEqual(Object.keys(globalThis.window.sokView), ["page", "timeOrigin", "attach"]);
  assert.equal(globalThis.window.sokView.page, posted[0].document);
  assert.equal(globalThis.window.sokView.timeOrigin, globalThis.window.performance.timeOrigin);
  assert.equal(Object.getOwnPropertyDescriptor(globalThis.window.sokView, "page").writable, false);
  assert.equal(Object.isFrozen(globalThis.window.sokView), true);
  host({ sok: 1, id: 1, result: "queued" });
  const received = [];
  globalThis.window.sokView.attach((message) => received.push(message));
  assert.deepEqual(received, [{ sok: 1, id: 1, result: "queued" }]);
});

test("host messages posted before createViewChannel() are delivered in order after the attach", (t) => {
  const { posted, host } = setup(t);
  host({ sok: 1, id: 1, result: "first" });
  host({ sok: 1, id: 2, result: "second" });
  const channel = createViewChannel({ handler: { postMessage: (message) => posted.push(message) } });
  const received = [];
  channel.onMessage((message) => received.push(message));
  assert.deepEqual(received, [{ sok: 1, id: 1, result: "first" }, { sok: 1, id: 2, result: "second" }]);
  host({ sok: 1, id: 3, result: "third" });
  assert.deepEqual(received.map((message) => message.id), [1, 2, 3]);
});

test("the 257th host message before the attach is reported through the handler and dropped", (t) => {
  const { posted, host } = setup(t);
  const before = posted.length;
  for (let id = 1; id <= QUEUE_LIMIT; id += 1) host({ sok: 1, id, result: id });
  assert.equal(posted.length, before, "no report while the queue holds its limit");
  host({ sok: 1, id: QUEUE_LIMIT + 1, result: "overflow" });
  assert.deepEqual(plain(posted.slice(before)), [
    { event: "view.error", plugin: "probe", reason: "queue full for probe" },
  ]);
  const received = [];
  globalThis.window.sokView.attach((message) => received.push(message.id));
  assert.deepEqual(received, Array.from({ length: QUEUE_LIMIT }, (_, index) => index + 1));
});

// Each message is passed in its own call: a message whose listener throws is reported through the handler, and the next message is
// still passed, before and after the attach (docs/spec/plugin-processes.md, rule 4).
test("a message whose listener throws is reported and the next message is still passed", (t) => {
  const { posted, host } = setup(t);
  host({ sok: 1, id: 1, result: "first" });
  host({ sok: 1, id: 2, result: "fails" });
  host({ sok: 1, id: 3, result: "third" });
  const before = posted.length;
  const received = [];
  const listener = (message) => {
    if (message.result === "fails") throw new Error(`message ${message.id} failed`);
    received.push(message.id);
  };
  globalThis.window.sokView.attach(listener);
  host({ sok: 1, id: 4, result: "fails" });
  host({ sok: 1, id: 5, result: "fifth" });
  assert.deepEqual(received, [1, 3, 5], "a message after one that threw was not passed");
  assert.deepEqual(plain(posted.slice(before)), [
    { event: "view.error", plugin: "probe", reason: "message failed: message 2 failed for probe" },
    { event: "view.error", plugin: "probe", reason: "message failed: message 4 failed for probe" },
  ]);
});

test("a host message without the sok marker is reported as an error and passed to no listener", (t) => {
  const { posted, host } = setup(t);
  const received = [];
  globalThis.window.sokView.attach((message) => received.push(message));
  const before = posted.length;
  host({ id: 1, result: "unmarked" });
  host({ sok: 2, id: 2, result: "wrong marker" });
  host("text");
  host(null);
  assert.deepEqual(plain(posted.slice(before)).map((message) => message.reason), Array(4).fill(
    "message without the sok marker for probe",
  ));
  assert.deepEqual(received, []);
});

test("a host message without the marker before the attach is reported and not queued", (t) => {
  const { posted, host } = setup(t);
  const before = posted.length;
  host({ id: 1, result: "unmarked" });
  assert.equal(posted.length, before + 1);
  const received = [];
  globalThis.window.sokView.attach((message) => received.push(message));
  assert.deepEqual(received, []);
});

test("a message from a source other than the window is reported as an error and passed to no listener", (t) => {
  const { posted, host } = setup(t);
  const received = [];
  globalThis.window.sokView.attach((message) => received.push(message));
  const before = posted.length;
  host({ sok: 1, id: 1, result: "foreign" }, { postMessage() {} });
  assert.deepEqual(plain(posted.slice(before)), [
    { event: "view.error", plugin: "probe", reason: "message from another source for probe" },
  ]);
  assert.deepEqual(received, []);
});

test("attach refuses a second listener and a value that is not a function", (t) => {
  setup(t);
  assert.throws(() => globalThis.window.sokView.attach("listener"), /attach requires a listener function/);
  globalThis.window.sokView.attach(() => {});
  assert.throws(() => globalThis.window.sokView.attach(() => {}), /already has a message listener/);
});

test("createViewChannel requires a handler with postMessage", (t) => {
  setup(t);
  assert.throws(() => createViewChannel({}), TypeError);
  assert.throws(() => createViewChannel({ handler: {} }), TypeError);
});

test("createViewChannel throws when the injected script is not loaded", (t) => {
  const { posted } = setup(t, { script: false });
  assert.throws(
    () => createViewChannel({ handler: { postMessage: (message) => posted.push(message) } }),
    /the view channel script is not loaded/,
  );
});

test("createViewBridge refuses a page that is not on soksak://<plugin id>", (t) => {
  setup(t, { url: "https://example.test/" });
  assert.throws(
    () => createViewBridge({ handler: viewHandler(() => {}), report: () => {} }),
    /requires a view page on soksak:\/\/<plugin id>/,
  );
});

test("send posts each message through the handler", (t) => {
  const { posted } = setup(t);
  const channel = createViewChannel({ handler: { postMessage: (message) => posted.push(message) } });
  channel.send({ id: 1, command: "probe.run", params: { a: 1 } });
  assert.deepEqual(posted.at(-1), { id: 1, command: "probe.run", params: { a: 1 } });
});

test("createViewBridge sends a call with the sok marker and passes its reply to the caller", async (t) => {
  const { posted, host } = setup(t);
  const { calls } = createViewBridge({ handler: viewHandler((message) => posted.push(message)), report: () => {} });
  const reply = calls.request("probe.run", { a: 1 });
  assert.deepEqual(posted.at(-1), { sok: 1, id: 1, command: "probe.run", params: { a: 1 } });
  host({ sok: 1, id: 1, result: "done" });
  assert.equal(await reply, "done");
});

test("createViewBridge rejects a call with the error that the host forwards", async (t) => {
  const { host } = setup(t);
  const { calls } = createViewBridge({ handler: viewHandler(() => {}), report: () => {} });
  const reply = calls.request("tab.state.read");
  host({ sok: 1, id: 1, error: { code: -32000, message: "tab.state is not declared" } });
  await assert.rejects(reply, { code: -32000, message: "tab.state is not declared" });
});

test("exposure.register sends the status or element registration through the channel and resolves on the reply", async (t) => {
  const { posted, host } = setup(t);
  const { exposure } = createViewBridge({ handler: viewHandler((message) => posted.push(message)), report: () => {} });
  const registered = exposure.register("status", "probe.state");
  assert.deepEqual(posted.at(-1), {
    sok: 1, id: 1, command: "runtime.native.call", params: { name: "registered", payload: { kind: "status", name: "probe.state" } },
  });
  host({ sok: 1, id: 1, result: null });
  assert.equal(await registered, null);
});

test("exposure.reply sends the reply of a forwarded exposure request with its id", async (t) => {
  const { posted, host } = setup(t);
  const { exposure } = createViewBridge({ handler: viewHandler((message) => posted.push(message)), report: () => {} });
  const sent = exposure.reply(7, { result: { value: 1 } });
  assert.deepEqual(posted.at(-1), {
    sok: 1, id: 1, command: "runtime.native.call", params: { name: "exposureReply", payload: { id: 7, result: { value: 1 } } },
  });
  host({ sok: 1, id: 1, result: null });
  assert.equal(await sent, null);
});

test("runtime.native.on sends one subscription call per name and passes each host event of that name to its listener", async (t) => {
  const { posted, host } = setup(t);
  const seen = [];
  const { runtime } = createViewBridge({ handler: viewHandler((message) => posted.push(message)), report: () => {} });
  const off = runtime.native.on("probe.changed", (event) => seen.push(event));
  assert.deepEqual(posted.at(-1), { sok: 1, id: 1, command: "runtime.native.on", params: { name: "probe.changed" } });
  host({ sok: 1, id: 1, result: null });
  const unsubscribe = await off;
  await runtime.native.on("probe.changed", () => {});
  assert.equal(posted.filter((message) => message.command === "runtime.native.on").length, 1);
  host({ sok: 1, event: "probe.changed", data: { count: 1 } });
  assert.deepEqual(seen, [{ count: 1 }]);
  unsubscribe();
  host({ sok: 1, event: "probe.changed", data: { count: 2 } });
  assert.deepEqual(seen, [{ count: 1 }]);
});

test("runtime.sidecar() delivers the messages and failures of its id only, with their body and reason", async (t) => {
  const { posted, host } = setup(t);
  const { runtime } = createViewBridge({ handler: viewHandler((message) => posted.push(message)), report: () => {} });
  const bodies = [];
  const reasons = [];
  const onMessage = runtime.sidecar("fixture-sidecar").on("probe-surface", (body) => bodies.push(body));
  const onFailure = runtime.sidecar("fixture-sidecar").onFailure("probe-surface", (reason) => reasons.push(reason));
  assert.deepEqual(posted.at(-2), { sok: 1, id: 1, command: "runtime.sidecar.on", params: { id: "probe-surface", sidecar: "fixture-sidecar" } });
  assert.deepEqual(posted.at(-1), { sok: 1, id: 2, command: "runtime.sidecar.onFailure", params: { id: "probe-surface", sidecar: "fixture-sidecar" } });
  host({ sok: 1, id: 1, result: null });
  host({ sok: 1, id: 2, result: null });
  await onMessage;
  await onFailure;
  host({ sok: 1, event: "sidecar.message", data: { id: "probe-surface", body: { n: 1 } } });
  host({ sok: 1, event: "sidecar.message", data: { id: "other-surface", body: { n: 2 } } });
  host({ sok: 1, event: "sidecar.failure", data: { id: "probe-surface", reason: "exited" } });
  assert.deepEqual(bodies, [{ n: 1 }]);
  assert.deepEqual(reasons, ["exited"]);
});

test("runtime.sidecar(name).on passes the identifiers of the requests that a message answers", async (t) => {
  const { posted, host } = setup(t);
  const { runtime } = createViewBridge({ handler: viewHandler((message) => posted.push(message)), report: () => {} });
  const received = [];
  const on = runtime.sidecar("fixture-sidecar").on("probe-surface", (body, cids) => received.push([body, cids]));
  host({ sok: 1, id: 1, result: null });
  await on;
  host({ sok: 1, event: "sidecar.message", data: { id: "probe-surface", cids: ["b1.7", "view-a.1"], body: { ack: true } } });
  host({ sok: 1, event: "sidecar.message", data: { id: "probe-surface", body: { event: "state" } } });
  assert.deepEqual(received, [[{ ack: true }, ["b1.7", "view-a.1"]], [{ event: "state" }, []]]);
});

// contract: sidecars.view-send.grant-names-a-setting
test("runtime.sidecar(name).send names a folder grant in its request", async (t) => {
  const { posted, host } = setup(t);
  const { runtime } = createViewBridge({ handler: viewHandler((message) => posted.push(message)), report: () => {} });
  const port = runtime.sidecar("fixture-sidecar");
  assert.throws(() => port.send("probe-surface", "{}", [], { grant: "" }), TypeError);
  assert.throws(() => port.send("probe-surface", "{}", [], { grant: 1 }), TypeError);
  const sent = port.send("probe-surface", '{"operation":"list"}', [], { grant: "assets" });
  assert.deepEqual(posted.at(-1), { sok: 1, id: lastId(posted), command: "runtime.sidecar.send", params: { id: "probe-surface", sidecar: "fixture-sidecar", body: '{"operation":"list"}', cids: [], grant: "assets" } });
  host({ sok: 1, id: lastId(posted), result: null });
  assert.equal(await sent, null);
});

test("runtime.sidecar(name) sends to the named sidecar and its requests carry the name and the id", async (t) => {
  const { posted, host } = setup(t);
  const { runtime } = createViewBridge({ handler: viewHandler((message) => posted.push(message)), report: () => {} });
  assert.throws(() => runtime.sidecar(), TypeError);
  assert.throws(() => runtime.sidecar(""), TypeError);
  const port = runtime.sidecar("fixture-sidecar");
  const sent = port.send("probe-surface", '{"operation":"list"}', ["c1"]);
  assert.deepEqual(posted.at(-1), { sok: 1, id: lastId(posted), command: "runtime.sidecar.send", params: { id: "probe-surface", sidecar: "fixture-sidecar", body: '{"operation":"list"}', cids: ["c1"] } });
  host({ sok: 1, id: lastId(posted), result: null });
  assert.equal(await sent, null);
  const bodies = [];
  const onMessage = port.on("probe-surface", (body) => bodies.push(body));
  assert.deepEqual(posted.at(-1), { sok: 1, id: lastId(posted), command: "runtime.sidecar.on", params: { id: "probe-surface", sidecar: "fixture-sidecar" } });
  host({ sok: 1, id: lastId(posted), result: null });
  await onMessage;
  host({ sok: 1, event: "sidecar.message", data: { id: "probe-surface", body: { n: 1 } } });
  assert.deepEqual(bodies, [{ n: 1 }]);
});

test("runtime.theme gives the listener the last theme that the host sent, then each later theme", (t) => {
  const { host } = setup(t);
  const { runtime } = createViewBridge({ handler: viewHandler(() => {}), report: () => {} });
  host({ sok: 1, event: "theme", data: { scheme: "dark", tokens: { bg: "#000" } } });
  const seen = [];
  runtime.theme((theme) => seen.push(theme));
  host({ sok: 1, event: "theme", data: { scheme: "light", tokens: { bg: "#fff" } } });
  assert.deepEqual(seen, [{ scheme: "dark", tokens: { bg: "#000" } }, { scheme: "light", tokens: { bg: "#fff" } }]);
});

test("runtime.textSize.read reads the scale of the surface and runtime.textSize.on subscribes once", async (t) => {
  const { posted, host } = setup(t);
  const seen = [];
  const { runtime } = createViewBridge({ handler: viewHandler((message) => posted.push(message)), report: () => {} });
  const read = runtime.textSize.read();
  assert.deepEqual(posted.at(-1), { sok: 1, id: lastId(posted), command: "runtime.textSize.read", params: null });
  host({ sok: 1, id: lastId(posted), result: 1.5 });
  assert.equal(await read, 1.5);
  const off = runtime.textSize.on((factor) => seen.push(factor));
  assert.deepEqual(posted.at(-1), { sok: 1, id: lastId(posted), command: "runtime.textSize.on", params: null });
  host({ sok: 1, id: lastId(posted), result: null });
  await off;
  await runtime.textSize.on(() => {});
  assert.equal(posted.filter((message) => message.command === "runtime.textSize.on").length, 1);
  host({ sok: 1, event: "textSize", data: 1.5 });
  assert.deepEqual(seen, [1.5]);
  (await off)();
  host({ sok: 1, event: "textSize", data: 2 });
  assert.deepEqual(seen, [1.5]);
});

test("runtime.status.watch with a surface follows the status on that surface, and each listener gets the values of its surface", async (t) => {
  const { posted, host } = setup(t);
  const seen = [];
  const { runtime } = createViewBridge({ handler: viewHandler((message) => posted.push(message)), report: () => {} });
  const stopSection = runtime.status.watch("probe.lines", (value) => seen.push(["section", value]), { surface: "spc-aaaaaa/left/files.tree" });
  assert.deepEqual(posted.at(-1), { sok: 1, id: 1, command: "runtime.status.watch", params: { name: "probe.lines", surface: "spc-aaaaaa/left/files.tree" } });
  host({ sok: 1, id: 1, result: null });
  runtime.status.watch("probe.lines", (value) => seen.push(["tab", value]), { surface: "tab-a" });
  assert.deepEqual(posted.at(-1), { sok: 1, id: 2, command: "runtime.status.watch", params: { name: "probe.lines", surface: "tab-a" } });
  host({ sok: 1, id: 2, result: null });
  host({ sok: 1, event: "status", data: { name: "probe.lines", surface: "spc-aaaaaa/left/files.tree", value: ["a"] } });
  host({ sok: 1, event: "status", data: { name: "probe.lines", surface: "tab-a", value: ["b"] } });
  host({ sok: 1, event: "status", data: { name: "probe.lines", value: ["c"] } });
  assert.deepEqual(seen, [["section", ["a"]], ["tab", ["b"]]]);
  stopSection();
  assert.deepEqual(posted.at(-1), { sok: 1, id: 3, command: "runtime.status.unwatch", params: { name: "probe.lines", surface: "spc-aaaaaa/left/files.tree" } });
});

test("runtime.data.get and runtime.data.set send the key, and the value for a set, as view calls", async (t) => {
  const { posted, host } = setup(t);
  const { runtime } = createViewBridge({ handler: viewHandler((message) => posted.push(message)), report: () => {} });
  const read = runtime.data.get("note");
  assert.deepEqual(posted.at(-1), { sok: 1, id: lastId(posted), command: "runtime.data.get", params: { key: "note" } });
  host({ sok: 1, id: lastId(posted), result: "text" });
  assert.equal(await read, "text");
  const write = runtime.data.set("note", ["a"]);
  assert.deepEqual(posted.at(-1), { sok: 1, id: lastId(posted), command: "runtime.data.set", params: { key: "note", value: ["a"] } });
  host({ sok: 1, id: lastId(posted), result: null });
  assert.equal(await write, null);
  assert.throws(() => runtime.data.get(""), /runtime.data.get requires a non-empty key/);
  assert.throws(() => runtime.data.set(1, "x"), /runtime.data.set requires a non-empty key/);
});

test("runtime.data.change reads, replaces, and starts over from a new read when another write came first", async (t) => {
  const { posted, host } = setup(t);
  const { runtime } = createViewBridge({ handler: viewHandler((message) => posted.push(message)), report: () => {} });
  const settle = () => new Promise((resolve) => setImmediate(resolve));
  const change = runtime.data.change("note", (list) => {
    list.push("mine");
    return list;
  });
  assert.deepEqual(posted.at(-1), { sok: 1, id: lastId(posted), command: "runtime.data.get", params: { key: "note" } });
  host({ sok: 1, id: lastId(posted), result: ["a"] });
  await settle();
  assert.deepEqual(posted.at(-1), { sok: 1, id: lastId(posted), command: "runtime.data.replace", params: { key: "note", base: ["a"], value: ["a", "mine"] } });
  host({ sok: 1, id: lastId(posted), result: false });
  await settle();
  assert.deepEqual(posted.at(-1), { sok: 1, id: lastId(posted), command: "runtime.data.get", params: { key: "note" } });
  host({ sok: 1, id: lastId(posted), result: ["a", "b"] });
  await settle();
  assert.deepEqual(posted.at(-1), { sok: 1, id: lastId(posted), command: "runtime.data.replace", params: { key: "note", base: ["a", "b"], value: ["a", "b", "mine"] } });
  host({ sok: 1, id: lastId(posted), result: true });
  assert.deepEqual(await change, ["a", "b", "mine"]);
});

test("runtime.data.change writes nothing when next returns undefined, and fails when next throws", async (t) => {
  const { posted, host } = setup(t);
  const { runtime } = createViewBridge({ handler: viewHandler((message) => posted.push(message)), report: () => {} });
  const same = runtime.data.change("note", () => undefined);
  host({ sok: 1, id: lastId(posted), result: ["a"] });
  assert.deepEqual(await same, ["a"]);
  const refused = runtime.data.change("note", () => { throw new Error("not bookmarked"); });
  host({ sok: 1, id: lastId(posted), result: ["a"] });
  await assert.rejects(refused, /^Error: not bookmarked$/);
  assert.deepEqual(posted.filter((message) => message.command).map((message) => message.command), ["runtime.data.get", "runtime.data.get"]);
  await assert.rejects(runtime.data.change("", () => undefined), /runtime.data.change requires a non-empty key/);
});

test("runtime.data.change fails when a new read equals the read before it, because no writer changed the value", async (t) => {
  const { posted, host } = setup(t);
  const { runtime } = createViewBridge({ handler: viewHandler((message) => posted.push(message)), report: () => {} });
  const settle = () => new Promise((resolve) => setImmediate(resolve));
  const change = runtime.data.change("note", () => ["next"]);
  host({ sok: 1, id: lastId(posted), result: { a: 1, b: 2 } });
  await settle();
  host({ sok: 1, id: lastId(posted), result: false });
  await settle();
  host({ sok: 1, id: lastId(posted), result: { a: 1, b: 2 } });
  await assert.rejects(change, /^Error: runtime\.data\.change note: the store refused the value that it answered$/);
  assert.equal(posted.filter((message) => message.command === "runtime.data.replace").length, 1);
});

test("runtime.data.change fails after 64 reads when other writers keep changing the value", async (t) => {
  const { posted, host } = setup(t);
  const { runtime } = createViewBridge({ handler: viewHandler((message) => posted.push(message)), report: () => {} });
  const settle = () => new Promise((resolve) => setImmediate(resolve));
  const change = runtime.data.change("note", () => ["next"]);
  const failed = assert.rejects(change, /^Error: runtime\.data\.change note: other writers changed the value 64 times$/);
  for (let id = 1; id <= 128; id += 2) {
    host({ sok: 1, id: lastId(posted), result: [`value ${id}`] });
    await settle();
    host({ sok: 1, id: lastId(posted), result: false });
    await settle();
  }
  await failed;
  assert.equal(posted.filter((message) => message.command === "runtime.data.get").length, 64);
});

test("runtime.log.levels of a document without start levels is refused", (t) => {
  const { posted } = setup(t);
  const { runtime } = createViewBridge({ handler: viewHandler((message) => posted.push(message)), report: () => {} });
  assert.throws(() => runtime.log.levels(), /^Error: view probe has no start levels$/);
});

test("runtime.settings.read reads the settings of the plugin and runtime.settings.on subscribes once", async (t) => {
  const { posted, host } = setup(t);
  const seen = [];
  const { runtime } = createViewBridge({ handler: viewHandler((message) => posted.push(message)), report: () => {} });
  const read = runtime.settings.read();
  assert.deepEqual(posted.at(-1), { sok: 1, id: lastId(posted), command: "runtime.settings.read", params: null });
  host({ sok: 1, id: lastId(posted), result: { home: "soksak://core/start" } });
  assert.deepEqual(await read, { home: "soksak://core/start" });
  const off = runtime.settings.on((values) => seen.push(values));
  assert.deepEqual(posted.at(-1), { sok: 1, id: lastId(posted), command: "runtime.settings.on", params: null });
  host({ sok: 1, id: lastId(posted), result: null });
  await off;
  await runtime.settings.on(() => {});
  assert.equal(posted.filter((message) => message.command === "runtime.settings.on").length, 1);
  host({ sok: 1, event: "settings", data: { home: "soksak://core/start" } });
  assert.deepEqual(seen, [{ home: "soksak://core/start" }]);
  (await off)();
  host({ sok: 1, event: "settings", data: { home: "" } });
  assert.deepEqual(seen, [{ home: "soksak://core/start" }]);
});

test("runtime.error sends the error line of the view as the call runtime.error and resolves on the reply", async (t) => {
  const { posted, host } = setup(t);
  const { runtime } = createViewBridge({ handler: viewHandler((message) => posted.push(message)), report: () => {} });
  assert.equal(typeof runtime.error, "function", "the view bridge has no runtime.error");
  const sent = runtime.error("save", "disk full");
  assert.deepEqual(posted.at(-1), { sok: 1, id: 1, command: "runtime.error", params: { where: "save", text: "disk full" } });
  host({ sok: 1, id: 1, result: null });
  assert.equal(await sent, undefined);
});

test("contributions(point) returns the connected items of the point, and fail(reason) makes one invalid through the page", async (t) => {
  const { posted, host } = setup(t);
  const bridge = createViewBridge({ handler: viewHandler((message) => posted.push(message)), report: () => {} });
  assert.equal(typeof bridge.contributions, "function", "the view bridge has no contributions");
  const read = bridge.contributions("language");
  assert.deepEqual(posted.at(-1), { sok: 1, id: lastId(posted), command: "runtime.contributions", params: { point: "language" } });
  host({ sok: 1, id: lastId(posted), result: [{ plugin: "one", index: 0, item: { name: "one" }, module: "soksak://core/modules/one.js" }] });
  const items = await read;
  assert.deepEqual(items.map(({ plugin, index, item, module }) => ({ plugin, index, item, module })),
    [{ plugin: "one", index: 0, item: { name: "one" }, module: "soksak://core/modules/one.js" }]);
  const failing = items[0].fail(new Error("extend is not a function"));
  assert.deepEqual(posted.at(-1), { sok: 1, id: lastId(posted), command: "runtime.contributions.fail",
    params: { point: "language", plugin: "one", index: 0, reason: "extend is not a function" } });
  host({ sok: 1, id: lastId(posted), result: null });
  assert.equal(await failing, undefined);
});

test("the view writer reuses the document-start page identity when later clock reads differ", { timeout: 5000 }, async (t) => {
  const { posted } = setup(t, { timeOrigins: [1_700_000_000_000.5, 1_700_000_000_111.25] });
  const reports = [];
  const handler = viewHandler((message) => posted.push(plain(message)));
  const { runtime, calls } = createViewBridge({ handler, report: (error) => reports.push(error) });
  runtime.log.info("saved", { n: 1 });
  // The log host answers the five clock reads and the batch as the host does (support/log-host.mjs).
  const events = plain(await handler.log.until((events) => events.some(({ event }) => event === "plugin.probe.saved")));
  await new Promise((resolve) => setImmediate(resolve));
  assert.equal(handler.log.calls.filter(({ params }) => params.action === "clock").length, 5, "the view did not read five clock anchors");
  assert.ok(events.every(({ page }) => page === posted[0].document), "batch identity differs from document-start ready identity");
  assert.deepEqual(events.find(({ event }) => event === "page.start").fields,
    { time_origin: 1_700_000_000_000.5, url: "soksak://probe/" });
  assert.equal(calls.openCalls().count, 0, "the batch call remained open after its reply");
  assert.deepEqual(reports.filter(({ kind }) => kind !== "open-calls"), [], "the successful batch reported an error");
});

test("the view bridge keeps the public log API and batches source-clocked records through the direct writer", { timeout: 5000 }, async (t) => {
  const { posted } = setup(t);
  const reports = [];
  const handler = viewHandler((message) => posted.push(plain(message)));
  const { runtime, calls } = createViewBridge({ handler, report: (error) => reports.push(error) });
  assert.equal(runtime.log.enabled, undefined, "the view bridge still exports runtime.log.enabled");
  let built = 0;
  runtime.log.info("saved", () => { built += 1; return { n: built }; }, { cids: ["b.1"] });
  // The log host answers the five clock reads and the batch as the host does (support/log-host.mjs).
  const events = plain(await handler.log.until((events) => events.some(({ event }) => event === "plugin.probe.saved")));
  await new Promise((resolve) => setImmediate(resolve));
  assert.equal(handler.log.calls.filter(({ params }) => params.action === "clock").length, 5, "the view did not read five clock anchors");
  assert.equal(handler.log.calls.filter(({ params }) => params.action === "batch").length, 1, "the records were not sent in one batch");
  assert.deepEqual(events.map(({ event }) => event), ["page.log.clock", "page.start", "page.theme.applied", "plugin.probe.saved"]);
  assert.ok(events.every(({ page }) => page === posted[0].document), "the batch does not use the ready page identity");
  assert.deepEqual(events[1].fields, { time_origin: posted[0].time_origin, url: "soksak://probe/" });
  assert.deepEqual(events[2].fields, { scheme: "dark", source: "start" });
  assert.deepEqual(events[3].fields, { n: 1 });
  assert.deepEqual(events[3].cids, ["b.1"]);
  assert.equal(built, 1, "the builder of a record was not run once");
  assert.equal(calls.openCalls().count, 0, "the batch call remained open after its reply");
  assert.deepEqual(reports.filter(({ kind }) => kind !== "open-calls"), [], "a successful writer reply reported an error");
});

// The host binds the surface of a view record to the view that sent it and refuses a record that names one
// (docs/spec/logging.md#view-record-delivery), so the plugin record of a surface view carries only the fields of the plugin.
test("a plugin record of a surface view reaches the host without a surface field", { timeout: 5000 }, async (t) => {
  const { posted, host } = setup(t);
  globalThis.window.sokSurface = { surface: "probe-tab", params: null, declarations: {} };
  // The surface document entries of a surface view read the visual viewport, which jsdom does not define.
  const viewport = new globalThis.window.EventTarget();
  Object.assign(viewport, { width: 400, height: 200 });
  Object.defineProperty(globalThis.window, "visualViewport", { value: viewport });
  const reports = [];
  let clockReads = 0;
  const { runtime } = createViewBridge({
    handler: { postMessage: (message) => {
      posted.push(plain(message));
      if (message.id === undefined || message.command === undefined) return;
      if (message.command === "runtime.log" && message.params.action === "clock") {
        clockReads += 1;
        queueMicrotask(() => host({ sok: 1, id: message.id, result: { ts_us: 1_000_000 + clockReads, mono_ns: 2_000_000 + clockReads } }));
      } else {
        queueMicrotask(() => host({ sok: 1, id: message.id, result: null }));
      }
    } },
    report: (error) => { if (error.kind !== "open-calls") reports.push(error); },
  });
  runtime.log.info("saved", { n: 1 });
  let batch;
  for (let turn = 0; turn < 20 && batch === undefined; turn += 1) {
    await new Promise((resolve) => setImmediate(resolve));
    batch = posted.find(({ command, params }) => command === "runtime.log" && params?.action === "batch");
  }
  assert.ok(batch, `the view did not send a batch request after ${clockReads} clock reads`);
  const record = batch.params.events.find(({ event }) => event === "plugin.probe.saved");
  assert.ok(record, `the batch holds no plugin record: ${JSON.stringify(batch.params.events.map(({ event }) => event))}`);
  assert.deepEqual(record.fields, { n: 1 }, "the plugin record of a surface view names a surface that the host refuses");
  assert.deepEqual(reports, [], "the view reported a failure");
});

/** Dispatches a cancelable keydown on the window of the view and returns the event. */
const keydown = (init) => {
  const event = new globalThis.window.KeyboardEvent("keydown", { cancelable: true, ...init });
  globalThis.window.dispatchEvent(event);
  return event;
};

test("the bridge sends no call for a key and has no shortcut table", (t) => {
  const { posted } = setup(t);
  const bridge = createViewBridge({ handler: viewHandler((message) => posted.push(message)), report: () => {} });
  const before = posted.length;
  // A workbench key, a view key and an ordinary key keep their default action: the view decides, and the bridge forwards nothing.
  for (const init of [{ key: "j", ctrlKey: true }, { key: "Escape" }, { key: "a" }, { key: "k", metaKey: true }]) {
    assert.equal(keydown(init).defaultPrevented, false, `the bridge prevented ${JSON.stringify(init)}`);
  }
  assert.equal(posted.length, before, "the bridge sent a call for a key");
  assert.equal(bridge.shortcuts, undefined, "the view bridge still has a shortcut table");
});

test("an event that no listener has is passed to no call layer and reports nothing", (t) => {
  const { host } = setup(t);
  const reports = [];
  createViewBridge({ handler: viewHandler(() => {}), report: (event) => reports.push(event) });
  host({ sok: 1, event: "probe.unlistened", data: 1 });
  assert.deepEqual(reports, []);
});

test("commands.register sends the registration call, and the page reply resolves it", async (t) => {
  const { posted, host } = setup(t);
  const { commands } = createViewBridge({ handler: viewHandler((message) => posted.push(message)), report: () => {} });
  const registered = commands.register("probe.run", () => null);
  assert.deepEqual(posted.at(-1), { sok: 1, id: 1, command: "runtime.command.register", params: { name: "probe.run" } });
  host({ sok: 1, id: 1, result: null });
  assert.equal(await registered, undefined);
});

test("a request of the page runs the registered command and replies with its result on the reply field", async (t) => {
  const { posted, host } = setup(t);
  const { commands } = createViewBridge({ handler: viewHandler((message) => posted.push(message)), report: () => {} });
  const calls = [];
  commands.register("probe.run", (params) => { calls.push(params); return { n: params.a + 1 }; });
  host({ sok: 1, id: 1, result: null });
  await new Promise((resolve) => setImmediate(resolve));
  host({ sok: 1, id: 9, command: "probe.run", params: { a: 1 }, caller: { kind: "core" } });
  await new Promise((resolve) => setImmediate(resolve));
  assert.deepEqual(calls, [{ a: 1 }]);
  assert.deepEqual(posted.at(-1), { sok: 1, reply: 9, result: { n: 2 } });
});

test("a request for a command the view did not register replies with the unregistered error", async (t) => {
  const { posted, host } = setup(t);
  createViewBridge({ handler: viewHandler((message) => posted.push(message)), report: () => {} });
  host({ sok: 1, id: 10, command: "probe.other", params: null, caller: { kind: "core" } });
  await new Promise((resolve) => setImmediate(resolve));
  assert.deepEqual(posted.at(-1), { sok: 1, reply: 10, error: { code: 1002, message: "view command probe.other is not registered" } });
});

// A forwarded core document exposure request that the view has no handler for is answered with the refusal, so each request gets
// its answer (docs/spec/plugin-processes.md, rule 4). A document without window.sokSurface has no such handler.
test("a core document exposure request without a handler is answered with the refusal", async (t) => {
  const { posted, host } = setup(t);
  createViewBridge({ handler: viewHandler((message) => posted.push(message)), report: () => {} });
  host({ sok: 1, event: "exposure-request",
    data: { id: 9, surface: "probe-tab", method: "status.get", params: { name: "core.surface.document" } } });
  await new Promise((resolve) => setImmediate(resolve));
  const reply = plain(posted.at(-1));
  assert.equal(reply.command, "runtime.native.call", `the request got no answer: ${JSON.stringify(reply)}`);
  assert.deepEqual(reply.params, { name: "exposureReply", payload: { id: 9, error: {
    code: 1002, message: "view probe has no core document exposure handler for core.surface.document" } } });
});

test("a handler that throws replies with its message as the error of the reply", async (t) => {
  const { posted, host } = setup(t);
  const { commands } = createViewBridge({ handler: viewHandler((message) => posted.push(message)), report: () => {} });
  commands.register("probe.fail", () => { throw new Error("boom"); });
  host({ sok: 1, id: 1, result: null });
  host({ sok: 1, id: 11, command: "probe.fail", params: null, caller: { kind: "core" } });
  await new Promise((resolve) => setImmediate(resolve));
  assert.deepEqual(posted.at(-1), { sok: 1, reply: 11, error: { code: -32000, message: "boom" } });
});

test("a registration that the page refuses leaves no handler, so a request for it is unregistered", async (t) => {
  const { posted, host } = setup(t);
  const { commands } = createViewBridge({ handler: viewHandler((message) => posted.push(message)), report: () => {} });
  const refused = commands.register("other.run", () => null);
  host({ sok: 1, id: 1, error: { code: 1002, message: "owner probe has not registered command other.run" } });
  await assert.rejects(refused, { message: "owner probe has not registered command other.run" });
  host({ sok: 1, id: 12, command: "other.run", params: null, caller: { kind: "core" } });
  await new Promise((resolve) => setImmediate(resolve));
  assert.deepEqual(posted.at(-1), { sok: 1, reply: 12, error: { code: 1002, message: "view command other.run is not registered" } });
});

// A message that the page posts reaches the native view as a Foundation value, which keeps NaN and Infinity as numbers that JSON cannot
// write, so the channel refuses such a message before it posts it (docs/spec/native-surfaces.md#view-surfaces, view channel item 8).
test("the channel refuses a message with a number that JSON cannot carry before it posts it", (t) => {
  const { posted } = setup(t);
  posted.length = 0;
  const channel = createViewChannel({ handler: { postMessage: (message) => posted.push(message) } });
  assert.throws(() => channel.send({ sok: 1, id: 3, command: "runtime.native.call",
    params: { name: "changed", payload: { name: "probe.count", value: Infinity, version: 1 } } }),
  { name: "TypeError", message: "view channel probe: params.payload.value is Infinity, which JSON cannot carry" });
  assert.throws(() => channel.send({ sok: 1, id: 4, command: "image.caret", params: { list: [1, Number.NaN] } }),
    { name: "TypeError", message: "view channel probe: params.list[1] is NaN, which JSON cannot carry" });
  assert.throws(() => channel.send(-Infinity),
    { name: "TypeError", message: "view channel probe: the message is -Infinity, which JSON cannot carry" });
  channel.send({ sok: 1, id: 5, command: "image.caret", params: { x: 1.5, y: -2, hidden: null } });
  assert.deepEqual(posted.map((message) => message.id), [5], "a message with a number that JSON cannot carry was posted");
});

test("a call whose params hold a number that JSON cannot carry fails without being posted", async (t) => {
  const { posted } = setup(t);
  const { exposure } = createViewBridge({ handler: viewHandler((message) => posted.push(message)), report: () => {} });
  const before = posted.length;
  // The refusal happens in the turn of the call, so the call has settled before the next turn; a posted call waits for a reply.
  const settled = exposure.changed("probe.count", Infinity, 1).then(() => "resolved", (error) => error);
  const outcome = await Promise.race([settled, new Promise((resolve) => setImmediate(() => resolve("pending")))]);
  assert.ok(outcome instanceof TypeError, `the call was not refused: ${outcome}`);
  assert.equal(outcome.message, "view channel probe: params.payload.value is Infinity, which JSON cannot carry");
  assert.equal(posted.length, before, `the refused call was posted: ${JSON.stringify(posted.slice(before))}`);
});

test("a command whose result holds a number that JSON cannot carry replies with the refusal as its error", async (t) => {
  const { posted, host } = setup(t);
  const { commands } = createViewBridge({ handler: viewHandler((message) => posted.push(message)), report: () => {} });
  commands.register("probe.measure", () => ({ ratio: -Infinity }));
  host({ sok: 1, id: 1, result: null });
  await new Promise((resolve) => setImmediate(resolve));
  host({ sok: 1, id: 13, command: "probe.measure", params: null, caller: { kind: "core" } });
  await new Promise((resolve) => setImmediate(resolve));
  assert.deepEqual(posted.at(-1), { sok: 1, reply: 13, error: { code: -32000,
    message: "view channel probe: result.ratio is -Infinity, which JSON cannot carry" } });
});

test("a view record that the host refuses is reported, and so is its refused error line", async (t) => {
  const { posted, host } = setup(t);
  const reports = [];
  let clockReads = 0;
  const { runtime } = createViewBridge({
    handler: { postMessage: (message) => {
      posted.push(message);
      if (message.command === "runtime.log" && message.params.action === "clock") {
        clockReads += 1;
        queueMicrotask(() => host({ sok: 1, id: message.id, result: { ts_us: 1_000_000 + clockReads, mono_ns: 2_000_000 + clockReads } }));
      } else if (message.command === "runtime.log") {
        queueMicrotask(() => host({ sok: 1, id: message.id, error: { code: -32000, message: "log refused" } }));
      } else if (message.command === "runtime.error") {
        queueMicrotask(() => host({ sok: 1, id: message.id, error: { code: -32000, message: "error refused" } }));
      }
    } },
    report: (event) => reports.push(event),
  });
  runtime.log.info("saved", { n: 1 });
  await new Promise((resolve) => setImmediate(resolve));
  await new Promise((resolve) => setImmediate(resolve));
  // The report also receives the counts and losses of the calls, which have no where.
  const refused = reports.filter((event) => event.where !== undefined);
  assert.equal(refused.length, 1, "the refused record is reported once, with its refused error line");
  assert.equal(refused[0].where, "log batch");
  assert.match(refused[0].text, /batch of \d+ events failed: log refused/);
  assert.equal(refused[0].error?.message, "error refused");
});

test("runtime.command sends a command name through the view call route and resolves on the reply", async (t) => {
  const { posted, host } = setup(t);
  const { runtime } = createViewBridge({ handler: viewHandler((message) => posted.push(message)), report: () => {} });
  assert.equal(typeof runtime.command, "function", "the view bridge has no runtime.command");
  const sent = runtime.command("core.picker.close", {});
  assert.deepEqual(posted.at(-1), { sok: 1, id: 1, command: "core.picker.close", params: {} });
  host({ sok: 1, id: 1, result: "closed" });
  assert.equal(await sent, "closed");
  assert.throws(() => runtime.command(""), /runtime\.command requires a non-empty name/);

});

test("runtime.command with surface runs the command of the plugin on that surface through runtime.command.run", async (t) => {
  const { posted, host } = setup(t);
  const { runtime } = createViewBridge({ handler: viewHandler((message) => posted.push(message)), report: () => {} });
  const sent = runtime.command("probe.go", { index: 2 }, { surface: "tab-a" });
  assert.deepEqual(posted.at(-1), { sok: 1, id: 1, command: "runtime.command.run",
    params: { name: "probe.go", params: { index: 2 }, surface: "tab-a" } });
  host({ sok: 1, id: 1, result: null });
  assert.equal(await sent, null);
  assert.throws(() => runtime.command("probe.go", null, { surface: "" }), /runtime\.command requires a non-empty surface/);
});

/**
 * Prepares a view page with one region element and a handler that answers each call of the view at once with the reply of its
 * command in replies, or null. The window gets the observers and the viewport that the composition controller reads.
 */
function compositionSetup(t, replies) {
  const { posted, host } = setup(t);
  const view = globalThis.window;
  view.document.body.innerHTML = '<div id="doc"></div><div id="picture"></div>';
  view.ResizeObserver = class { observe() {} disconnect() {} };
  view.requestAnimationFrame = () => 1;
  view.cancelAnimationFrame = () => {};
  Object.defineProperty(view, "innerWidth", { value: 800, configurable: true });
  Object.defineProperty(view, "innerHeight", { value: 600, configurable: true });
  view.visualViewport = { width: 800, height: 600 };
  // The root has no classic scroll bar, so its client size is the viewport size.
  Object.defineProperty(view.document.documentElement, "clientWidth", { get: () => view.innerWidth, configurable: true });
  Object.defineProperty(view.document.documentElement, "clientHeight", { get: () => view.innerHeight, configurable: true });
  const rect = (left, top, width, height) => ({ left, top, right: left + width, bottom: top + height, width, height });
  view.document.getElementById("doc").getBoundingClientRect = () => rect(10, 20, 300, 200);
  view.document.getElementById("picture").getBoundingClientRect = () => rect(320, 20, 400, 400);
  // runtime.log goes to the log host, which answers it as the host does (support/log-host.mjs).
  const handler = viewHandler((message) => {
    posted.push(message);
    if (typeof message.command !== "string") return;
    const reply = replies[message.command];
    queueMicrotask(() => host({ sok: 1, id: message.id, result: typeof reply === "function" ? reply(message.params) : reply ?? null }));
  });
  return { posted, host, view, handler };
}

const VIEW_DECLARATION = {
  kind: "view",
  regions: [
    { name: "doc", kind: "document", input: "native" },
    { name: "picture", kind: "image", sidecar: "@probe/sidecar", input: "dom" },
  ],
  overlays: [],
};

test("composition.create of a view attaches its declared regions and places one snapshot through view calls", async (t) => {
  const { posted, host, view, handler } = compositionSetup(t, {
    "composition.declaration": VIEW_DECLARATION,
    "document.attach": { history: false },
  });
  const bridge = createViewBridge({ handler, report: () => {} });
  assert.equal(typeof bridge.composition?.create, "function", "the view bridge has a composition");
  const composition = await bridge.composition.create({
    regions: { doc: view.document.getElementById("doc"), picture: view.document.getElementById("picture") },
    overlays: {},
    input: { picture: () => {} },
  });
  const calls = posted.filter((message) => typeof message.command === "string").map(({ command, params }) => ({ command, params }));
  assert.deepEqual(calls, [
    { command: "composition.declaration", params: null },
    { command: "document.attach", params: { name: "doc" } },
    { command: "runtime.native.on", params: { name: "document-state" } },
    { command: "runtime.native.on", params: { name: "document-message" } },
    { command: "runtime.native.on", params: { name: "document-stream" } },
    { command: "image.attach", params: { name: "picture", sidecar: "@probe/sidecar" } },
    { command: "runtime.native.on", params: { name: "image-event" } },
    { command: "composition.place", params: {
      regions: [
        { name: "doc", left: 10, top: 20, right: 490, bottom: 380, visible: true },
        { name: "picture", left: 320, top: 20, right: 80, bottom: 180, visible: true },
      ],
      overlays: [],
    } },
  ]);
  // The region handles send their operations as view calls, and the region events arrive through runtime.native.on.
  const doc = composition.region("doc");
  const states = [];
  doc.onState((state) => states.push(state));
  const imageEvents = [];
  composition.region("picture").on("compose", (event) => imageEvents.push({ name: "picture", event }));
  host({ sok: 1, event: "document-state", data: { surface: "probe-surface", document: "doc", state: { url: "https://example.test/" } } });
  host({ sok: 1, event: "document-state", data: { surface: "probe-surface", document: "other", state: { url: "https://other.test/" } } });
  const composeEvent = {
    type: "compose",
    text: "한",
    markedRange: { location: 0, length: 1 },
    selectedRange: { location: 1, length: 0 },
    replacementRange: null,
    attributed: false,
  };
  host({ sok: 1, event: "image-event", data: { surface: "probe-surface", name: "picture", event: composeEvent } });
  assert.deepEqual(plain(states), [{ url: "https://example.test/" }]);
  assert.deepEqual(imageEvents, [{ name: "picture", event: composeEvent }], "the native event subscriber receives the complete composition event unchanged");
  await doc.load("https://example.test/");
  await composition.region("picture").setCaret({ x: 1, y: 2, width: 3, height: 4 });
  assert.deepEqual(posted.slice(-2).map(({ command, params }) => ({ command, params })), [
    { command: "document.load", params: { name: "doc", url: "https://example.test/" } },
    { command: "image.caret", params: { name: "picture", x: 1, y: 2, width: 3, height: 4 } },
  ]);
  await composition.dispose();
  assert.deepEqual(posted.slice(-2).map(({ command, params }) => ({ command, params })).sort((a, b) => a.command.localeCompare(b.command)), [
    { command: "document.detach", params: { name: "doc" } },
    { command: "image.detach", params: { name: "picture" } },
  ]);
});

test("composition.create of a view refuses elements that do not match its declaration and attaches nothing", async (t) => {
  const { posted, view, handler } = compositionSetup(t, { "composition.declaration": VIEW_DECLARATION });
  const bridge = createViewBridge({ handler, report: () => {} });
  assert.equal(typeof bridge.composition?.create, "function", "the view bridge has a composition");
  await assert.rejects(
    bridge.composition.create({ regions: { doc: view.document.getElementById("doc") }, overlays: {} }),
    { message: "composition regions must exactly match the surface declaration (expected doc, picture)" },
  );
  assert.deepEqual(posted.filter((message) => typeof message.command === "string").map((message) => message.command), ["composition.declaration"]);
});

// Published producer-side bridge vectors run against createViewBridge, not the consumer fixture.
const BRIDGE_CONTRACT = JSON.parse(readFileSync(new URL("../contract/view-bridge.json", import.meta.url), "utf8"));
const BRIDGE_ACTIONS = {
  "view.bridge.ready-and-request-reply": ["create", "request", "host-reply"],
  "view.bridge.events-delivered-in-order": ["subscribe", "host-event", "host-event"],
  "view.bridge.refuses-malformed-host-message": ["create", "host-malformed"],
  "view.bridge.refuses-unsupported-page": ["create"],
  "view.bridge.tab-state-read-write": ["create", "request", "host-reply", "request", "host-reply"],
  "view.bridge.sidecar-send": ["create", "sidecar-send", "host-reply"],
  "view.bridge.sidecar-subscriptions": ["create", "sidecar-subscribe", "host-reply", "sidecar-subscribe", "host-reply", "host-event", "host-event", "host-event"],
};
// The open-call reports of the start records of a view: each of the five clock requests and the batch opens one call that its reply
// closes (support/log-host.mjs).
const START_OPEN_CALLS = Array.from({ length: 6 }, () => [1, 0]).flat();
const OPEN_CALL_COUNTS = {
  "view.bridge.ready-and-request-reply": [1, 0],
  "view.bridge.events-delivered-in-order": [],
  "view.bridge.refuses-malformed-host-message": [],
  "view.bridge.tab-state-read-write": [1, 0, 1, 0],
  "view.bridge.sidecar-send": [1, 0],
  "view.bridge.sidecar-subscriptions": [1, 0, 1, 0],
};
function assertOpenCallSequence(reports, plugin, expected) {
  const updates = reports.filter(({ kind }) => kind === "open-calls");
  assert.deepEqual(updates.map(({ count }) => count), expected);
  for (const update of updates) {
    assert.equal(update.plugin, plugin);
    if (update.count === 0) assert.equal(update.oldestStartedAt, null);
    else assert.ok(Number.isFinite(update.oldestStartedAt));
  }
}
function validateBridgeCases(cases) {
  assert.ok(Array.isArray(cases) && cases.length > 0, "view bridge contract must publish cases");
  const ids = cases.map(({ id }) => id);
  assert.equal(new Set(ids).size, ids.length, "bridge case ids must be unique");
  assert.deepEqual([...ids].sort(), Object.keys(BRIDGE_ACTIONS).sort(), "all required bridge cases must be present");
  const hostEvents = {
    "view.bridge.events-delivered-in-order": ["theme"],
    "view.bridge.sidecar-subscriptions": ["sidecar.message", "sidecar.failure"],
  };
  for (const item of cases) {
    assert.deepEqual(item.steps.map(({ action }) => action), BRIDGE_ACTIONS[item.id], item.id + " ordered actions");
    for (const step of item.steps) {
      if (step.action === "host-event") {
        assert.equal(step.input?.sok, 1, item.id + " host-event input must carry sok: 1");
        assert.ok(hostEvents[item.id]?.includes(step.input.event), item.id + " has unsupported host-event " + step.input.event);
      }
      if (step.action === "sidecar-subscribe") {
        assert.ok(["message", "failure"].includes(step.input?.kind), item.id + " has unsupported subscription kind: " + step.input?.kind);
      }
    }
  }
  const subscriptionKinds = cases.find(({ id }) => id === "view.bridge.sidecar-subscriptions").steps
    .filter(({ action }) => action === "sidecar-subscribe").map(({ input }) => input.kind);
  assert.deepEqual(subscriptionKinds, ["message", "failure"], "view.bridge.sidecar-subscriptions subscription kinds");
  const refusal = cases.find(({ id }) => id === "view.bridge.refuses-unsupported-page");
  assert.equal(refusal.steps[0].output.throws, "view channel requires a view page on soksak://<plugin id>, got https://example.test/");
}
test("view bridge contract validation rejects empty, missing, and shortened cases", () => {
  assert.throws(() => validateBridgeCases([]), /must publish cases/);
  assert.throws(() => validateBridgeCases(BRIDGE_CONTRACT.cases.slice(1)), /all required bridge cases/);
  const shortened = structuredClone(BRIDGE_CONTRACT.cases);
  shortened.find(({ id }) => id === "view.bridge.refuses-unsupported-page").steps[0].output.throws = "view channel requires a view page on soksak://<plugin id>";
  assert.throws(() => validateBridgeCases(shortened), /strictly equal/);
  const missingMarker = structuredClone(BRIDGE_CONTRACT.cases);
  delete missingMarker.find(({ id }) => id === "view.bridge.events-delivered-in-order").steps[1].input.sok;
  assert.throws(() => validateBridgeCases(missingMarker), /host-event input must carry sok: 1/);
  const unexpectedAction = structuredClone(BRIDGE_CONTRACT.cases);
  unexpectedAction.find(({ id }) => id === "view.bridge.sidecar-send").steps.splice(2, 0, { action: "ignored" });
  assert.throws(() => validateBridgeCases(unexpectedAction), /ordered actions/);
  const unknownSubscription = structuredClone(BRIDGE_CONTRACT.cases);
  unknownSubscription.find(({ id }) => id === "view.bridge.sidecar-subscriptions").steps[1].input.kind = "unknown";
  assert.throws(() => validateBridgeCases(unknownSubscription), /unsupported subscription kind/);
  const missingFailureSubscription = structuredClone(BRIDGE_CONTRACT.cases);
  missingFailureSubscription.find(({ id }) => id === "view.bridge.sidecar-subscriptions").steps[3].input.kind = "message";
  assert.throws(() => validateBridgeCases(missingFailureSubscription), /subscription kinds/);
  const unknownEvent = structuredClone(BRIDGE_CONTRACT.cases);
  unknownEvent.find(({ id }) => id === "view.bridge.events-delivered-in-order").steps[1].input.event = "unlisted.event";
  assert.throws(() => validateBridgeCases(unknownEvent), /unsupported host-event/);
});
test("published view bridge cases match calls, replies, events, and refusals", async (t) => {
  validateBridgeCases(BRIDGE_CONTRACT.cases);
  for (const item of BRIDGE_CONTRACT.cases) {
    await t.test(item.id, async (subtest) => {
      if (item.id === "view.bridge.refuses-unsupported-page") {
        setup(subtest, { url: item.steps[0].input.url });
        let actual;
        try { createViewBridge({ handler: viewHandler(() => {}), report() {} }); } catch (error) { actual = error; }
        assert.ok(actual, "unsupported page must be refused");
        assert.equal(actual.message, item.steps[0].output.throws);
        return;
      }
      const create = item.steps.find(({ action }) => action === "create");
      const { posted, host } = setup(subtest, { url: create?.input?.url ?? "soksak://probe/" });
      const reports = [];
      const handler = viewHandler((message) => posted.push(plain(message)));
      const bridge = createViewBridge({ handler, report: (event) => reports.push(event) });
      // The view writes its start records first (support/log-host.mjs); the case starts once their batch is answered, so the open
      // calls that a case counts are its own calls.
      await handler.log.until((events) => events.some(({ event }) => event === "page.theme.applied"));
      await new Promise((resolve) => setImmediate(resolve));
      assert.equal(bridge.calls.openCalls().count, 0, "the start records left a call open");
      // Each start log call (five clock requests and one batch) opens one call and its reply closes it, and nothing else is reported.
      assert.deepEqual(reports.map(({ kind }) => kind), START_OPEN_CALLS.map(() => "open-calls"), "the start records reported more than their calls");
      assertOpenCallSequence(reports, globalThis.window.location.host, START_OPEN_CALLS);
      subtest.after(async () => {
        bridge.calls.peerLost("surface-closed");
        await new Promise((resolve) => setImmediate(resolve));
        if (bridge.calls.openCalls().count > 0) bridge.calls.peerLost("surface-closed");
        bridge.calls.close();
      });
      const readyStep = item.steps.find(({ action }) => action === "create");
      if (readyStep) {
        assert.equal(posted[0]?.event === "view.ready", readyStep.output.ready);
        if (readyStep.output.plugin !== undefined) assert.equal(posted[0]?.plugin, readyStep.output.plugin);
      }
      if (item.id === "view.bridge.ready-and-request-reply") {
        assert.equal(posted[0]?.event === "view.ready", item.steps[0].output.ready);
        const reply = observeRejection(bridge.calls.request(item.steps[1].input.command, item.steps[1].input.params));
        // The published cases count from id 1; the log calls of the view share its counter, so the id comes from the call.
        const id = lastId(posted);
        assert.deepEqual(posted.at(-1), { ...item.steps[1].output, id });
        host({ ...item.steps[2].input, id });
        assert.equal(await reply, item.steps[2].output);
        assert.equal(bridge.calls.openCalls().count, 0);
      } else if (item.id === "view.bridge.refuses-malformed-host-message") {
        assert.equal(posted[0]?.event === "view.ready", item.steps[0].output.ready);
        const before = posted.length;
        host(item.steps[1].input);
        assert.deepEqual(plain(posted.slice(before)), [item.steps[1].output]);
      } else if (item.id === "view.bridge.tab-state-read-write") {
        const pending = [];
        let id;
        for (const step of item.steps.slice(1)) {
          if (step.action === "request") {
            pending.push(observeRejection(bridge.calls.request(step.input.command, step.input.params)));
            id = lastId(posted);
            assert.deepEqual(plain(posted.at(-1)), { ...step.output, id });
          } else if (step.action === "host-reply") {
            host({ ...step.input, id });
            assert.deepEqual(await pending.shift(), step.output);
            assert.equal(bridge.calls.openCalls().count, pending.length);
          }
        }
        assert.equal(pending.length, 0);
      } else if (item.id === "view.bridge.sidecar-send") {
        const steps = item.steps.slice(1);
        for (let index = 0; index < steps.length; index += 1) {
          const step = steps[index];
          if (step.action !== "sidecar-send") throw new Error("unsupported sidecar-send action " + step.action);
          const replyStep = steps[index + 1];
          assert.equal(replyStep.action, "host-reply");
          const pending = observeRejection(bridge.runtime.sidecar(step.input.sidecar).send(step.input.id, step.input.body, step.input.cids));
          let mismatch;
          const id = lastId(posted);
          try { assert.deepEqual(plain(posted.at(-1)), { ...step.output, id }); } catch (error) { mismatch = error; }
          host({ ...replyStep.input, id });
          try { assert.deepEqual(await pending, replyStep.output); } catch (error) { mismatch ??= error; }
          assert.equal(bridge.calls.openCalls().count, 0);
          index += 1;
          if (mismatch) throw mismatch;
        }
      } else if (item.id === "view.bridge.sidecar-subscriptions") {
        const received = { messages: [], failures: [] };
        const steps = item.steps.slice(1);
        for (let index = 0; index < steps.length; index += 1) {
          const step = steps[index];
          if (step.action === "sidecar-subscribe") {
            const replyStep = steps[index + 1];
            assert.equal(replyStep.action, "host-reply");
            const port = bridge.runtime.sidecar(step.input.sidecar);
            let subscribe;
            if (step.input.kind === "message") subscribe = () => port.on(step.input.id, (body) => received.messages.push(body));
            else if (step.input.kind === "failure") subscribe = () => port.onFailure(step.input.id, (reason) => received.failures.push(reason));
            else throw new Error("unsupported sidecar subscription kind " + step.input.kind);
            const subscription = observeRejection(subscribe());
            let mismatch;
            const id = lastId(posted);
            try { assert.deepEqual(plain(posted.at(-1)), { ...step.output, id }); } catch (error) { mismatch = error; }
            host({ ...replyStep.input, id });
            try { assert.equal(typeof await subscription, "function"); } catch (error) { mismatch ??= error; }
            assert.equal(bridge.calls.openCalls().count, 0);
            index += 1;
            if (mismatch) throw mismatch;
          } else if (step.action === "host-event") {
            host(step.input);
            assert.deepEqual(received, step.output);
          } else {
            throw new Error("unsupported sidecar-subscriptions action " + step.action);
          }
        }
      } else {
        const received = [];
        assert.equal(item.steps[0].input, "theme");
        const subscription = bridge.runtime.theme((value) => received.push(value));
        for (const step of item.steps.slice(1)) {
          host(step.input);
          assert.deepEqual(plain(received.at(-1)), step.output);
        }
        assert.deepEqual(plain(received), item.steps.slice(1).map((step) => step.output));
        await subscription.dispose;
      }
      assertOpenCallSequence(reports, globalThis.window.location.host, [...START_OPEN_CALLS, ...OPEN_CALL_COUNTS[item.id]]);
    });
  }
});

test("runtime.data.get and runtime.data.on name a dependency's plugin, and its changes arrive under data:<plugin>", async (t) => {
  const { posted, host } = setup(t);
  const { runtime } = createViewBridge({ handler: viewHandler((message) => posted.push(message)), report: () => {} });
  const read = runtime.data.get("note", { plugin: "other" });
  assert.deepEqual(posted.at(-1), { sok: 1, id: lastId(posted), command: "runtime.data.get", params: { key: "note", plugin: "other" } });
  host({ sok: 1, id: lastId(posted), result: "from other" });
  assert.equal(await read, "from other");
  const seen = [];
  const subscribed = runtime.data.on((change) => seen.push(change.key), { plugin: "other" });
  assert.deepEqual(posted.at(-1), { sok: 1, id: lastId(posted), command: "runtime.data.on", params: { plugin: "other" } });
  host({ sok: 1, id: lastId(posted), result: null });
  await subscribed;
  host({ sok: 1, event: "data:other", data: { key: "note" } });
  host({ sok: 1, event: "data", data: { key: "marks" } });
  assert.deepEqual(seen, ["note"], "a change of the own data does not reach a listener of a dependency");
});

// contract: service.serves-its-spec-surfaces
test("a service names a spec surface in its project data calls, and the changes of that surface arrive with it", async (t) => {
  const { posted, host } = setup(t);
  const { runtime } = createViewBridge({ handler: viewHandler((message) => posted.push(message)), report: () => {} });
  const read = runtime.data.get("rooms", { surface: "tab-spec1" });
  assert.deepEqual(posted.at(-1), { sok: 1, id: lastId(posted), command: "runtime.data.get", params: { key: "rooms", surface: "tab-spec1" } });
  host({ sok: 1, id: lastId(posted), result: 1 });
  assert.equal(await read, 1);
  const write = runtime.data.set("rooms", 2, { surface: "tab-spec1" });
  assert.deepEqual(posted.at(-1), { sok: 1, id: lastId(posted), command: "runtime.data.set", params: { key: "rooms", value: 2, surface: "tab-spec1" } });
  host({ sok: 1, id: lastId(posted), result: null });
  await write;
  const changing = runtime.data.change("rooms", (value) => value + 1, { surface: "tab-spec1" });
  await new Promise((resolve) => setImmediate(resolve));
  assert.deepEqual(posted.at(-1), { sok: 1, id: lastId(posted), command: "runtime.data.get", params: { key: "rooms", surface: "tab-spec1" } });
  host({ sok: 1, id: lastId(posted), result: 2 });
  await new Promise((resolve) => setImmediate(resolve));
  assert.deepEqual(posted.at(-1), { sok: 1, id: lastId(posted), command: "runtime.data.replace", params: { key: "rooms", base: 2, value: 3, surface: "tab-spec1" } });
  host({ sok: 1, id: lastId(posted), result: true });
  assert.equal(await changing, 3);
  const seen = [];
  const subscribed = runtime.data.on((change) => seen.push(change), { surface: "tab-spec1" });
  assert.deepEqual(posted.at(-1), { sok: 1, id: lastId(posted), command: "runtime.data.on", params: { surface: "tab-spec1" } });
  host({ sok: 1, id: lastId(posted), result: null });
  await subscribed;
  host({ sok: 1, event: "data", data: { key: "rooms", surface: "tab-spec1" } });
  host({ sok: 1, event: "data", data: { key: "rooms", surface: "tab-spec2" } });
  host({ sok: 1, event: "data", data: { key: "marks" } });
  assert.deepEqual(seen, [{ key: "rooms", surface: "tab-spec1" }], "a listener of a spec surface hears that surface only");
});

test("runtime.data.on subscribes once and passes the key of each change of the project data to every listener", async (t) => {
  const { posted, host } = setup(t);
  const { runtime } = createViewBridge({ handler: viewHandler((message) => posted.push(message)), report: () => {} });
  const seen = [];
  const first = runtime.data.on((change) => seen.push(["a", change.key]));
  const second = runtime.data.on((change) => seen.push(["b", change.key]));
  const calls = posted.filter(({ command }) => command !== undefined);
  assert.deepEqual(calls.map(({ command }) => command), ["runtime.data.on"], "the page subscription is requested once");
  host({ sok: 1, id: calls[0].id, result: null });
  const offFirst = await first;
  await second;
  host({ sok: 1, event: "data", data: { key: "marks" } });
  assert.deepEqual(seen, [["a", "marks"], ["b", "marks"]]);
  offFirst();
  host({ sok: 1, event: "data", data: { key: "names" } });
  assert.deepEqual(seen.at(-1), ["b", "names"], "a removed listener receives no later change");
});

test("runtime.program.run sends the name and the arguments as a view call, and an absent args is an empty array", async (t) => {
  const { posted, host } = setup(t);
  const { runtime } = createViewBridge({ handler: viewHandler((message) => posted.push(message)), report: () => {} });
  const reply = { code: 0, stdout: "ok", stderr: "", truncated: { stdout: false, stderr: false } };
  const run = runtime.program.run("probe-tool", ["a", "b"]);
  assert.deepEqual(posted.at(-1), { sok: 1, id: lastId(posted), command: "runtime.program.run", params: { name: "probe-tool", args: ["a", "b"] } });
  host({ sok: 1, id: lastId(posted), result: reply });
  assert.deepEqual(await run, reply);
  const bare = runtime.program.run("probe-tool");
  assert.deepEqual(posted.at(-1), { sok: 1, id: lastId(posted), command: "runtime.program.run", params: { name: "probe-tool", args: [] } });
  host({ sok: 1, id: lastId(posted), result: reply });
  await bare;
  assert.throws(() => runtime.program.run(""), /runtime.program.run requires a non-empty name/);
  assert.throws(() => runtime.program.run("probe-tool", "a"), /runtime.program.run args must be an array of texts/);
  assert.throws(() => runtime.program.run("probe-tool", ["a", 1]), /runtime.program.run args must be an array of texts/);
});

// Sets the start values of a surface view and the visual viewport that its surface document entries read, which jsdom does
// not define.
const surfaceStart = (start) => {
  globalThis.window.sokSurface = start;
  const viewport = new globalThis.window.EventTarget();
  Object.assign(viewport, { width: 400, height: 200 });
  Object.defineProperty(globalThis.window, "visualViewport", { value: viewport });
};

test("runtime.dialog sends the open call of a declared dialog with its params, and an absent params is null", async (t) => {
  const { posted, host } = setup(t);
  const { runtime } = createViewBridge({ handler: viewHandler((message) => posted.push(message)), report: () => {} });
  const open = runtime.dialog("edit", { row: 3 });
  assert.deepEqual(posted.at(-1), { sok: 1, id: lastId(posted), command: "runtime.dialog.open", params: { name: "edit", params: { row: 3 } } });
  host({ sok: 1, id: lastId(posted), result: { saved: true } });
  assert.deepEqual(await open, { saved: true }, "the open call resolves with the result of the close of the dialog");
  const bare = runtime.dialog("edit");
  assert.deepEqual(posted.at(-1), { sok: 1, id: lastId(posted), command: "runtime.dialog.open", params: { name: "edit", params: null } });
  host({ sok: 1, id: lastId(posted), result: null });
  assert.equal(await bare, null);
  assert.throws(() => runtime.dialog(""), /runtime.dialog requires a non-empty name/);
  assert.throws(() => runtime.dialog(3), /runtime.dialog requires a non-empty name/);
});

test("runtime.dialog with a signal sends the cancel of its open call when the signal aborts, and rejects with cancelled", async (t) => {
  const { posted } = setup(t);
  const { runtime } = createViewBridge({ handler: viewHandler((message) => posted.push(message)), report: () => {} });
  const controller = new AbortController();
  const open = runtime.dialog("edit", null, { signal: controller.signal });
  controller.abort();
  await assert.rejects(open, { reason: "cancelled" });
  assert.deepEqual(posted.at(-1), { sok: 1, id: 1, cancel: true });
});

test("runtime.dialog.close sends the close call with its result, and an absent result is null", async (t) => {
  const { posted, host } = setup(t);
  const { runtime } = createViewBridge({ handler: viewHandler((message) => posted.push(message)), report: () => {} });
  const close = runtime.dialog.close({ saved: true });
  assert.deepEqual(posted.at(-1), { sok: 1, id: lastId(posted), command: "runtime.dialog.close", params: { result: { saved: true } } });
  host({ sok: 1, id: lastId(posted), result: null });
  assert.equal(await close, undefined);
  const bare = runtime.dialog.close();
  assert.deepEqual(posted.at(-1), { sok: 1, id: lastId(posted), command: "runtime.dialog.close", params: { result: null } });
  host({ sok: 1, id: lastId(posted), result: null });
  await bare;
});

// The backdrop of a dialog is the generated dialogFrame of docs/spec/components/frames.json: the bridge marks the root of the document of the
// dialog and installs the stylesheet of the frames, whose rule dims the window at the chrome alpha scrim-alpha (F1987-71.46).
test("the page of a dialog surface has the backdrop on its root", async (t) => {
  const { FRAMES_STYLE } = await import("../ui-frames-style.js");
  setup(t);
  surfaceStart({ surface: "probe-dialog", params: null, declarations: {}, section: null, dialog: { name: "edit", opener: "probe-tab" } });
  createViewBridge({ handler: viewHandler(() => {}), report: () => {} });
  const doc = globalThis.window.document;
  assert.ok(doc.documentElement.classList.contains("sok-dialog"), "the root is not marked as the document of the dialog frame");
  assert.equal(doc.documentElement.style.backgroundColor, "", "the backdrop is set by hand on the root");
  assert.ok([...doc.querySelectorAll("style.sok-frame-sheet")].some((sheet) => sheet.textContent === FRAMES_STYLE), "the frames stylesheet is not installed");
  assert.match(FRAMES_STYLE, /:root\.sok-dialog \{\n {2}background: rgb\(0 0 0 \/ var\(--scrim-alpha\)\) !important;/);
});

test("the page of a tab surface has no backdrop on its root", (t) => {
  setup(t);
  surfaceStart({ surface: "probe-tab", params: null, declarations: {}, section: null, dialog: null });
  createViewBridge({ handler: viewHandler(() => {}), report: () => {} });
  assert.equal(globalThis.window.document.documentElement.classList.contains("sok-dialog"), false);
  assert.equal(globalThis.window.document.documentElement.style.backgroundColor, "");
});

test("runtime.program.run with a signal sends the cancel of its view call when the signal aborts, and rejects with cancelled", async (t) => {
  const { posted } = setup(t);
  const { runtime } = createViewBridge({ handler: viewHandler((message) => posted.push(message)), report: () => {} });
  const controller = new AbortController();
  const run = runtime.program.run("probe-tool", [], { signal: controller.signal });
  controller.abort();
  await assert.rejects(run, { reason: "cancelled" });
  assert.deepEqual(posted.at(-1), { sok: 1, id: 1, cancel: true });
});


// The dim of the frames is the chrome alpha scrim-alpha of the scrim of core, which the stylesheet of the frames declares on the root of a
// frame from the declaration (F1987-71.43, F1987-71.46).
test("the alpha of the backdrop of the frames is the chrome alpha scrim-alpha", async () => {
  const { FRAMES_STYLE } = await import("../ui-frames-style.js");
  const declared = JSON.parse(readFileSync(new URL("../workbench-declaration.json", import.meta.url), "utf8")).chrome["scrim-alpha"];
  assert.ok(FRAMES_STYLE.includes(`--scrim-alpha: ${declared};`), "the stylesheet of the frames does not declare scrim-alpha");
});
