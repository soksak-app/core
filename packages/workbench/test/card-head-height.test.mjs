// The header of a card is 28px high, the design height of .card-h (docs/design/settings-projects-plugins.html), declared as the chrome metric head-h.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const declared = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8")).chrome;

test("the card header is 28px high, the design height", () => {
  assert.equal(declared["head-h"], "28px");
});
