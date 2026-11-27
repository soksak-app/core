// The component sheet fixture installs into a disposable config folder and its page lists each form component once, in the
// declaration order of the design's form components (docs/spec/settings.md#controls).
import assert from "node:assert/strict";
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { test } from "node:test";

const FIXTURE = join(dirname(fileURLToPath(import.meta.url)), "componentsheet", "plugin.json");
const COMPONENTS = ["Button", "Toggle", "Segmented", "Select", "Text", "Number", "Slider", "Search", "Badge", "Chip", "Order", "Theme", "Status"];
const ORDER = ["Button", "Button", "Button", "Button", "Button", "Button", "Button", "Toggle", "Segmented", "Select", "Text", "Number", "Slider", "Search", "Badge", "Chip", "Order", "Theme", "Status"];

test("the component sheet installs into a disposable config folder and its page lists each component once, in order", (t) => {
  const config = mkdtempSync(join(tmpdir(), "component-sheet-config-"));
  t.after(() => rmSync(config, { recursive: true, force: true }));
  const installed = join(config, "plugins", "componentsheet", "plugin.json");
  mkdirSync(dirname(installed), { recursive: true });
  copyFileSync(FIXTURE, installed);
  const manifest = JSON.parse(readFileSync(installed, "utf8"));
  assert.equal(manifest.settings.length, 1, "one settings page");
  const page = manifest.settings[0];
  assert.equal(page.sections.length, 1, "one section");
  const items = page.sections[0].items;
  assert.deepEqual(items.map((item) => item.component), ORDER, "the items follow the declaration order");
  for (const component of COMPONENTS) {
    assert.ok(items.some((item) => item.component === component), `${component} is listed`);
  }
  const declaredCommands = new Set(manifest.exposes.commands.map((command) => command.name));
  const declaredStatus = new Set(manifest.exposes.status.map((status) => status.name));
  for (const item of items) {
    for (const name of [item.command, ...(item.commands ?? [])].filter(Boolean)) {
      assert.ok(declaredCommands.has(name), `${name} is a declared command`);
    }
    if (item.source) assert.ok(declaredStatus.has(item.source), `${item.source} is a declared status`);
  }
});

test("the surface of the component sheet publishes each declared status that its Badge and Status components read", () => {
  const manifest = JSON.parse(readFileSync(FIXTURE, "utf8"));
  const script = readFileSync(join(dirname(FIXTURE), "ui", "app.js"), "utf8");
  for (const status of manifest.exposes.status) {
    assert.ok(script.includes(`expose.status("${status.name}"`), `${status.name} is published by the surface script`);
  }
});

test("every icon that the component sheet names is a declared icon of the workbench", () => {
  const manifest = JSON.parse(readFileSync(FIXTURE, "utf8"));
  const declared = JSON.parse(readFileSync(new URL("../../../packages/workbench/workbench.json", import.meta.url), "utf8")).icons;
  for (const item of manifest.settings.flatMap((page) => page.sections.flatMap((section) => section.items))) {
    for (const icon of [item.icon, ...Object.values(item.icons ?? {})].filter(Boolean)) {
      assert.ok(Object.hasOwn(declared, icon), `item ${item.label} names the icon ${icon}, which workbench.json does not declare`);
    }
  }
});
