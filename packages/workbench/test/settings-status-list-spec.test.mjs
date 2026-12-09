// The box of the rows of a Status (.integ-list of the design) is settingsStatusList of docs/spec/components/settings.json: a list named by
// the label of its item, the rule border and the set-status-r corner, which clips its rows and draws the rule line between two rows; the
// rows draw no line of their own (docs/spec/settings.md#declarations, F1987-8.83).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const source = readFileSync(new URL("../settings-components.js", import.meta.url), "utf8");
const css = readFileSync(new URL("../settings.css", import.meta.url), "utf8").split("\n");

test("the box of a Status is settingsStatusList, named by the label of its item", () => {
  assert.match(source, /settingsStatusListElement\(document\.createElement\("div"\), \{ label \}\)/);
  assert.equal(/expose = "core\.settings-tab\.setup"/.test(source), false, "a Status row is named core.settings-tab.setup");
});

test("the rules of the box are the generated block, and no hand rule draws the line of a row", () => {
  const start = css.findIndex((line) => line.includes("generated:begin settingsStatusList "));
  const end = css.findIndex((line) => line.includes("generated:end settingsStatusList "));
  assert.ok(start >= 0 && end > start, "settings.css holds the generated block settingsStatusList");
  const named = (selector) => css.map((line, index) => ({ line, index })).filter(({ line }) => line.split("{")[0].split(",").some((part) => part.trim() === selector));
  const [box] = named(".set-status");
  assert.equal(named(".set-status").length, 1, "no hand rule names .set-status");
  assert.ok(box.index > start && box.index < end, ".set-status stands in the block settingsStatusList");
  for (const declaration of ["flex-direction:column", "width:var(--fill)", "border:var(--bw) solid var(--rule)", "border-radius:var(--set-status-r)", "overflow:hidden"]) {
    assert.ok(box.line.includes(declaration), `.set-status declares ${declaration}`);
  }
  const [between] = named(".set-status>*+*");
  assert.ok(between !== undefined && between.index > start && between.index < end, "the block draws the line between two rows");
  assert.equal(named(".set-status__row:first-child").length, 0, "a hand rule takes the line off the first row");
  const row = css.slice(css.findIndex((line) => line.startsWith(".set-status__row {")), css.length);
  assert.equal(row.slice(0, row.indexOf("}")).some((line) => line.includes("border-top")), false, "a row draws a line of its own");
});
