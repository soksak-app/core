// Checks the document coordinates and the native input of a surface after a window resize. webview_geometry_test.m of the shared native library
// checks a change of the scale.
import assert from "node:assert/strict";
import test from "node:test";
import { APPS, open } from "@soksak/window-check/app.mjs";
import { fresh as prepare } from "./fixture.mjs";
import { documentMatchesFrame, pointerAtPrecision } from "./surface-geometry.mjs";

/**
 * Waits until the scale and size of the native surface, the DOM slot and the surface document match after the display completes,
 * and returns the window-coordinate frame of the surface.
 */
async function geometry(s, surface, scale) {
  const content = (await s.get("host.window")).content;
  await s.until("core.window.workbench", (workbench) => workbench.width === content.width && workbench.height === content.height,
    `the workbench did not take the content size ${content.width}×${content.height}`);
  await s.until("core.surfaces", (list) => {
    const placed = list.find((x) => x.surface === surface);
    return placed !== undefined && ["x", "y", "w", "h"].every((k) => placed.applied[k] === placed.declared[k]);
  }, "the host did not apply the declared surface frame");
  await s.presented();
  const state = await s.get("host.window");
  const frame = state.surfaces.find((x) => x.id === surface).frame;
  assert.equal(state.scale, scale, "the window must report the expected backing scale");
  const main = await s.until("core.window.workbench", (workbench) => workbench.scale === scale,
    `the workbench did not take scale ${scale}`);
  const slot = (await s.surfaces()).find((x) => x.surface === surface).declared;
  assert.deepEqual([frame.x, frame.y, frame.width, frame.height], [slot.x, slot.y, slot.w, slot.h],
    `the native surface must fill its DOM slot at scale ${main.scale}`);
  await s.until("core.surface.document", (doc) => documentMatchesFrame(doc, frame, scale),
    `the surface document did not match ${JSON.stringify(frame)} at scale ${scale}`, { surface });
  return { state, frame };
}

/** Presses a point of the surface with native input and returns its trusted pointerdown and click events. */
async function press(s, surface, point) {
  const seen = (await s.get("core.surface.input", surface)).at(-1)?.sequence ?? 0;
  const fresh = (list) => list.filter((e) => e.sequence > seen);
  await s.pointer(point.x, point.y, "down");
  const down = await s.until("core.surface.input", (events) => fresh(events).some((e) => e.type === "pointerdown"),
    `the point ${point.x},${point.y} did not receive pointerdown`, { surface });
  await s.pointer(point.x, point.y, "up");
  const up = await s.until("core.surface.input", (list) => fresh(list).some((e) => e.type === "click"),
    `the point ${point.x},${point.y} did not receive click`, { surface });
  const events = { pointerdown: fresh(down).find((e) => e.type === "pointerdown"), click: fresh(up).find((e) => e.type === "click") };
  for (const [type, event] of Object.entries(events)) assert.equal(event.trusted, true, `${type} must come through native event handling`);
  return events;
}

/**
 * The distance in points from the top of the surface of the press that measures the pointer precision: inside the margin of 8
 * points that the layout probe keeps around its document region (e2e/fixtures/layout-probe/layoutprobe/ui/page.html), so the
 * view itself and not its region receives the press, with a quarter point that the precision measures.
 */
const PRECISION_DEPTH = 4.25;

/**
 * Presses the last device pixel row of the surface with native input and checks the coordinates that the document received. A press
 * at PRECISION_DEPTH points inside the surface measures the pointer precision of the WebKit of the run first.
 */
async function clickLastPixel(s, surface, scale) {
  const { state, frame } = await geometry(s, surface, scale);
  const x = frame.width / 2, y = frame.height - 0.5 / scale;
  const point = { x: frame.x + x, y: frame.y + y };
  // The surface is a view, so the root document of the surface owns that point.
  assert.deepEqual(await s.run("host.hit", point), { kind: "document", surface, document: "" },
    "the last device pixel row does not belong to the view of the surface");
  const precisionPoint = { x: point.x, y: frame.y + PRECISION_DEPTH };
  assert.deepEqual(await s.run("host.hit", precisionPoint), { kind: "document", surface, document: "" },
    "the point of the precision press does not belong to the view of the surface");
  const inside = await press(s, surface, precisionPoint);
  const precision = { pressed: PRECISION_DEPTH, reported: inside.pointerdown.y };
  const expected = { x: pointerAtPrecision(precision, x), y: pointerAtPrecision(precision, y) };
  const events = await press(s, surface, point);
  for (const [type, tolerance] of [["pointerdown", 0.001], ["click", 1]]) {
    const event = events[type];
    assert.ok(Math.abs(event.x - expected.x) < tolerance && Math.abs(event.y - expected.y) < tolerance,
      `native input coordinates changed: expected ${expected.x},${expected.y} for a press at ${x},${y}, received ${event.x},${event.y} for ${type}`);
  }
  assert.equal((await s.get("host.window")).active, state.active, "native input must not change application activation");
}

// A window has the size that it was asked for, and a main page has that size too: a web view larger than the content lays out a page
// whose last rows the window does not show, and a native view stands where the page reports it, off the page that the window shows.
for (const app of Object.values(APPS)) {
  test(`${app.name}: the page fills the content of the window`, async (t) => {
    const s = await open(t, app);
    await prepare(s);
    const fills = async (state) => {
      const { width, height } = state.content;
      assert.deepEqual([state.frame.width, state.frame.height], [width, height], "a window with a hidden bar has a frame of the size of its content");
      const main = state.webviews.find((webview) => webview.main);
      if (app.name === "mygo") assert.equal(main, undefined, "the mygo host has no main page");
      else assert.deepEqual(main.frame, { x: 0, y: 0, width, height }, "the main web view must fill the content");
      const workbench = await s.get("core.window.workbench");
      assert.deepEqual([workbench.width, workbench.height], [width, height], "the page must have the size of the content");
    };
    await fills(await s.get("host.window"));
    await s.run("host.window.resize", { width: 997, height: 647 });
    await s.until("host.window", (w) => w.frame.width === 997 && w.frame.height === 647, "the window did not take the size 997×647");
    await fills(await s.get("host.window"));
  });

  test(`${app.name}: resizing preserves document geometry and native input`, async (t) => {
    const s = await open(t, app);
    const shell = await prepare(s);
    const { scale } = await s.get("host.window");
    await clickLastPixel(s, shell.surface, scale);
    await s.run("host.window.resize", { width: 997, height: 647 });
    await s.until("host.window", (w) => w.content.width === 997 && w.content.height === 647, "the window did not resize");
    await clickLastPixel(s, shell.surface, scale);
  });
}
