import assert from "node:assert/strict";
import test from "node:test";
import { createLifecycleListener, createSharedListener } from "../runtime/listener-lifecycle.js";

test("Tauri runtime removes native event listeners when the page is unloaded", async () => {
  let pagehide;
  let beforeunload;
  let unload;
  let removed = 0;
  const listen = createLifecycleListener(async () => () => { removed++; }, {
    addEventListener(name, listener) {
      if (name === "pagehide") pagehide = listener;
      if (name === "beforeunload") beforeunload = listener;
      if (name === "unload") unload = listener;
    },
  });
  await listen("workspace-changed", () => {});
  assert.equal(removed, 0);
  pagehide();
  beforeunload();
  unload();
  assert.equal(removed, 1);
});

test("Tauri runtime removes a listener that resolves after unload", async () => {
  let pagehide;
  let resolveRegistration;
  let removed = 0;
  const listen = createLifecycleListener(() => new Promise((resolve) => { resolveRegistration = resolve; }), {
    addEventListener(name, listener) { if (name === "pagehide") pagehide = listener; },
  });
  const registration = listen("workspace-changed", () => {});
  pagehide();
  resolveRegistration(() => { removed++; });
  await registration;
  assert.equal(removed, 1);
});

test("the listeners of one event share one native listener, which outlives the end of each listener", async () => {
  const registered = [];
  let removed = 0;
  const listen = createSharedListener(async (event, deliver) => {
    registered.push([event, deliver]);
    return () => { removed++; };
  });
  const received = [];
  const offA = await listen("document-state", (value) => received.push(["a", value]));
  await listen("document-state", (value) => received.push(["b", value]));
  await listen("document-message", (value) => received.push(["c", value]));
  assert.deepEqual(registered.map(([event]) => event), ["document-state", "document-message"]);
  offA();
  offA();
  registered[0][1](1);
  assert.deepEqual(received, [["b", 1]]);
  assert.equal(removed, 0, "the end of a listener removed the shared native listener");
});

test("a shared listener that throws stops no other listener of the event, and its error reaches the page", async () => {
  let deliver;
  const listen = createSharedListener(async (_event, fn) => { deliver = fn; return () => {}; });
  const received = [];
  const reported = [];
  globalThis.reportError = (error) => reported.push(error.message);
  try {
    await listen("document-state", () => { throw new Error("listener failed"); });
    await listen("document-state", (value) => received.push(value));
    deliver(7);
  } finally {
    delete globalThis.reportError;
  }
  assert.deepEqual(received, [7]);
  assert.deepEqual(reported, ["listener failed"]);
});

test("a listener that an earlier listener of the same event ends receives nothing more", async () => {
  let deliver;
  const listen = createSharedListener(async (_event, fn) => { deliver = fn; return () => {}; });
  const received = [];
  let offB;
  await listen("document-state", () => offB());
  offB = await listen("document-state", (value) => received.push(value));
  deliver(1);
  assert.deepEqual(received, []);
});

test("a failed native registration rejects its listeners and the next listener registers again", async () => {
  let attempts = 0;
  const listen = createSharedListener(async () => {
    attempts++;
    if (attempts === 1) throw new Error("listen refused");
    return () => {};
  });
  await assert.rejects(listen("document-state", () => {}), /listen refused/);
  const off = await listen("document-state", () => {});
  assert.equal(typeof off, "function");
  assert.equal(attempts, 2);
});

test("the shared native listeners end when the page unloads", async () => {
  let pagehide;
  let removed = 0;
  const native = createLifecycleListener(async () => () => { removed++; }, {
    addEventListener(name, listener) { if (name === "pagehide") pagehide = listener; },
  });
  const listen = createSharedListener(native);
  await listen("document-state", () => {});
  await listen("document-state", () => {});
  pagehide();
  assert.equal(removed, 1);
});
