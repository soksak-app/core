// The error of the event activity of the background session of a tab takes the source `background activity <tab>`, apart from the source
// `activity <tab>` of the statuses of the surface of the tab, so a valid value of one sender withdraws only its own error
// (docs/spec/activity.md#activity-of-a-tab).
import assert from "node:assert/strict";
import test from "node:test";
import { JSDOM } from "jsdom";
import { pageMarkup } from "./support/page-markup.mjs";

test("the error of the background session of a tab takes its own source, which its valid value and its end withdraw", { timeout: 5000 }, async (t) => {
  const dom = new JSDOM(pageMarkup(), { url: "http://localhost/" });
  dom.window.matchMedia = (query) => ({ media: query, matches: true,
    addEventListener: () => {}, removeEventListener: () => {} });
  globalThis.window = dom.window;
  globalThis.document = dom.window.document;
  globalThis.getComputedStyle = dom.window.getComputedStyle.bind(dom.window);
  globalThis.CSS = dom.window.CSS;
  globalThis.PointerEvent = dom.window.PointerEvent;
  globalThis.MouseEvent = dom.window.MouseEvent;
  globalThis.addEventListener = dom.window.addEventListener.bind(dom.window);
  t.after(() => dom.window.close());
  const { endBackgroundProgram, onActivityError, setBackgroundActivity } = await import("../core-exposure.js");
  const shown = [];
  onActivityError((where, text) => shown.push([where, text]));
  const late = "@scope/vt reports activity on tab t3: activity value \"late\" is not one of attention, running, failed, idle";
  setBackgroundActivity("t3", "@scope/vt", "late");
  assert.deepEqual(shown, [["background activity t3", late]]);
  setBackgroundActivity("t3", "@scope/vt", "idle");
  assert.deepEqual(shown.at(-1), ["background activity t3", null], "a valid value withdraws the error of the session");
  setBackgroundActivity("t3", "@scope/vt", "late");
  endBackgroundProgram("t3");
  assert.deepEqual(shown.slice(2), [["background activity t3", late], ["background activity t3", null]],
    "the end of the session withdraws its error");
});
