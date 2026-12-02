// Compares the places of the workbench elements of every host in the same states of one window of 1200 by 760: the workspace, the
// menus of the selection layer, the renames, the settings, the project home with its form and search, the debug view and the card sidebar.
// The workbench of each host draws the chrome metrics of packages/workbench/workbench.json, so each element stands at one place on
// every host (docs/spec/projects.md). A run with `--defaults AppleShowScrollBars=Always` or `=WhenScrolling` of scripts/test-app.mjs
// starts the hosts under that scroller style alone, and the check also reads that every host drew it; a run without it compares the
// hosts under the style of the computer and reads no style.
import assert from "node:assert/strict";
import { readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import test, { after } from "node:test";

import { APPS, holdCovered, open, requiresAll } from "@soksak/window-check/app.mjs";
import { DESIGN_TOLERANCE, designDifferences } from "@soksak/window-check/design-rects.mjs";
import { cardSidebar, fresh, replacePlaceholders, startTab } from "./fixture.mjs";
import { retainDesignStateCapture } from "./still-capture.mjs";

const DEBUG_ENTRIES = JSON.parse(readFileSync(new URL("./fixtures/design-debug-entries.json", import.meta.url), "utf8"));

const SIZE = { width: 1200, height: 760 };


/** The scroller style that the run gave every host through SOKSAK_DEFAULTS, or null when the hosts have the style of the computer. */
function requestedScrollerStyle(env) {
  if (env.SOKSAK_DEFAULTS === undefined) return null;
  const style = JSON.parse(env.SOKSAK_DEFAULTS).AppleShowScrollBars;
  if (style === undefined) return null;
  if (style !== "Always" && style !== "WhenScrolling") throw new Error(`AppleShowScrollBars ${style} is not a style this check reads`);
  return style;
}

/**
 * The width that the vertical bar of the settings pane takes from its content in a reading of the look page, whose themes and
 * controls overflow the pane in the window of SIZE. The pane (element core.settings-tab.pane) stands right of the menu and has one
 * padding on both sides, and the theme grid repeats its columns to fill the content box (`repeat(auto-fill, minmax(…, 1fr))`), so the
 * first swatch starts at the left of the content box and the last swatch of the first row ends at its right: the right gap to the
 * pane less the left gap past the pane's left edge is the bar.
 */
function settingsPaneBar(reading) {
  const [pane] = reading["core.settings-tab.pane"] ?? [];
  const swatches = reading["core.settings-tab.theme"] ?? [];
  if (!pane || !swatches.length) throw new Error("the look page shows no settings pane or no theme");
  const row = swatches.filter((swatch) => Math.abs(swatch.y - swatches[0].y) <= DESIGN_TOLERANCE);
  const left = swatches[0].x - pane.x;
  const right = pane.x + pane.width - Math.max(...row.map((swatch) => swatch.x + swatch.width));
  return right - left;
}

/** The most elements of one name that a state shows; a name with more is a fault of the reading, not of the design. */
const MOST = 200;

/** The requests in flight at once while a state is read. */
const AT_ONCE = 12;

const UNSHOWN = /has no element|is not registered/;

/**
 * The window rectangles of the shown elements of name, in element order. An element without an area is not shown: the page keeps a
 * hidden element in its document with an empty rectangle, and the native workbench has no element for it.
 */
async function shownRects(s, name) {
  const rects = [];
  for (let index = 0; index < MOST; index += 1) {
    let rect;
    try {
      rect = await s.rect(name, index);
    } catch (error) {
      if (UNSHOWN.test(error.message)) return rects;
      throw error;
    }
    const origin = rect.document ?? { x: 0, y: 0 };
    if (rect.width > 0 || rect.height > 0) {
      rects.push({ x: rect.x + origin.x, y: rect.y + origin.y, width: rect.width, height: rect.height });
    }
  }
  throw new Error(`${name} has more than ${MOST} elements`);
}

/** The shown elements of every workbench element name in the current state. */
async function reading(s, names) {
  await s.presented();
  // A host that creates modal web views answers the elements of an open modal from the rectangles that its document reported
  // (docs/spec/exposure.md); the other hosts report no modal document.
  const nativeWorkbench = (await s.get("host.window")).pageProcess === null;
  await s.until("core.modal", (modal) => !modal || (nativeWorkbench
    ? modal.document === null : Boolean(modal.document?.elements)),
    "the open modal did not report its elements");
  const found = {};
  for (let start = 0; start < names.length; start += AT_ONCE) {
    await Promise.all(names.slice(start, start + AT_ONCE).map(async (name) => {
      const rects = await shownRects(s, name);
      if (rects.length) found[name] = rects;
    }));
  }
  return found;
}

/** Walks the states of one host and reads each of them into states; a state that the host does not reach ends the walk with its error. */
async function walk(t, s, states) {
  await fresh(s);
  // fresh deliberately reloads the workbench. Install the shared diagnostic
  // provider afterwards, preserving the public settings of that preparation.
  const settings = (await s.get("core.settings")).common;
  // The settings show the root of the project and its name, so every host opens the same root, which the file removes after its
  // tests (docs/spec/endpoint.md).
  await s.request("diagnostics.fixture", { settings, debugEntries: DEBUG_ENTRIES, root: DESIGN_ROOT });
  s.cleanupSteps(
    async () => {
      await s.run("core.debug.close");
    },
    async () => {
      await s.request("diagnostics.fixture", { settings });
    },
  );
  // The fixture opened the project again on the new-space layout, whose tabs are placeholders, so the walk puts the layout probe
  // tabs back as fresh does: the card sidebar state puts its sidebar on the cards of the layout probe.
  await replacePlaceholders(s);
  await startTab(s);
  await s.run("host.window.resize", SIZE);
  await s.until("host.window", (w) => w.content.width === SIZE.width && w.content.height === SIZE.height, "the window did not resize");
  // An inactive application shows its window behind the frontmost window, where its image regions do not draw and no frame is
  // presented (docs/spec/native-surfaces.md#image-regions).
  s.cleanup(await holdCovered(s));
  const shown = async (when) => t.diagnostic(`${s.app.name} occluded ${when}: ${(await s.get("host.window")).occluded}`);
  await shown("at the start");
  const names = (await s.request("exposure.list")).element.map((entry) => entry.name).filter((name) => name.startsWith("core."));
  const read = async (state) => {
    states[state] = await reading(s, names);
    if (state.endsWith(" add menu") || ["space rename", "project rename", "project home", "card sidebar"].includes(state)) {
      await retainDesignStateCapture(s, t, state);
    }
  };

  await read("workspace");

  const grid = await s.get("core.grid");
  for (const card of grid.cards.filter((c) => c.pane !== null)) {
    for (const kind of ["add", "split-x", "split-y"]) {
      if (!card.acts[kind].enabled || card.acts[kind].hidden) continue;
      await s.run("core.card.menu", { card: card.id, menu: kind });
      await s.until("core.picker", (picker) => picker.open && picker.items.length > 0, `the ${kind} menu of ${card.id} did not open`);
      await read(`${card.id} ${kind} menu`);
      await s.run("core.picker.close");
      await s.until("core.picker", (picker) => !picker.open, `the ${kind} menu of ${card.id} did not close`);
    }
    await s.run("core.card.tab-list", { card: card.id });
    await s.until("core.picker", (picker) => picker.open && picker.items.length > 0, `the tab list of ${card.id} did not open`);
    await read(`${card.id} tab list`);
    await s.run("core.picker.close");
    await s.until("core.picker", (picker) => !picker.open, `the tab list of ${card.id} did not close`);
  }

  const project = await s.get("core.project");
  for (const [kind, id] of [["space", project.activeSpaceId], ["project", project.id]]) {
    await s.run("core.rename.begin", { kind, id });
    await s.until("core.rename", (rename) => rename?.id === id, `the ${kind} rename did not start`);
    await read(`${kind} rename`);
    await s.run("core.rename.cancel");
    await s.until("core.rename", (rename) => rename === null, `the ${kind} rename did not stop`);
  }

  await s.run("core.settings.open");
  await s.until("core.settings-tab", (tab) => tab !== null, "the settings did not open");
  for (const scope of ["common", "project"]) {
    await s.run("core.settings-tab.scope", { scope });
    for (const page of ["look", "installed", "workspace", "sets"]) {
      await s.run("core.settings-tab.nav", { page });
      await s.until("core.settings-tab", (tab) => tab?.page === page && tab.scope === scope,
        `the settings did not show ${scope} ${page}`);
      await read(`settings ${scope} ${page}`);
    }
  }
  await s.run("core.settings.close");
  await s.until("core.settings-tab", (tab) => tab === null, "the settings did not close");

  const returnTo = (await s.get("core.project")).id;
  await s.run("core.projects.browse");
  await s.until("core.home", (home) => home.rows.length > 0, "the project home did not list projects");
  await read("project home");
  // The actions row holds the three buttons that run the home commands (docs/spec/projects.md#project-home).
  for (const name of ["core.home.add", "core.home.open-folder", "core.home.import"]) await s.rect(name);
  await s.run("core.home.search", { query: "no such project" });
  await s.until("core.home", (home) => home.rows.length === 0, "the search did not empty the project home");
  await s.rect("core.home.no-results");
  await read("project home without results");
  await s.run("core.home.search", { query: "" });
  await s.run("core.home.open", { project: returnTo });
  await s.until("core.screen", (screen) => screen.screen === "workspace", "the project home did not return to the workspace");

  await s.run("core.debug.open");
  const debug = await s.until("core.debug", (value) => value.open && value.entries.length === DEBUG_ENTRIES.length,
    "the debug view did not list the declared shared fixture");
  assert.ok(Array.isArray(debug.captures), "the debug observation must declare its capture ownership");
  for (const path of debug.captures) s.trackRecording(dirname(path));
  assert.deepEqual(debug.entries, DEBUG_ENTRIES, "hosts must render identical declared debug inputs before geometry is compared");
  await read("debug view");
  await s.run("core.debug.close");
  await s.until("core.debug", (debug) => !debug.open, "the debug view did not close");

  await cardSidebar(s);
  await read("card sidebar");
  await shown("at the end");
}

// The root of the fixture project of every host: one folder beside the configuration folders, removed after every host returned to its
// own fixture project.
const DESIGN_ROOT = join(process.env.SOKSAK_CONFIG_ROOT ?? tmpdir(), "soksak-check-design", "test-project");
after(() => rmSync(dirname(DESIGN_ROOT), { recursive: true, force: true }));

if (requiresAll(process.env)) test("every host places each workbench element of each state at the same place", { timeout: 900000 }, async (t) => {
  const readings = {};
  const stops = [];
  // A host that stops in one state keeps the states it read, so the differences of the other states are still reported.
  for (const app of Object.values(APPS)) {
    readings[app.name] = {};
    try {
      await walk(t, await open(t, app), readings[app.name]);
    } catch (error) {
      stops.push(`${app.name} stopped after ${Object.keys(readings[app.name]).length} states: ${error.message}`);
    }
  }
  const differences = designDifferences(readings);
  for (const line of [...stops, ...differences]) t.diagnostic(line);
  // Under the classic style the overflowing pane gives its bar room, under the overlay style the bar takes none.
  const style = requestedScrollerStyle(process.env);
  const styles = [];
  if (style !== null) {
    for (const [name, states] of Object.entries(readings)) {
      for (const state of ["settings common look", "settings project look"]) {
        if (!states[state]) continue;
        const bar = settingsPaneBar(states[state]);
        t.diagnostic(`${name} ${state}: the pane bar takes ${bar}`);
        const drawn = style === "Always" ? bar > DESIGN_TOLERANCE : Math.abs(bar) <= DESIGN_TOLERANCE;
        if (!drawn) styles.push(`${name} ${state}: the pane bar takes ${bar} under ${style}`);
      }
    }
  }
  assert.deepEqual({ stops, differences, styles }, { stops: [], differences: [], styles: [] });
});
