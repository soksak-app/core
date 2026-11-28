// A view asks a still capture of its own document region. The document-capture event names the file, which lies in the captures
// folder of the application, and its pixels are the region: the picture has the size of the region at the scale of its view, and
// its center has the colour that the region document paints (docs/spec/native-surfaces.md#region-capture).
import assert from "node:assert/strict";
import { existsSync, realpathSync } from "node:fs";
import { dirname, join } from "node:path";
import test from "node:test";

import { APPS, open } from "@soksak/window-check/app.mjs";
import { fresh, paintProbeDocument } from "./fixture.mjs";
import { pixelAt, readPixels } from "./png-pixels.mjs";

/** The colour that the region document paints, and the RGB value that its centre must read. */
const PAINT = "rgb(200, 30, 30)";
const PAINTED = [200, 30, 30];
/** A PNG pixel may differ from the painted value by the colour conversion of the display, so each channel may differ by this much. */
const CHANNEL_TOLERANCE = 4;
/** The size of a picture is the size of the region at the view scale, rounded, so one device pixel of each side is allowed. */
const SIZE_TOLERANCE = 1;

for (const app of Object.values(APPS))
  test(`${app.name}: a still capture of the document region is the region's pixels`, { timeout: 120000 }, async (t) => {
    console.info(`START ${app.name}: document region capture`);
    const started = performance.now();
    const s = await open(t, app);
    t.diagnostic(`tested endpoint: ${JSON.stringify(s.client.endpoint)}`);
    const { surface } = await fresh(s);
    await s.presented();
    await paintProbeDocument(s, surface, PAINT);
    await s.presented();
    const view = await s.get("layoutprobe.surface", surface);
    const { region, scale } = view;
    assert.ok(region && region.width > 0 && region.height > 0, `the region of ${surface} has no size: ${JSON.stringify(region)}`);
    assert.ok(scale > 0, `the view of ${surface} has no scale: ${scale}`);
    // The capture settles with the document-capture event of the region, which the view reports as the path of its file.
    const { path } = await s.run("layoutprobe.document.capture", {}, surface);
    s.trackRecording(dirname(path));
    t.diagnostic(`document capture: ${path}`);
    assert.ok(existsSync(path), `the document capture ${path} was not written`);
    // Every capture of the application lies in its captures folder (F124.2).
    const captures = join(realpathSync(app.configDir), "logs", "captures");
    assert.ok(realpathSync(path).startsWith(`${captures}/`), `the document capture ${path} is not in ${captures}`);
    const picture = readPixels(path);
    const width = Math.round(region.width * scale), height = Math.round(region.height * scale);
    assert.ok(Math.abs(picture.width - width) <= SIZE_TOLERANCE && Math.abs(picture.height - height) <= SIZE_TOLERANCE,
      `the capture is ${picture.width}x${picture.height}, the region is ${region.width}x${region.height} at scale ${scale}`);
    const center = pixelAt(picture, Math.floor(picture.width / 2), Math.floor(picture.height / 2));
    const off = center.findIndex((value, channel) => Math.abs(value - PAINTED[channel]) > CHANNEL_TOLERANCE);
    assert.equal(off, -1, `the centre of the capture is rgb(${center.join(", ")}), the region paints rgb(${PAINTED.join(", ")})`);
    console.info(`PASS ${app.name}: document region capture (${Math.round(performance.now() - started)}ms)`);
  });
