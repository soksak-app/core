// The page 동작 of the settings declares the groups, the rows and their descriptions that docs/spec/settings.md states, so a
// description that the spec does not state is not declared (docs/spec/settings.md#behavior). The design shows no group card and no
// card auto-arrange choice on the page 동작, so neither copy of the declaration names them (docs/spec/settings.md#behavior).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const declared = () => JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8"));

test("the page 동작 has no group card and no cardArrange item, because the design shows neither", () => {
  const declaration = declared();
  assert.equal(declaration.rows.groups.behavior.some((group) => group.id === "card"), false, "the rows copy declares the group 카드");
  assert.equal(declaration.settingsPages.find((page) => page.id === "behavior").sections.some((section) => section.id === "card"), false, "the settings page copy declares the group 카드");
  assert.equal("cardArrange" in declaration.settings.defaults, false, "the defaults declare cardArrange");
  assert.equal("cardArrange" in declaration.settings.choices, false, "the choices declare cardArrange");
});
