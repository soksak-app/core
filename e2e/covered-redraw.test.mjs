// The image region of a covered window draws its current screen again when it draws again (checklist F1922,
// docs/spec/native-surfaces.md#image-regions): a region of an occluded window draws nothing while its supplier keeps its screen, and
// once the region draws again the host tells the supplier, and the supplier draws its current screen once at the current size of the
// region. The region is the raster probe fixture `rasterprobe` (e2e/raster-probe.mjs), whose persistent fixture sidecar keeps a session
// with a color and row bands, as a terminal keeps its screen. A project window of the same application covers the window, so the
// occlusion is the occlusion that macOS reports for the window. The check orders no window (docs/spec/exposure.md#order-of-a-window):
// it runs behind the windows of a person, so the region draws again through the covered drawing of the window
// (`diagnostics.window.draw-covered`), which sets the same drawing state as a window that comes on screen; the host tests of the image
// regions hold that a window on screen draws. While covered, `sok capture --covered` (docs/spec/cli.md#commands) draws the region for
// one still and turns that drawing off again. The check passes only when the application writes no error and no warning record and
// core.notices lists no entry, and it keeps a still before the cover, the still of sok capture --covered and a still of the drawing
// again under SOKSAK_RUN_FOLDER.
import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import { copyFileSync, mkdirSync, mkdtempSync, realpathSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, isAbsolute, join } from "node:path";
import { promisify } from "node:util";
import test from "node:test";

import { APPS, open } from "@soksak/window-check/app.mjs";
import { currentEventOffsets, eventLine, readEvents } from "@soksak/window-check/event-log.mjs";
import { coverCheckWindow, fresh } from "./fixture.mjs";
import { pixelAt, readPixels } from "./png-pixels.mjs";
import { RASTER, RASTER_ENTRIES, REGION } from "./raster-probe.mjs";
import { readStillCapture } from "./still-capture.mjs";

const BEFORE = { color: "#c83232", rows: 3 };
const COVERED = { color: "#3278c8", rows: 6 };
const LATER = { color: "#32a050", rows: 8 };

/** The image region of the raster probe `surface` in host.window. */
const regionOf = (host, surface) => host.regions.find((item) => item.surface === surface && item.name === REGION);

/** Keeps the still of the window for `state` under SOKSAK_RUN_FOLDER, out of the cleanup of the session, and returns its path. */
async function keepStill(s, t, state) {
  const { path: source } = await readStillCapture(s, t);
  const runFolder = process.env.SOKSAK_RUN_FOLDER;
  if (typeof runFolder !== "string" || !isAbsolute(runFolder)) throw new Error("SOKSAK_RUN_FOLDER must name an absolute folder for the stills");
  const folder = join(runFolder, "covered-redraw", s.app.name);
  mkdirSync(folder, { recursive: true });
  const path = join(folder, `${state}.png`);
  copyFileSync(source, path);
  t.diagnostic(`covered redraw ${s.app.name} ${state}: ${path}`);
  return path;
}

/**
 * Runs `sok capture --covered` of the window of `s` with the sok of the bundle of its application (docs/spec/cli.md#commands): the
 * command makes the covered regions draw, waits until each visible region presented a frame, writes the still and turns the covered
 * drawing off. Keeps the still under SOKSAK_RUN_FOLDER as `state` and returns its path.
 */
async function sokCoveredStill(s, t, state) {
  const sok = join(dirname(s.app.binary), "sok");
  const { stdout } = await promisify(execFile)(sok, ["capture", "--window", s.window ?? "main", "--covered", "--config-dir", s.app.configDir]);
  const { path: source } = JSON.parse(stdout);
  s.trackRecording(dirname(source));
  const folder = join(process.env.SOKSAK_RUN_FOLDER, "covered-redraw", s.app.name);
  mkdirSync(folder, { recursive: true });
  const path = join(folder, `${state}.png`);
  copyFileSync(source, path);
  t.diagnostic(`covered redraw ${s.app.name} ${state}: ${path}`);
  return path;
}

/** Fails when the application wrote an error or a warning record since `from` or core.notices lists an entry. */
async function noRecords(s, from, step) {
  const lines = readEvents(s.app.configDir, from).events.filter((event) => event.level === "error" || event.level === "warn").map(eventLine);
  assert.deepEqual(lines, [], `${step}: the application wrote error or warning records`);
  assert.deepEqual((await s.get("core.notices")).entries, [], `${step}: core.notices lists an entry`);
}

/**
 * Reads what the still at `path` shows in the region `region` of the window `host`: the color of the region below its row bands and the
 * number of row bands at its left edge. The still holds the window at device pixels with its content at the bottom, so a point of the
 * content is the scale of the window times the point, below the part of the frame above the content.
 */
