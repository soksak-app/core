// Checks the subscription of a service to the view events of the plugin UI protocol (docs/spec/plugin-ui.md#messages): core sends
// ui.mounted, ui.unmounted, ui.rows and ui.scrolled to a service that subscribed with ui.on, and the SDK of the service hands each to the
// listeners of runtime.native.on of its name. The call runtime.native.on of one of these names is answered null for a service without a
// subscription of the host, because ui.on is the subscription, and it is refused to every other view.
import assert from "node:assert/strict";
import test from "node:test";
import { answerViewCall, SPEC_EVENTS } from "../view-answer.js";

const NAMES = ["ui.mounted", "ui.unmounted", "ui.rows", "ui.scrolled"];

/** The options of answerViewCall for the view surface whose runtime records each native subscription in subscribed. */
function optionsOf(surface, subscribed) {
  return {
    plugin: "probe",
    surface,
    pending: new Map(),
    emitEvent() {},
    runtime: { subscribe: { native: (name) => { subscribed.push(name); return null; } } },
  };
}

test("the view events of the plugin UI protocol are exactly ui.mounted, ui.unmounted, ui.rows and ui.scrolled", () => {
  assert.ok(SPEC_EVENTS instanceof Set, "view-answer.js exports SPEC_EVENTS as a Set");
  assert.deepEqual([...SPEC_EVENTS].sort(), [...NAMES].sort());
});

test("a service subscribes to each view event of the plugin UI protocol, which registers no host subscription", async () => {
  const subscribed = [];
  for (const [id, name] of NAMES.entries()) {
    const answer = await answerViewCall({ id: id + 1, command: "runtime.native.on", params: { name } }, optionsOf("service/main/probe", subscribed));
    assert.equal(answer, null, name);
  }
  assert.deepEqual(subscribed, [], "ui.on is the subscription of these events, so the host registers none");
});

test("a view that is not a service is refused the view events of the plugin UI protocol", async () => {
  const subscribed = [];
  for (const [id, name] of NAMES.entries()) {
    await assert.rejects(
      answerViewCall({ id: id + 1, command: "runtime.native.on", params: { name } }, optionsOf("probe-surface", subscribed)),
      { message: `native event ${name} is served only to a service` },
    );
  }
  assert.deepEqual(subscribed, []);
});
