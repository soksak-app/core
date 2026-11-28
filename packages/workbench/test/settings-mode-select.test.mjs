// The mode of the look page is a Select of the design's three values (docs/spec/settings.md#pages, the row of the mode in the group Theme).
// The declaration names the component, and the page draws the row with it (docs/spec/settings.md#controls).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { openSettingsTab, startSettingsTab } from "./support/settings-tab-window.mjs";

const ctx = await startSettingsTab(null, { wireCase: "settings-mode-select" });
await openSettingsTab(ctx);
const { declaredPage } = await import("../settings-declared.js");
const declaration = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8"));
const look = declaration.settingsPages.find((page) => page.id === "look");

test("the mode of the look page is declared as a Select of the three values of the design", () => {
  const item = look.sections.flatMap((section) => section.items).find((entry) => entry.key === "mode");
  assert.equal(item.component, "Select");
  assert.deepEqual(item.values.map((value) => value.value), ["dark", "light", "system"]);
});

test("the look page draws the mode row as a select box, not as a segment", () => {
  // The section that holds the mode, drawn alone: the look page also holds a preview item that the component set does not draw yet.
  const modeSection = look.sections.find((entry) => entry.items.some((item) => item.key === "mode"));
  const [section] = declaredPage({ id: look.id, label: look.label, description: look.description, sections: [modeSection] });
  const row = section.querySelector('[data-key="mode"]')?.closest(".set-row");
  assert.ok(row.querySelector(".set-select"), "the mode row draws no select box");
  assert.equal(row.querySelector(".set-segmented"), null, "the mode row draws a segment");
});
