// Checks that the page lists the errors of the refused stored files of a workspace snapshot, so it shows each of them and
// starts (docs/spec/projects.md#settings).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";

import { storedFileErrors } from "../host-store.js";
import { pageMarkup } from "./support/page-markup.mjs";

const html = pageMarkup();

test("a snapshot lists the error of a refused projects.json and of a refused settings.json", { timeout: 1000 }, () => {
  assert.deepEqual(storedFileErrors({ projects: [], common: {} }), []);
  assert.deepEqual(storedFileErrors({ projects: [], common: {}, projectsError: "p: projects.json: format must be 3" }),
    ["p: projects.json: format must be 3"]);
  assert.deepEqual(storedFileErrors({ projects: [], common: {}, projectsError: "p: bad", settingsError: "s: settings.json: format must be 1" }),
    ["p: bad", "s: settings.json: format must be 1"]);
});

test("the start shows the errors of the refused stored files through the window display before the settings connect", { timeout: 1000 }, () => {
  const pageStart = readFileSync(new URL("../page-start.js", import.meta.url), "utf8");
  assert.match(pageStart, /await startRead\.then\(\(snapshot\) => \{ for \(const text of storedFileErrors\(snapshot\)\) showError\(text\); \}\);/);
  assert.ok(pageStart.indexOf("storedFileErrors(snapshot)") < pageStart.indexOf("await connectSettings(storage, startRead)"),
    "the start connects the settings before it shows the errors of the refused files");
  assert.match(html, /startPageStores\(storage, projects, \{ showError,/);
  assert.ok(!html.includes("storedFileErrors(start.workspace)"), "the start document still shows the errors itself");
});

test("the actual start document shows and exposes a dismissible failed workspace toast before the project home starts", async (t) => {
  const dom = new JSDOM(html, { url: "http://localhost/" });
  const { window } = dom;
  const { document } = window;
  window.matchMedia = (query) => ({
    media: query, matches: true, addEventListener() {}, removeEventListener() {},
  });
  Object.assign(globalThis, {
    window, document, addEventListener: window.addEventListener.bind(window),
    getComputedStyle: window.getComputedStyle.bind(window), CSS: window.CSS,
    MouseEvent: window.MouseEvent, PointerEvent: window.PointerEvent,
  });
  t.after(() => dom.window.close());
  const { installExposure, registry } = await import("../exposure.js");
  const { rawConsole } = await import("../page-log.js");
  const { reportUncaught } = await import("../page-layout.js");
  const { installErrorExposure } = await import("../core-exposure.js");
  const error = "could not open the workspace";
  const log = t.mock.method(rawConsole, "error", () => {});
  const bindings = {
    installErrorExposure, reportUncaught,
    document, globalThis: window, start: { error }, chrome: false, window,
    storedFileErrors, installExposure,
    exposureFile: JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")),
    nameWindow() { assert.fail("a failed start continued to initialise the workspace"); },
  };
  const startScript = document.querySelector("script[blocking=render]").textContent
    .split("installTokens(document.documentElement);")[1].split("// An installed plugin")[0];
  const AsyncFunction = Object.getPrototypeOf(async () => {}).constructor;
  const execute = new AsyncFunction(...Object.keys(bindings), startScript);
  const pending = Symbol("the exported start is waiting for a reload");
  assert.equal(await Promise.race([execute(...Object.values(bindings)), Promise.resolve(pending)]), pending);
  assert.equal(document.querySelector(".toast__title")?.textContent, error);
  assert.equal(log.mock.callCount(), 1);
  // The center keeps the error entry after its toast closes (docs/spec/notifications.md#toasts).
  const read = () => registry.handle({ method: "status.get", params: { name: "core.notices" } });
  const [entry] = (await read()).result.entries;
  assert.equal(entry.title, error);
  await registry.run("core.notices.close", { id: entry.id });
  assert.equal(document.querySelector(".toast"), null);
  assert.equal((await read()).result.entries[0].title, error);
});
