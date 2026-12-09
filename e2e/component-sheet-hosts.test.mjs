// Captures the component sheet page of the fixture componentsheet in each host, in light and dark mode, at a window of 1200 by 800 and
// zoom 1, and compares the sizes of its elements across the hosts within 0.5 (docs/spec/settings.md#controls, F1259-5-3). The stills
// are observations for inspection at original resolution (docs/operations/examples.md#window-check-operation); the check fails when a
// host does not show the page, reports an error, or differs from another host in a width or a height by more than 0.5.
import assert from "node:assert/strict";
import { copyFileSync, mkdirSync, realpathSync, rmSync, unlinkSync } from "node:fs";
import { dirname, join } from "node:path";
import test from "node:test";

import { APPS, open, requiresAll } from "@soksak/window-check/app.mjs";
import { pathInside } from "../scripts/temporary-folder.mjs";
import { fresh } from "./fixture.mjs";
import { fileURLToPath } from "node:url";

const OUTPUT = fileURLToPath(new URL("../target/component-sheet-hosts/", import.meta.url)).replaceAll("\\", "/");
const PLUGIN = "componentsheet";
const WINDOW = { width: 1200, height: 800 };
const MODES = ["light", "dark"];
const TOLERANCE = 0.5;
// The controls of the form components of the sheet, as the settings components expose them (packages/workbench/settings-components.js
// and settings-controls.js). An element name that the page does not draw has no element and is read as no size.
const NAMES = [
  "core.settings-tab.choice", "core.settings-tab.segmented", "core.settings-tab.select-value", "core.settings-tab.text",
  "core.settings-tab.stepper", "core.settings-tab.number-value", "core.settings-tab.step", "core.settings-tab.set",
  "core.settings-tab.badge", "core.settings-tab.chip", "core.settings-tab.value-chip", "core.settings-tab.order",
  "core.settings-tab.theme", "core.settings-tab.status-row", "core.settings-tab.item-search", "core.settings-tab.button",
];
// The requests in flight at once while a state is read, and the most elements that one name may have.
const AT_ONCE = 12;
const MOST = 256;
const UNSHOWN = /has no element|is not registered/;

// The sizes of each host and mode, by host name, then mode, then element name.
const readings = new Map();

/**
 * The window sizes of the shown elements of name, in element order. An element without an area is not shown: the page keeps a
 * hidden element in its document with an empty rectangle, and the native workbench has no element for it.
 */
async function shownSizes(s, name) {
  const sizes = [];
  for (let index = 0; index < MOST; index += 1) {
    let rect;
    try {
      rect = await s.rect(name, index);
    } catch (error) {
      if (UNSHOWN.test(error.message)) return sizes;
      throw error;
    }
    if (rect.width > 0 || rect.height > 0) sizes.push({ width: rect.width, height: rect.height });
  }
  throw new Error(`${name} has more than ${MOST} elements`);
}

/** The shown sizes of every element name of the sheet in the current state, by name. */
async function reading(s) {
  await s.presented();
  const found = {};
  for (let start = 0; start < NAMES.length; start += AT_ONCE) {
    await Promise.all(NAMES.slice(start, start + AT_ONCE).map(async (name) => {
      const sizes = await shownSizes(s, name);
      if (sizes.length) found[name] = sizes;
    }));
  }
  return found;
}

/** The differences of the sizes of one element name between the hosts of one mode, as text for the failure message. */
function differences(mode, name) {
  const hosts = [...readings].map(([host, byMode]) => [host, byMode.get(mode)[name] ?? []]);
  const [[reference, expected], ...others] = hosts;
  const lines = [];
  for (const [host, sizes] of others) {
    if (sizes.length !== expected.length) {
      lines.push(`${mode} ${name}: ${host} draws ${sizes.length} elements and ${reference} draws ${expected.length}`);
      continue;
    }
    sizes.forEach((size, index) => {
      for (const key of ["width", "height"]) {
        if (Math.abs(size[key] - expected[index][key]) > TOLERANCE) {
          lines.push(`${mode} ${name} ${index}: ${key} ${host} ${size[key]} and ${reference} ${expected[index][key]} differ by more than ${TOLERANCE}`);
        }
      }
    });
  }
  return lines;
}

for (const app of Object.values(APPS))
  test(`${app.name}: the component sheet in light and dark at 1200 by 800`, { timeout: 300000 }, async (t) => {
    const s = await open(t, app);
    await fresh(s, { startPlugin: PLUGIN });
    await s.run("host.window.resize", WINDOW);
    await s.until("host.window", (w) => w.content.width === WINDOW.width && w.content.height === WINDOW.height,
      `the window did not take ${WINDOW.width} by ${WINDOW.height}`);
    await s.run("core.settings.open");
    await s.until("core.settings-tab", (tab) => tab !== null, "the settings did not open");
    await s.run("core.settings-tab.plugin", { plugin: PLUGIN });
    mkdirSync(OUTPUT, { recursive: true });
    const byMode = new Map();
    for (const mode of MODES) {
      await s.run("core.settings.set", { patch: { mode } });
      await s.until("core.settings", (value) => value.values.mode === mode, `the mode did not become ${mode}`);
      const sizes = await reading(s);
      assert.ok(Object.keys(sizes).length > 0, `${app.name} draws no element of the component sheet in ${mode}`);
      byMode.set(mode, sizes);
      const { path } = await s.request("diagnostics.capture.still", {});
      // The still lies in a folder of the capture folder of the application, and a reply with an empty or relative path is refused.
      const still = pathInside(realpathSync(dirname(path)), realpathSync(join(s.app.configDir, "logs", "captures")));
      s.cleanup(() => rmSync(still, { recursive: true, force: true }));
      copyFileSync(path, join(OUTPUT, `${app.name}-${mode}.png`));
      unlinkSync(path);
      t.diagnostic(`still ${join(OUTPUT, `${app.name}-${mode}.png`)}`);
    }
    readings.set(app.name, byMode);
  });

if (requiresAll(process.env))
  test("every host draws each element of the component sheet with the same width and height within 0.5, in light and dark", () => {
    assert.equal(readings.size, Object.keys(APPS).length, "every host must have run its capture before the comparison");
    const lines = MODES.flatMap((mode) => NAMES.flatMap((name) => differences(mode, name)));
    assert.deepEqual(lines, [], "the hosts differ in the sizes of the component sheet");
  });
