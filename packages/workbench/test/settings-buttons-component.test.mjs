// Every button of the settings tab that the design draws as UI.button is the Button of the component set (settings-components.js
// button, .set-btn), 28 high at md and 24 at sm, as mygo draws it. settings-controls.js composes components and exports no button of its
// own, and the name of a catalog entry and the applied chip are their own components (docs/spec/settings.md#controls).
import assert from "node:assert/strict";
import test from "node:test";
import { readFileSync } from "node:fs";

const controls = readFileSync(new URL("../settings-controls.js", import.meta.url), "utf8");

test("settings-controls.js exports no button, badge, chip, toggle or slider of its own", () => {
  for (const name of ["button", "badge", "chip", "toggle", "slider"]) {
    assert.doesNotMatch(controls, new RegExp(`^export function ${name}\\(`, "m"), `settings-controls.js exports its own ${name}`);
  }
});
