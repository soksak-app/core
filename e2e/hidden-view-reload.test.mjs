// A hidden view keeps its sidecar session across a main-page reload. The host owner tests establish the exact detach
// acknowledgement barrier; this window check verifies that the app keeps the session headless and presents a new image
// generation when the view is shown again. The vehicle is the raster probe, whose background declaration opens the session of a
// hidden tab, and its persistent fixture sidecar, which records the drawing mode of each surface.
import assert from "node:assert/strict";
import test from "node:test";

import { APPS, open } from "@soksak/window-check/app.mjs";
import { allRows, tailOf } from "@soksak/window-check/chains.mjs";
import { fresh, START_PLUGIN } from "./fixture.mjs";
import { ensureRasters, REGION } from "./raster-probe.mjs";

const READS = ["workbench.start", "workbench.background.session", "sidecar.rasterprobe.request", "sidecar.rasterprobe.surface_mode"];

async function waitForRows(s, since, predicate, description) {
  let last = [];
  for (;;) {
    const previous = await s.get("host.log");
    last = await allRows(s, { channel: "all", since });
    if (predicate(last)) return last;
    await s.until("host.log", (value) => value.notices > previous.notices,
      `${description}; observed ${JSON.stringify(last.map((row) => row.event))}`);
  }
}

for (const app of Object.values(APPS)) {
  test(`${app.name}: a hidden view session detaches and reattaches its image across reload`, { timeout: 120000 }, async (t) => {
    const s = await open(t, app);
    const fixtureStart = await tailOf(s);
    // The policy stores the classes of the events that the check reads, lifecycle and io: the step records of the frame class at every
    // level would exceed the volume budget of the run (docs/spec/logging.md#volume-budget).
    await fresh(s, { settings: { memorySaver: false }, log: { lifecycle: "trace", io: "debug" }, reads: READS });
    const [raster] = await ensureRasters(s, 1);
    const surface = raster.surface;
    const beforeSession = await s.until("rasterprobe.session", (state) => Boolean(state?.session),
      "the raster probe session did not open", { surface });
    const initialModes = await waitForRows(s, fixtureStart, (items) => items.some((row) =>
      row.event.event === "sidecar.rasterprobe.surface_mode" && row.event.surface === surface && row.event.fields.mode === "image"),
    `raster probe ${surface} never entered image mode`);
    const initialImages = initialModes.filter((row) => row.event.event === "sidecar.rasterprobe.surface_mode"
      && row.event.surface === surface && row.event.fields.mode === "image");
    assert.ok(initialImages.length > 0, `raster probe ${surface} has no image-mode event before hiding`);

    const grid = await s.get("core.grid");
    const card = grid.cards.find((item) => item.tabs.some((tab) => tab.tab === surface));
    assert.ok(card, `no card holds raster probe ${surface}`);
    const { tab: cover } = await s.run("core.card.add-tab", { card: card.id, plugin: START_PLUGIN });
    await s.until("core.surfaces", (items) => items.some((item) => item.visible && item.surface === cover),
      "the probe tab did not hide the raster probe");
    await s.until("host.window", (host) => host.regions.some((item) => item.surface === surface && item.name === REGION
      && item.visible === false), `raster probe ${surface} remained visible`);
    const hiddenRegion = (await s.get("host.window")).regions.find((item) => item.surface === surface && item.name === REGION);
    assert.ok(hiddenRegion, `hidden raster probe ${surface} has no retained native region`);
    assert.equal(hiddenRegion.visible, false, `raster probe ${surface} is not hidden: ${JSON.stringify(hiddenRegion)}`);
    assert.ok(hiddenRegion.presented, `hidden raster probe ${surface} never presented its old image: ${JSON.stringify(hiddenRegion)}`);
    assert.ok(Number.isSafeInteger(hiddenRegion.presented.generation) && hiddenRegion.presented.generation > 0,
      `hidden raster probe ${surface} has no presented attachment generation: ${JSON.stringify(hiddenRegion.presented)}`);
    const oldGeneration = hiddenRegion.presented.generation;

    const since = await tailOf(s);
    const oldDocument = (await s.get("core.window.workbench")).start;
    await s.run("host.window.reload");
    const document = await s.until("core.window.workbench", (value) => value.start !== oldDocument
      && value.readyState === "complete", "the workbench did not start again");
    const replacementPage = document.start;
    let rows = await waitForRows(s, since, (items) => items.some((row) => row.event.event === "workbench.start"
      && row.event.start === replacementPage), "the replacement page did not record workbench.start");
    const start = rows.find((row) => row.event.event === "workbench.start" && row.event.start === replacementPage);
    assert.ok(start, `no workbench.start for ${replacementPage}`);

    rows = await waitForRows(s, since, (items) => items.some((row) => row.event.event === "workbench.background.session"
      && row.event.fields.tab === surface && row.event.fields.action === "open" && row.event.fields.surface === "absent")
      && items.some((row) => row.event.event === "sidecar.rasterprobe.surface_mode" && row.event.surface === surface
        && row.event.fields.mode === "headless"), `the hidden raster probe ${surface} did not open headless`);
    const background = rows.find((row) => row.event.event === "workbench.background.session" && row.event.fields.tab === surface
      && row.event.fields.action === "open" && row.event.fields.surface === "absent");
    const headless = rows.find((row) => row.event.event === "sidecar.rasterprobe.surface_mode" && row.event.surface === surface
      && row.event.fields.mode === "headless");
    assert.ok(background && headless, "the replacement page did not open the hidden session headless");

    await s.run("core.tab.select", { tab: surface });
    const attached = await s.until("host.window", (host) => host.regions.some((item) => item.surface === surface
      && item.name === REGION && item.visible && item.presented !== null && item.presented.generation !== oldGeneration),
    "the revealed raster probe did not present an image from a new attachment generation");
    const newRegion = attached.regions.find((item) => item.surface === surface && item.name === REGION);
    assert.ok(newRegion.presented.generation > oldGeneration,
      `raster probe ${surface} attachment generation did not increase from ${oldGeneration}: ${JSON.stringify(newRegion.presented)}`);
    await s.until("core.surfaces", (items) => items.some((item) => item.surface === surface && item.visible
      && item.exposes.includes("status rasterprobe.session")),
    `visible raster probe ${surface} did not register status rasterprobe.session after reload`);
    const replacementSession = await s.until("rasterprobe.session", (state) => state?.session === beforeSession.session,
      "the page reload replaced the raster probe session", { surface });
    assert.equal(replacementSession.session, beforeSession.session);

    rows = await waitForRows(s, since, (items) => {
      const headlessMode = items.find((row) => row.event.event === "sidecar.rasterprobe.surface_mode" && row.event.surface === surface
        && row.event.fields.mode === "headless");
      return headlessMode && items.some((row) => row.event.event === "sidecar.rasterprobe.surface_mode" && row.event.surface === surface
        && row.event.fields.mode === "image" && row.event.seq > headlessMode.event.seq);
    }, `the revealed raster probe ${surface} did not transition from headless back to image mode`);
    const headlessMode = rows.find((row) => row.event.event === "sidecar.rasterprobe.surface_mode" && row.event.surface === surface
      && row.event.fields.mode === "headless");
    const reattachedMode = rows.find((row) => row.event.event === "sidecar.rasterprobe.surface_mode" && row.event.surface === surface
      && row.event.fields.mode === "image" && row.event.seq > headlessMode.event.seq);
    assert.ok(reattachedMode, "the sidecar did not record image mode after headless mode");

    await s.flushLog();
    rows = await allRows(s, { channel: "all", since });
    const failedCalls = rows.filter(({ event }) => ["workbench.call", "workbench.command", "host.binding.call", "host.endpoint.call"]
      .includes(event.event) && event.fields?.ok === false);
    assert.deepEqual(failedCalls, [], `reload and reveal produced failed runtime calls: ${JSON.stringify(failedCalls)}`);
    const errors = rows.filter(({ event }) => event.level === "error");
    assert.deepEqual(errors, [], `reload and reveal produced host, page, or supplier errors: ${JSON.stringify(errors)}`);
    const { toasts } = await s.get("core.toasts");
    assert.deepEqual(toasts.filter((toast) => toast.kind === "error"), [], "the reload or reveal displayed a page error");
    t.diagnostic(`${app.name}: workbench.start ${JSON.stringify(start.event.fields.started_at)}, sidecar seq ${headlessMode.event.seq}->${reattachedMode.event.seq}, attachment generation ${oldGeneration}->${newRegion.presented.generation}, session ${beforeSession.session}`);
  });
}
