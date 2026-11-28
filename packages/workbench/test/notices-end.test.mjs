// The notice store after its view ends (docs/spec/notifications.md): a timer of a notice that is still open must not run once the view has ended.
import assert from "node:assert/strict";
import { test } from "node:test";
import { createNotices } from "../notices.js";

test("a notice timer that is still running when the view ends does not redraw the view", async () => {
  let changes = 0;
  const store = createNotices({
    settings: () => false,
    view: globalThis,
    log: () => {},
    onChange: () => { changes += 1; },
  });
  store.show({ kind: "info", title: "saved", text: "saved", origin: "home" });
  const changesBeforeEnd = changes;
  store.end();
  // The info toast closes at its declared time, so this wait covers the expiry with real time and no fake timers.
  await new Promise((resolve) => globalThis.setTimeout(resolve, 6000));
  assert.equal(changes, changesBeforeEnd, "a timer that ran after the view ended changed the store");
});
