// Every icon that the component sheet fixture names is an icon that the workbench declares (docs/spec/settings.md#rows). The check
// reads the declarations of the workbench package, so it lives in the workbench unit tests and not in a window check.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

test("every icon that the component sheet names is a declared icon of the workbench", () => {
  const manifest = JSON.parse(readFileSync(new URL("../../../e2e/fixtures/component-sheet/componentsheet/plugin.json", import.meta.url), "utf8"));
  const declared = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8")).icons;
  for (const item of manifest.settings.flatMap((page) => page.sections.flatMap((section) => section.items))) {
    for (const icon of [item.icon, ...Object.values(item.icons ?? {})].filter(Boolean)) {
      assert.ok(Object.hasOwn(declared, icon), `item ${item.label} names the icon ${icon}, which workbench.json does not declare`);
    }
  }
});
