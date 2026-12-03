// A project tab of the top bar is the design chip of 24px high (docs/design/settings-projects-plugins.html, .tchip in the .tb top bar), declared as the chrome metric project-chip-h.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const declared = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8")).chrome;

test("the project tab of the top bar is 24px high, the design chip height", () => {
  assert.equal(declared["project-chip-h"], "24px");
});
