// Checks that the error of a view that stopped its restarts is shown on its card through the error display, and that it is cleared when the
// card is shown again (docs/spec/native-surfaces.md#view-surfaces). The error is written to the log through the page-wire case of the test.
import assert from "node:assert/strict";
import test from "node:test";
import { JSDOM } from "jsdom";
import { selectPageWire } from "@soksak/runtime";

const REASON = "the view failed 4 times within 300 seconds and is created again when its tab is reopened";

test("the stop of a view shows its reason on the card and the reopened card clears it", async () => {
  // The case selects the host of the page before the modules that read it are imported, because the page reads the host when it is imported.
  const wire = selectPageWire("view-stopped-display-error");
  // Imported after the case selects the host, because the notice store reads the host when it is imported.
  const { notificationStore } = await import("../tab-reports.js");
  // The error toast runs the declared command core.notices.close, so the page exposure is installed before a toast shows.
  const { installExposure } = await import("../exposure.js");
  const { default: exposureFile } = await import("../exposure.json", { with: { type: "json" } });
  installExposure(exposureFile);
  const { viewStopState } = await import("@soksak/plugin-api/view-answer");
  const dom = new JSDOM(`<section data-card-id="card-1"><div data-native-surface-id="probe-surface"></div><footer class="status"></footer></section>`);
  globalThis.document = dom.window.document;
  const { setSurfaceStatus } = await import("../surface-status.js?display");
  const { flushEvents } = await import("../page-log.js");
  const status = document.querySelector(".status");
  try {
    setSurfaceStatus(status, "probe-surface", { phase: "loading" });
    setSurfaceStatus(status, "probe-surface", viewStopState({ surface: "probe-surface", plugin: "probe", reason: REASON }));
    const indicator = status.querySelector("[data-surface-status]");
    assert.equal(status.dataset.surfaceStatus, "error");
    assert.equal(indicator.hidden, false, "the error is visible on the card");
    assert.equal(indicator.textContent, "표면 오류", "the indicator keeps a state label");
    const toast = document.querySelector(".toast__title");
    assert.match(toast.textContent, /the view failed 4 times within 300 seconds/);
    assert.equal(notificationStore().records().find((notice) => notice.toast !== null)?.origin, "surface status card-1 probe-surface",
      "the error uses the display path of its card");
    // The record leaves in the batch of the page log, which the flush waits for.
    await flushEvents();
    const reports = wire.calls
      .filter(({ name, payload }) => name === "log" && payload.action === "batch")
      .flatMap(({ payload }) => payload.events)
      .filter(({ event }) => event.startsWith("workbench.record."))
      .map(({ fields }) => `${fields.where}: ${fields.text}`);
    assert.deepEqual(reports, ["surface status card-1 probe-surface: 표면 오류 · " + REASON]);

    setSurfaceStatus(status, "probe-surface", { phase: "loading" });
    assert.equal(indicator.dataset.error, undefined, "showing the card again clears the error");
    assert.equal(indicator.textContent, "불러오는 중");
    await wire.finish();
  } finally {
    dom.window.close();
  }
});
