// Checks the view document of the testing module (packages/plugin-api/testing.js): the real view bridge and the real exposure run
// over a jsdom window, the peer answers the calls of the view with the replies of a view-wire case
// (docs/spec/cases/view-wire/README.md), and the requests of the host reach the view as they do in the application.
import assert from "node:assert/strict";
import test from "node:test";
import { DEFAULT_THEME, THEME_TOKENS } from "../view-theme.js";
import { openView, turn } from "../testing.js";

const CASES = new URL("../../../docs/spec/cases/view-wire/", import.meta.url);
const START = { surface: "tab-1", params: null, origin: { directory: null }, project: null, section: null };
const DECLARATIONS = {
  status: [{ name: "probe.count", description: "The count.", schema: { type: "object" } }],
  commands: [{ name: "probe.add", description: "Adds.", params: { type: "object" }, result: { type: "null" } }],
};

test("a command of the view is run by a request of the host and its reply is the result", { timeout: 5000 }, async () => {
  const view = await openView("testing-command-request", { cases: CASES, start: START, declarations: DECLARATIONS });
  await view.bridge.commands.register("probe.add", async ({ by }) => {
    if (typeof by !== "number") throw new TypeError("probe.add requires a number");
    return null;
  });
  assert.equal(await view.run("probe.add", { by: 2 }), null);
  await assert.rejects(view.run("probe.add", { by: "x" }), /probe.add requires a number/);
  assert.deepEqual(view.calls.map(({ command }) => command).filter((command) => command === "runtime.command.register"), ["runtime.command.register"]);
  await view.close();
});

test("a status of the exposure is read and watched through the exposure request that the host forwards", { timeout: 5000 }, async () => {
  const view = await openView("testing-status-watch", { cases: CASES, start: START, declarations: DECLARATIONS });
  let value = { count: 1 };
  const listeners = new Set();
  await view.expose.status("probe.count", () => value, (listener) => { listeners.add(listener); return () => listeners.delete(listener); });
  assert.deepEqual(view.registered("status"), ["probe.count"]);
  assert.deepEqual(await view.status("probe.count"), { count: 1 });
  await view.exposed("status.watch", { name: "probe.count" });
  value = { count: 2 };
  for (const listener of listeners) listener(value);
  await turn();
  assert.deepEqual(view.changes("probe.count"), [{ count: 1 }, { count: 2 }]);
  await view.close();
});

test("a call of the view that the host refuses fails with the message of the refusal", { timeout: 5000 }, async () => {
  const view = await openView("testing-refused-call", { cases: CASES, start: START });
  await assert.rejects(view.bridge.calls.request("runtime.clipboard.read", "image"), /runtime.clipboard.read image is not served/);
  await view.close();
});

test("the events of the writer of the page are taken from its batches", { timeout: 5000 }, async () => {
  const view = await openView("testing-writer-batches", { cases: CASES, start: START });
  view.bridge.runtime.log.info("started", { n: 1 });
  const event = await view.logged("plugin.probe.started");
  assert.deepEqual(event.fields, { n: 1 });
  await view.close();
});

test("a call that the case does not record is refused and close names it", { timeout: 5000 }, async () => {
  const view = await openView("testing-refused-call", { cases: CASES, start: START });
  await assert.rejects(view.bridge.calls.request("tab.title", "x"), /testing-refused-call: step 0: call.command: the case expects "runtime.clipboard.read", the view sent "tab.title"/);
  await assert.rejects(view.close(), /testing-refused-call: step 0: call.command/);
});

test("a case that is not played to its end fails at close", { timeout: 5000 }, async () => {
  const view = await openView("testing-command-request", { cases: CASES, start: START, declarations: DECLARATIONS });
  await assert.rejects(view.close(), /testing-command-request: \d+ steps of the case were not played/);
});

test("openView without the folder of its cases rejects with a TypeError that names the option", { timeout: 5000 }, async () => {
  await assert.rejects(openView("testing-command-request", { start: START }), {
    name: "TypeError",
    message: "openView requires the case folder `cases` as a URL or the host fixtures `host`, found undefined",
  });
});

// The view window observes its targets as the layout places them: a target reports at observe, reports again on each scroll of the
// document, and a target that is unobserved or of a disconnected observer reports no more.
test("an IntersectionObserver of the view reports each target at observe and again on each scroll of the document", { timeout: 5000 }, async () => {
  const rects = new Map();
  const view = await openView("testing-writer-batches", {
    cases: CASES, start: START, layout: { width: 400, height: 300, rect: (element) => rects.get(element) },
  });
  // The case plays the start of the view and its event batch; the observer checks follow it.
  view.bridge.runtime.log.info("started", { n: 1 });
  await view.logged("plugin.probe.started");
  const { window } = view;
  const near = window.document.createElement("div");
  const far = window.document.createElement("div");
  const edge = window.document.createElement("div");
  rects.set(near, { left: 10, top: 10, right: 110, bottom: 60 });
  rects.set(far, { left: 0, top: 400, right: 100, bottom: 450 });
  rects.set(edge, { left: 400, top: 0, right: 450, bottom: 10 });
  const reports = [];
  const observer = new window.IntersectionObserver((entries) => {
    for (const entry of entries) reports.push({ target: entry.target, isIntersecting: entry.isIntersecting });
  });
  observer.observe(near);
  observer.observe(far);
  observer.observe(edge);
  assert.deepEqual(reports, [
    { target: near, isIntersecting: true },
    { target: far, isIntersecting: false },
    { target: edge, isIntersecting: true },
  ], "a target reports at observe, and a rectangle that touches the view box intersects it");

  reports.length = 0;
  rects.set(near, { left: 0, top: 310, right: 100, bottom: 360 });
  window.document.dispatchEvent(new window.Event("scroll"));
  assert.deepEqual(reports, [
    { target: near, isIntersecting: false },
    { target: far, isIntersecting: false },
    { target: edge, isIntersecting: true },
  ], "a scroll of the document reports each observed target again");

  reports.length = 0;
  observer.unobserve(near);
  window.document.dispatchEvent(new window.Event("scroll"));
  assert.deepEqual(reports.map((entry) => entry.target), [far, edge], "an unobserved target reports no more");

  reports.length = 0;
  observer.disconnect();
  window.document.dispatchEvent(new window.Event("scroll"));
  assert.deepEqual(reports, [], "a disconnected observer reports no more");
  await view.close();
});

// The testing host starts a view with the theme that core sends: every theme token of core (themeTokens of workbench.json) with its value
// in the default settings, set on the root of the view document (docs/spec/settings.md#theme-tokens).
test("the testing host sets every theme token of core on the root of the view", async () => {
  const view = await openView("probe", { host: {}, start: START, declarations: DECLARATIONS });
  // The view bridge applies the start theme when the view builds it, as a page module does.
  assert.ok(view.bridge);
  const root = view.window.document.documentElement;
  // view-theme.js is generated from themeTokens of workbench.json, and check-generated-copies holds it to that source.
  const declared = [...THEME_TOKENS];
  assert.ok(declared.length > 0);
  const missing = declared.filter((name) => root.style.getPropertyValue(name) === "");
  assert.deepEqual(missing, [], "the view root lacks theme tokens");
  for (const name of declared) assert.equal(root.style.getPropertyValue(name), DEFAULT_THEME.tokens[name], name);
  assert.equal(root.style.colorScheme, DEFAULT_THEME.scheme);
  await view.close();
});