function stillRegion(path, host, region) {
  const picture = readPixels(path);
  const scale = picture.width / host.frame.width;
  const top = picture.height - Math.round(host.content.height * scale);
  const at = (x, y) => pixelAt(picture, Math.floor(x * scale), top + Math.floor(y * scale));
  const { x, y, width, height } = region.frame;
  const background = at(x + width / 2, y + height * 0.75);
  const near = (a, b) => a.every((value, i) => Math.abs(value - b[i]) <= 12);
  // The bands are cells of the contrast color, each ending in a line of the region color, from the top of the region.
  let bands = 0;
  let inBand = false;
  const column = Math.floor((x + 2) * scale);
  for (let row = top + Math.ceil(y * scale); row < top + Math.floor((y + height / 2) * scale); row++) {
    const band = !near(pixelAt(picture, column, row), background);
    if (band && !inBand) bands++;
    inBand = band;
  }
  // The share of the lower half of the region, without its right quarter where the identity marker stands, that shows the color.
  let matching = 0;
  let total = 0;
  for (let row = Math.ceil((y + height / 2) * scale); row < Math.floor((y + height) * scale) - 2; row += 4) {
    for (let px = Math.ceil(x * scale) + 2; px < Math.floor((x + width * 0.75) * scale); px += 4) {
      total++;
      if (near(pixelAt(picture, px, top + row), background)) matching++;
    }
  }
  return { background, bands, filled: matching / total, picture: { width: picture.width, height: picture.height } };
}

