// The diagnostics page takes its menu entry and its sections from settingsPages, and rows.pages does not list it (docs/spec/settings.md#menu).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const declaration = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8"));

test("rows.pages does not list the diagnostics page, which settingsPages declares", () => {
  assert.equal(declaration.rows.pages.some((page) => page.id === "diag"), false);
  assert.ok(declaration.settingsPages.some((page) => page.id === "diag" && page.icon === "settings-diag"));
});

test("the menu of the settings group lists the diagnostics page after the agents page", async () => {
  const { PAGES } = await import("../settings-rows.js");
  const ids = PAGES.map((page) => page.id);
  assert.deepEqual(ids, ["look", "workspace", "sets", "behavior", "agents", "diag"]);
  const diag = PAGES.find((page) => page.id === "diag");
  assert.equal(diag.name, "진단");
  assert.equal(diag.icon, "settings-diag");
});
