// Checks that an image region of a shown surface draws in a visible window: the region reports drawing, and it presents the frame that
// its supplier sent (docs/spec/native-surfaces.md#image-regions). This is the visible-window case of the drawing of a region, which
// the surface tests of the host (packages/host/rust/tests/surface_fixture_test.rs) do not judge: they judge the drawing state against
// the occlusion state of the window they create. The region is the raster probe region of e2e/raster-probe.mjs.
import assert from "node:assert/strict";
import test from "node:test";

import { APPS, open } from "@soksak/window-check/app.mjs";
import { fresh } from "./fixture.mjs";
import { ensureRasters, presentedFrame, REGION } from "./raster-probe.mjs";

const regionOf = (host, surface) => host.regions.find((item) => item.surface === surface && item.name === REGION);

for (const app of Object.values(APPS)) {
  test(`${app.name}: a shown image region of a visible window draws and presents its frame`, { timeout: 180000 }, async (t) => {
    const s = await open(t, app);
    await fresh(s, { settings: { memorySaver: false } });
    const [{ surface }] = await ensureRasters(s, 1);
    // The frame is the last one that the supplier sent, and the region presents that frame before the read.
    await presentedFrame(s, surface, () => true, "a frame of a visible window");
    const region = regionOf(await s.get("host.window"), surface);
    assert.ok(region, `the image region of ${surface} is not reported`);
    assert.equal(region.drawing, true, `the image region of ${surface} does not draw in a visible window`);
  });
}