for (const app of Object.values(APPS)) {
  test(`${app.name}: the image region of a covered window draws its current screen again when it draws again`, { timeout: 180000 }, async (t) => {
    const s = await open(t, app);
    await fresh(s);
    const offsets = currentEventOffsets(app.configDir);
    const start = await s.get("host.window");

    // The windows of a person may cover the window at the start, so the region draws its first screen through the covered drawing.
    s.cleanup(() => s.request("diagnostics.window.draw-covered", { draw: false }));
    await s.request("diagnostics.window.draw-covered", { draw: true });

    const card = (await s.get("core.grid")).cards.find((item) => item.focused)?.id;
    assert.ok(card, "the grid has no focused card for a raster probe tab");
    const { tab: surface } = await s.run("core.card.add-tab", { card, plugin: RASTER });
    s.cleanup(() => s.run("core.tab.close", { tab: surface }));
    await s.registered(surface, RASTER_ENTRIES);
    await s.until("rasterprobe.session", (value) => typeof value?.session === "string" && value.connected === true,
      `the raster probe ${surface} did not open a sidecar session`, { surface });
    await s.run("rasterprobe.rows", { count: BEFORE.rows }, surface);
    await s.run("rasterprobe.color", { color: BEFORE.color }, surface);
    const first = await s.until("rasterprobe.frame", (frame) => frame?.color === BEFORE.color && frame.rows === BEFORE.rows,
      "the raster probe did not draw its screen before the cover", { surface });
    await s.until("host.window", (host) => regionOf(host, surface)?.drawing === true
      && regionOf(host, surface).presented?.sequence >= first.sequence && regionOf(host, surface).presented.generation === first.generation,
    "the region did not present the screen before the cover");
    await s.presented();
    const beforeHost = await s.get("host.window");
    const beforePath = await keepStill(s, t, "before-cover");
    await noRecords(s, offsets, "before the cover");
    await s.request("diagnostics.window.draw-covered", { draw: false });

    // A project window of the same application covers the window.
    const root = realpathSync(mkdtempSync(join(tmpdir(), "soksak-covered-redraw-")));
    s.cleanup(() => rmSync(root, { recursive: true, force: true }));
    s.cleanupSteps(
      async () => {
        for (const window of await s.get("host.windows")) {
          if (window.window !== s.window) await s.on(window.window).close();
        }
        await s.windows(1, "the check left an extra window");
      },
      async () => {
        for (const project of await s.get("core.projects")) {
          if (project.root === root) await s.run("core.project.close", { id: project.id });
        }
        await s.run("core.projects.flush");
      },
    );
    await s.run("core.settings.set", { patch: { projectOpening: "windows" }, scope: "common" });
    await s.run("core.project.open", { root, color: "#7db4ff" });
    const windows = await s.windows(2, "the project window did not open");
    const cover = s.on(windows.find((w) => w.window !== s.window).window);
    // The cover reaches past each edge of the window. A window under the menu bar keeps its top at the bottom of the bar, so a cover
    // could only meet the top edge of a window there, and the translucent rim of the cover would leave that edge visible: the window
    // moves down first, and comes back to its place when the check ends.
    const home = beforeHost.frame;
    s.cleanup(() => s.run("host.window.move", { x: home.x, y: home.y }));
    await s.run("host.window.move", { x: home.x, y: home.y + 80 });
    await s.until("host.window", (w) => w.frame.y === home.y + 80, "the window did not move down");
    await coverCheckWindow(s, cover);
    await s.until("host.window", (w) => w.occluded === true && regionOf(w, surface)?.drawing === false,
      "the covered window was not reported occluded with a region that does not draw");
    const covered = regionOf(await s.get("host.window"), surface).presented;
    // The last frame of the sidecar once the region does not draw; frames after the first one of the screen may come before the cover.
    const last = await s.get("rasterprobe.frame", surface);

    // The screen changes while the window is covered, as the output of a program changes a terminal; the region draws none of it.
    await s.run("rasterprobe.rows", { count: COVERED.rows }, surface);
    await s.run("rasterprobe.color", { color: COVERED.color }, surface);
    await s.until("rasterprobe.session", (value) => value?.color === COVERED.color && value.rows === COVERED.rows,
      "the raster probe did not take the change while covered", { surface });
    assert.equal((await s.get("rasterprobe.frame", surface)).sequence, last.sequence, "the raster probe drew a frame while its window was covered");
    assert.deepEqual(regionOf(await s.get("host.window"), surface).presented, covered, "the region presented a frame while its window was covered");

    // sok capture --covered draws the covered window for one still and turns that drawing off again, so the region of the covered window
    // stops drawing once more.
    const coveredHost = await s.get("host.window");
    const coveredPath = await sokCoveredStill(s, t, "covered-sok-capture");
    const drawnCovered = await s.get("rasterprobe.frame", surface);
    assert.ok(drawnCovered.color === COVERED.color && drawnCovered.rows === COVERED.rows,
      `sok capture --covered did not draw the covered screen: ${JSON.stringify(drawnCovered)}`);
    const heldCovered = await s.until("host.window", (w) => w.occluded === true && regionOf(w, surface)?.drawing === false,
      "the covered region kept drawing after sok capture --covered");
    await s.run("rasterprobe.rows", { count: LATER.rows }, surface);
    await s.run("rasterprobe.color", { color: LATER.color }, surface);
    await s.until("rasterprobe.session", (value) => value?.color === LATER.color && value.rows === LATER.rows,
      "the raster probe did not take the second change while covered", { surface });
    assert.equal((await s.get("rasterprobe.frame", surface)).sequence, drawnCovered.sequence,
      "the raster probe drew a frame while its window was covered after sok capture --covered");
    assert.deepEqual(regionOf(await s.get("host.window"), surface).presented, regionOf(heldCovered, surface).presented,
      "the region presented a frame while its window was covered after sok capture --covered");

    // The region draws again: it draws the current screen at its current size.
    await s.request("diagnostics.window.draw-covered", { draw: true });
    await s.until("host.window", (w) => regionOf(w, surface)?.drawing === true, "the region did not draw again");
    const frame = await s.until("rasterprobe.frame", (value) => value?.color === LATER.color && value.rows === LATER.rows,
      "the raster probe did not draw its current screen when the region drew again", { surface });
    const afterHost = await s.until("host.window", (host) => {
      const region = regionOf(host, surface);
      return region?.presented?.generation === frame.generation && region.presented.raster === frame.raster
        && region.presented.sequence >= frame.sequence;
    }, `the region did not present the frame ${JSON.stringify({ generation: frame.generation, raster: frame.raster, sequence: frame.sequence })}`);
    const region = regionOf(afterHost, surface);
    assert.equal(region.presented.width, Math.round(region.frame.width * region.presented.scale), "the redrawn raster has another width than the region");
    assert.equal(region.presented.height, Math.round(region.frame.height * region.presented.scale), "the redrawn raster has another height than the region");
    await s.presented();
    const afterPath = await keepStill(s, t, "drawing-again");
    await s.request("diagnostics.window.draw-covered", { draw: false });

    // The stills show the region drawn: red with three bands before the cover, blue with six bands in the still of sok capture
    // --covered, and green with eight bands once the region draws again.
    const before = stillRegion(beforePath, beforeHost, regionOf(beforeHost, surface));
    const coveredStill = stillRegion(coveredPath, coveredHost, regionOf(coveredHost, surface));
    const after = stillRegion(afterPath, afterHost, region);
    t.diagnostic(`covered redraw ${app.name} still regions: ${JSON.stringify({ before, covered: coveredStill, after })}`);
    assert.ok(before.background[0] > before.background[2] + 60, `the still before the cover does not show the red region: ${JSON.stringify(before)}`);
    assert.ok(coveredStill.background[2] > coveredStill.background[0] + 60, `the covered still does not show the blue region: ${JSON.stringify(coveredStill)}`);
    assert.ok(after.background[1] > after.background[0] + 60 && after.background[1] > after.background[2] + 40,
      `the still of the drawing again does not show the green region: ${JSON.stringify(after)}`);
    assert.equal(before.bands, BEFORE.rows, `the still before the cover does not show ${BEFORE.rows} row bands`);
    assert.equal(coveredStill.bands, COVERED.rows, `the covered still does not show ${COVERED.rows} row bands`);
    assert.equal(after.bands, LATER.rows, `the still of the drawing again does not show ${LATER.rows} row bands`);
    assert.ok([before, coveredStill, after].every((still) => still.filled > 0.95), `a still shows the region partly drawn: ${before.filled}, ${coveredStill.filled}, ${after.filled}`);

    const end = await s.get("host.window");
    assert.equal(end.active, start.active, "the check changed the activation of the application");
    await noRecords(s, offsets, "after the region drew again");
  });
}
