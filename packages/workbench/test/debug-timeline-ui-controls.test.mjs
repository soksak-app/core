import assert from "node:assert/strict";
import test from "node:test";
import { open, startPage } from "./support/debug-timeline.mjs";

test("every interactive element of the timeline points to a declared command and has an element name", async () => {
  const { ui, wire, close } = await open("debug-timeline-ui-controls", { replies: { logQuery: startPage() } });
  try {
    await ui.showDebugTimeline();
    const controls = [...document.querySelectorAll(".dbg-card button, .dbg-card input, .dbg-card select")];
    for (const el of controls) {
      assert.ok(el.dataset.command, `${el.outerHTML} has no command`);
      assert.ok(el.dataset.expose, `${el.outerHTML} has no element name`);
    }
    assert.equal(document.querySelector('[data-expose="core.debug.timeline.older"]').dataset.command, "core.debug.timeline.older");
    // The filters are the Text and Select parts of the settings (docs/spec/settings.md#controls), not controls of the card.
    assert.equal(document.querySelectorAll(".dbg-card select, .dbg-card .set-text").length, 0);
    const filters = [...document.querySelectorAll(".dbg-card__timeline [data-set]")];
    for (const el of filters) assert.ok(el.matches("input.set-input, button.set-select[aria-haspopup=listbox]"), el.outerHTML);
    assert.deepEqual(filters.map((el) => el.dataset.set).toSorted(), ["channel", "cid", "class", "event", "event_prefix", "from", "layer", "level", "run", "session", "surface", "text", "to"]);
    for (const el of filters) {
      assert.equal(el.dataset.command, "core.debug.timeline.filter");
      assert.equal(el.dataset.value, el.dataset.set);
      assert.equal(el.dataset.expose, `core.debug.timeline.${el.dataset.set.replace("_", "-")}`);
    }
  } finally {
    await close();
  }
  await wire.finish();
});
