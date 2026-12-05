// The screen watch of an owned session through the view bridge, the view calls and the page subscriptions, in the host mode of the
// testing module: runtime.session.watch refuses a session that is not text, a session that the window does not hold and a session of
// another owner; each change of the screen calls the listener with {session}, changes that arrive while one event waits for its delivery
// are one event, the stop function ends the watch, and the end of the session ends it (docs/spec/plugins.md#owned-sessions).
import assert from "node:assert/strict";
import test from "node:test";
import { openView } from "../testing.js";

const START = { surface: "probe-surface", params: null, origin: { directory: null }, project: null, section: null };
const fixtures = () => ({
  surface: "probe-surface",
  declarations: { status: [], commands: [], element: [] },
  contributions: [],
  project: null,
  sessions: { "ses-own": "probe-surface", "ses-foreign": "other-surface" },
});

test("runtime.session.watch refuses before any watch and follows the screen of an owned session until its stop", { timeout: 5000 }, async () => {
  const view = await openView("probe", { start: START, host: fixtures() });
  try {
    const { runtime, calls } = view.bridge;
    await assert.rejects(calls.request("runtime.session.watch", { session: "" }), { message: "view call runtime.session.watch requires a non-empty session" });
    await assert.rejects(calls.request("runtime.session.unwatch", {}), { message: "view call runtime.session.unwatch requires a non-empty session" });
    await assert.rejects(runtime.session.watch("ses-gone", () => {}).ready, { message: "session ses-gone is not open" });
    await assert.rejects(runtime.session.watch("ses-foreign", () => {}).ready, { message: "session ses-foreign is owned by other-surface" });
    const seen = [];
    const stop = runtime.session.watch("ses-own", (data) => seen.push(data));
    await stop.ready;
    await view.change.screen("ses-own");
    assert.deepEqual(seen, [{ session: "ses-own" }]);
    // Two changes before the delivery of the first are one event.
    await Promise.all([view.change.screen("ses-own"), view.change.screen("ses-own")]);
    assert.deepEqual(seen, [{ session: "ses-own" }, { session: "ses-own" }]);
    stop();
    await view.settled();
    await view.change.screen("ses-own");
    assert.equal(seen.length, 2);
    // An unwatch of a session that the view does not watch changes nothing.
    assert.equal(await calls.request("runtime.session.unwatch", { session: "ses-own" }), null);
  } finally {
    await view.close();
  }
});

test("the end of an owned session ends its screen watch", { timeout: 5000 }, async () => {
  const view = await openView("probe", { start: START, host: fixtures() });
  try {
    const seen = [];
    const stop = view.bridge.runtime.session.watch("ses-own", (data) => seen.push(data));
    await stop.ready;
    await view.change.sessionEnded("ses-own");
    await view.change.screen("ses-own");
    assert.deepEqual(seen, []);
    // The page forgot the watch at the end of the session, so a new watch after the stop is refused as the session is.
    stop();
    await view.settled();
    await assert.rejects(view.bridge.runtime.session.watch("ses-own", () => {}).ready, { message: "session ses-own is not open" });
  } finally {
    await view.close();
  }
});
