// A native drag of `diagnostics.drag` reaches the window as a person's drag: each round trip presses once, moves with the button
// held at each step and releases once, and each press follows the presentation of the current layout (docs/spec/endpoint.md).
// On a host whose workbench records the steps of its native callbacks (`host.frame.step`, the mygo host), the window received
// one mouseDown and one mouseUp for each round trip and one mouseDragged for each step; the page of a host whose workbench
// WebKit draws answers the steps that it applied. After the last input of the drag, the layout of that input follows the layout
// pipeline: it begins at the first animation frame after the presentation of the layout in flight at the input and is sent within four
// display periods, and each view stands on its slot within 2 pt then and at the next presentation (docs/spec/native-surfaces.md).
import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";

import { APPS, drag, open } from "@soksak/window-check/app.mjs";
import { currentEventOffsets, readEvents } from "@soksak/window-check/event-log.mjs";
import { displayPeriod, lastInputLatency } from "@soksak/window-check/layout-timing.mjs";
import { fresh, rightSidebar } from "./fixture.mjs";
import { writeDragLayouts } from "./benchmark/cases/floor-page.mjs";

const PLAN = Object.freeze({ axis: "x", line: 2, dx: -120, dy: 0, ms: 400, times: 2, native: true });

for (const app of Object.values(APPS)) {
  test(`${app.name}: each round trip of a native drag presses once, moves at each step and releases once`, { timeout: 120000 }, async (t) => {
    const s = await open(t, app);
    await fresh(s, { log: { frame: "trace" }, reads: ["host.frame.step"], settings: rightSidebar() });
    const offsets = currentEventOffsets(app.configDir);
    const result = await drag(s, PLAN);
    const steps = Array.isArray(result.steps) ? result.steps.length : result.steps;
    t.diagnostic(`steps ${steps}, took ${result.took} ms for ${result.asked} ms, pressWaits ${JSON.stringify(result.pressWaits)}`);
    assert.ok(Array.isArray(result.pressWaits) && result.pressWaits.length === PLAN.times,
      `the drag reports ${JSON.stringify(result.pressWaits)} as the waits before its ${PLAN.times} presses`);
    assert.ok(Number.isInteger(steps) && steps > 0, `the drag answered ${JSON.stringify(result.steps)} as its steps`);
    if ((await s.get("host.window")).frames === null) return;
    await s.flushLog();
    const callbacks = readEvents(app.configDir, offsets).events
      .filter((event) => event.event === "host.frame.step" && event.fields?.kind === "selector")
      .map((event) => event.fields.callback);
    const count = (name) => callbacks.filter((callback) => callback === name).length;
    const received = { down: count("mouseDown:"), dragged: count("mouseDragged:"), up: count("mouseUp:") };
    t.diagnostic(`the window received ${JSON.stringify(received)}`);
    assert.deepEqual(received, { down: PLAN.times, dragged: steps, up: PLAN.times },
      `the window of ${app.name} received ${JSON.stringify(received)} for ${PLAN.times} round trips of ${steps} steps`);
  });

  test(`${app.name}: after the last input of a native drag its layout follows the layout pipeline and the views stand on their slots`,
    { timeout: 120000 }, async (t) => {
      const s = await open(t, app);
      // The frame class at trace records the steps of each layout and the turns of the main thread, so a late layout names what
      // ran between its start and its send.
      await fresh(s, { log: { frame: "trace" }, settings: rightSidebar() });
      const period = displayPeriod((await s.get("host.window")).refreshRate);
      const offsets = currentEventOffsets(app.configDir);
      const result = await drag(s, PLAN);
      const latency = lastInputLatency(result.layouts, { lastInput: result.ticks.at(-1), period });
      if (latency.failures.length > 0) {
        // A late layout keeps the layout trace and the input ticks of the drag, so a late input is told from a late start.
        const logs = join(app.configDir, "logs");
        mkdirSync(logs, { recursive: true });
        t.diagnostic(`the layout trace and the input ticks of the drag: ${writeDragLayouts(mkdtempSync(join(logs, "native-drag-")), result)}`);
        await s.flushLog();
        const from = result.layouts.find((layout) => layout.ticket === latency.inFlight)?.begun ?? result.ticks.at(-1);
        const to = latency.sent ?? from + 8 * period;
        for (const event of readEvents(app.configDir, offsets).events) {
          const at = event.mono_ns / 1e6;
          // A sample of the main thread names its functions from the innermost, so its record is printed whole.
          const text = JSON.stringify(event.fields);
          if (at >= from && at <= to) {
            t.diagnostic(`record ${(at - from).toFixed(3)} ms ${event.event} ${event.event === "native.main.sample" ? text : text.slice(0, 240)}`);
          }
        }
      }
      t.diagnostic(`last input at ${result.ticks.at(-1)} ms, in flight ticket ${latency.inFlight}, ` +
        `pipeline from ${latency.from} ms, layout of the last input ticket ${latency.ticket} begun at ${latency.begun} ms ` +
        `and sent at ${latency.sent} ms, ${latency.delay} ms later (limit ${latency.limit} ms, display period ${period} ms), ` +
        `${result.layouts.length} layout transactions`);
      assert.deepEqual(latency.failures, [], `the layout after the native drag of ${app.name}`);
      // The card and the native placement of a view are one layout transaction, so the slot that the page declared and the frame
      // that the host applied are the card edges and the content edges of the view.
      const apart = (declared, applied) => Math.max(Math.abs(applied.x - declared.x), Math.abs(applied.y - declared.y),
        Math.abs(applied.x + applied.w - (declared.x + declared.w)), Math.abs(applied.y + applied.h - (declared.y + declared.h)));
      for (const moment of ["after the drag", "at the next presentation"]) {
        if (moment !== "after the drag") await s.presented();
        const views = (await s.get("core.surfaces")).filter((row) => row.visible && row.declared && row.applied);
        assert.ok(views.length > 0, `no visible view has a slot ${moment}`);
        const off = views.filter((row) => apart(row.declared, row.applied) > 2)
          .map((row) => ({ surface: row.surface, declared: row.declared, applied: row.applied }));
        assert.deepEqual(off, [], `views whose content edges are more than 2 pt from their card edges ${moment}`);
      }
    });
}
