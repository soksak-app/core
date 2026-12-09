import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import { selectPageWire } from "@soksak/runtime";
import { createPageClock } from "./runtime/page-clock.js";
import { recordsOf } from "./support/records.mjs";

test("the debug copy shares the foreground toast of the window and forwards its close once", { timeout: 10000 }, async (t) => {
  const wire = selectPageWire("error-toast-debug");
  // The host places the debug modal over the window, records the state file and lists no file; the show waits for its release.
  wire.declareReply("overlayShow", { result: { x: 0, y: 0, w: 800, h: 600 } });
  wire.declareReply("debugRecord", { result: { path: "logs/state.json" } });
  wire.declareReply("debugFiles", { result: [] });
  // The page markup and the settings connection draw the shell, whose modules read host, so they are imported after the case is selected
  // (selectPageWire).
  const { pageMarkup } = await import("./support/page-markup.mjs");
  const { connectSettingsWithAppearance } = await import("./support/settings-connect.mjs");
  const markup = pageMarkup();
  const dom = new JSDOM(markup, { url: "http://localhost/" });
  const copy = new JSDOM('<body><div role="dialog" id="copy"></div></body>');
  const { window } = dom;
  const { document } = window;
  window.matchMedia = (query) => ({ media: query, matches: true, addEventListener() {}, removeEventListener() {} });
  Object.assign(globalThis, {
    window, document, CSS: { escape: (value) => value }, innerWidth: 800, innerHeight: 600,
    addEventListener: window.addEventListener.bind(window),
    getComputedStyle: window.getComputedStyle.bind(window),
  });
  document.adoptedStyleSheets = [];
  const style = document.createElement("style");
  style.textContent = ".dbg-card { border-top-color: rgb(1, 2, 3); background-color: rgb(4, 5, 6); }";
  document.head.append(style);
  t.after(() => { dom.window.close(); copy.window.close(); });
  const { installExposure, registry } = await import("../exposure.js");
  installExposure(JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")));
  const { installErrorExposure } = await import("../core-exposure.js");
  const errors = installErrorExposure();
  const { orderedCallsAnswered } = await import("../host.js");
  const { idle: keyboardIdle } = await import("../keyboard.js");
  const { flushEvents } = await import("../page-log.js");
  const { onAnswer } = await import("../card.js");
  const { onToastChange, pageClock } = await import("../tab-reports.js");
  // The drawn bar of a toast carries its remaining time, which the case compares. The store reads the page clock of the test, so the
  // run time of the test moves no remaining time; the dismissal still runs on the timer of the page (test/runtime/page-clock.js).
  const clock = createPageClock();
  const realNow = pageClock.now;
  pageClock.now = clock.now;
  t.after(() => { pageClock.now = realNow; });
  const { updateContent } = await import("../overlay-content.js");
  const debug = await import("../debug-ui.js");

  const message = "The workspace could not be saved";
  const source = (origin) => errors.show(message, "", origin, `${origin} origin`);
  source("layout");
  source("activity");
  await flushEvents();

  const root = copy.window.document.querySelector("#copy");
  function copied(name, id) {
    const call = wire.calls.findLast(({ name: method, payload }) => method === name && payload.id === id);
    assert.ok(call, `the native ${id} document was not sent`);
    updateContent(root, call.payload.html);
    const toast = root.querySelector(".toast");
    assert.equal(root.querySelectorAll('[data-expose="core.notices.close"]').length, 1, `the native ${id} copy must have one close control`);
    // The title is the message, with the count of its merged occurrences after it (docs/spec/notifications.md#toasts).
    assert.match(toast.querySelector(".toast__title").textContent, new RegExp(`^${message}( ×\\d+)?$`));
    assert.equal(document.querySelectorAll(".toast__close").length, 1);
    assert.equal(document.querySelector(`#${id} .toast`)?.closest('[role="dialog"]')?.id, id);
    // The close control is the one that answers with the key of the notice; the actions of the toast come before it.
    return toast.querySelector(".toast__close");
  }

  // The settings tab shows the error in the toast of the window, and opens no copy.
  assert.ok(document.querySelector("body > #toasts .toast"));

  errors.withdraw("layout");
  assert.equal(errors.newest(), message);
  wire.holdNext("overlayShow");
  await debug.openDebug();
  assert.equal(debug.debugState().recorded, "logs/state.json");
  // The state and file listing can finish while the native modal is opening. Its ordered updates wait for that reply.
  wire.release("overlayShow");
  await orderedCallsAnswered();
  const previous = copied("overlayUpdate", "debug");
  const previousKey = previous.dataset.key;
  // The common settings turn on the automatic dismissal, as a settings snapshot of the host does.
  // The switch changes through set on the connected store of this test, so the refresh applies it and announces it to the notice store.
  const settingsModule = await import("../settings.js");
  const memory = { common: {}, projects: [] };
  await connectSettingsWithAppearance(t, settingsModule.connectSettings, {
    snapshot: async () => structuredClone(memory),
    settings: async (id, values) => { memory.common = { ...memory.common, ...values }; },
    onChange: () => () => {},
  });
  // The dismissal runs on the timer of the page; the test waits for the change of the toasts that removes the last one.
  const dismissed = new Promise((resolve) => {
    const stop = onToastChange(() => { if (errors.newest() === null) { stop(); resolve(); } });
  });
  await settingsModule.set({ autoDismissProblemToasts: true, problemToastDismissSeconds: 1 }, "common", "test");
  let dismissals = 0;
  registry.watch((name) => { if (name === "core.notices.close") dismissals++; });
  const answers = [];
  onAnswer(copy.window.document, (key, value) => answers.push({ key, value }));
  await dismissed;
  await orderedCallsAnswered();
  assert.equal(errors.newest(), null);
  errors.withdraw("activity");
  source("activity");
  await orderedCallsAnswered();
  assert.equal(errors.newest(), message);

  // The copied document can still have the old control until it processes the newer overlay updates.
  previous.click();
  assert.deepEqual(answers, [{ key: previousKey, value: "" }]);
  wire.deliverNotice({ event: "overlay-pick", payload: { id: "debug", key: "notice-1", value: "" } });
  assert.equal(dismissals, 0, "the obsolete key did not issue a dismiss command for the newer occurrence");
  assert.equal(errors.newest(), message);
  assert.throws(() => wire.deliverNotice({ event: "overlay-pick", payload: { id: "debug", key: "missing debug key", value: "" } }), /debug control missing debug key is not in the card/);

  const button = copied("overlayUpdate", "debug");
  assert.notEqual(button.dataset.key, previousKey);
  button.click();
  assert.deepEqual(answers.at(-1), { key: button.dataset.key, value: "" });
  wire.deliverNotice({ event: "overlay-pick", payload: { id: "debug", key: "notice-2", value: "" } });
  await registry.commandsEnded();
  await orderedCallsAnswered();
  assert.equal(dismissals, 1);
  const update = wire.calls.findLast(({ name, payload }) => name === "overlayUpdate" && payload.id === "debug");
  updateContent(root, update.payload.html);
  assert.equal(root.querySelector(".toast"), null, "the copied toast is removed when dismissed");
  assert.equal(errors.text("activity"), message);
  source("activity");

  debug.closeDebug();
  await keyboardIdle();
  await orderedCallsAnswered();
  assert.equal(document.querySelector(".toast"), null);
  await flushEvents();
  assert.deepEqual(wire.calls.flatMap(({ name, payload }) => recordsOf(name, payload)), [
    { level: "error", where: "layout origin", text: message },
    { level: "error", where: "activity origin", text: message },
    { level: "error", where: "activity origin", text: message },
  ]);
  await wire.finish();
});
