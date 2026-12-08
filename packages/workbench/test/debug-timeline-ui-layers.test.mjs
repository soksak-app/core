import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { open, startPage, slowRow, logPage } from "./support/debug-timeline.mjs";

test("the layer choices of the timeline are every layer of the event contract, the workbench included, and the declarations list the same", async () => {
  const { ui, wire, close } = await open("debug-timeline-ui-layers", {
    replies: { logQuery: [startPage(), logPage([slowRow()], { lines: 1, tail: { "host-a": 3 } })] },
  });
  try {
    await ui.showDebugTimeline();
    const layers = ["all", "native", "host", "workbench", "page", "plugin", "sidecar", "sok"];
    const select = document.querySelector('[data-expose="core.debug.timeline.layer"]');
    assert.ok(select.matches("button.set-select[aria-haspopup=listbox]"), select.outerHTML);
    assert.deepEqual(JSON.parse(select.dataset.choices).map(([value]) => value), layers);
    const exposure = JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8"));
    const status = exposure.exposes.status.find(({ name }) => name === "core.debug");
    const command = exposure.exposes.commands.find(({ name }) => name === "core.debug.timeline.filter");
    assert.deepEqual(status.schema.properties.timeline.properties.layer.enum, layers);
    assert.deepEqual(command.params.properties.layer.enum, layers);
    // The choice of an option of the open list runs the filter with its value, and the box shows the chosen layer. The test runs the
    // command as the core exposure does, on the view that it opened.
    const { registry } = await import("../exposure.js");
    registry.command("core.debug.timeline.filter", (change) => ui.filterDebugTimeline(change));
    // jsdom has no layout, so it has no scrollIntoView, which the highlight of the open list calls.
    document.defaultView.Element.prototype.scrollIntoView = () => {};
    select.click();
    select.parentElement.querySelector(".set-pop").children[layers.indexOf("workbench")].click();
    await new Promise((resolve) => setImmediate(resolve));
    assert.equal(ui.debugState().timeline.layer, "workbench");
    assert.equal(select.getAttribute("value"), "workbench");
    assert.equal(select.querySelector(".set-select__v").textContent, "workbench");
  } finally {
    await close();
  }
  await wire.finish();
});
