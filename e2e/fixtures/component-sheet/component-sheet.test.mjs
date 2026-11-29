// The component sheet fixture installs into a disposable config folder and its page lists each form component once, in the
// declaration order of the design's form components (docs/spec/settings.md#controls).
import assert from "node:assert/strict";
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { test } from "node:test";

const FIXTURE = join(dirname(fileURLToPath(import.meta.url)), "..", "..", "..", "docs", "spec", "cases", "component-sheet", "plugin.json");
// The rows of the design sheet (docs/spec/cases/form-components-sheet.json), one item per row in the same order.
const SHEET = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/form-components-sheet.json", import.meta.url), "utf8"));
const COMPONENTS = SHEET.components.map((component) => component.name);
const ORDER = COMPONENTS;

test("the component sheet installs into a disposable config folder and its page lists each component once, in order", () => {
  const config = mkdtempSync(join(tmpdir(), "component-sheet-config-"));
  try {
    const installed = join(config, "plugins", "componentsheet", "plugin.json");
    mkdirSync(dirname(installed), { recursive: true });
    copyFileSync(FIXTURE, installed);
    const manifest = JSON.parse(readFileSync(installed, "utf8"));
    assert.equal(manifest.settings.length, 1, "one settings page");
    const page = manifest.settings[0];
    assert.equal(page.sections.length, 1, "one section");
    const items = page.sections[0].items;
    assert.deepEqual(items.map((item) => item.component), ORDER, "one item per sheet row, in the sheet order");
    const declaredCommands = new Set(manifest.exposes.commands.map((command) => command.name));
    const declaredStatus = new Set(manifest.exposes.status.map((status) => status.name));
    for (const item of items) {
      for (const name of [item.command, ...(item.commands ?? [])].filter(Boolean)) {
        assert.ok(declaredCommands.has(name), `${name} is a declared command`);
      }
      if (item.source) assert.ok(declaredStatus.has(item.source), `${item.source} is a declared status`);
    }
  } finally {
    rmSync(config, { recursive: true, force: true });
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
