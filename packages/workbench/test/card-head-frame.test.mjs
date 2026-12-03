// The header of a card has the gap of 8px and the side padding of 10px of the design .card-h (docs/design/settings-projects-plugins.html), declared as the chrome metrics card-head-gap and card-head-pad.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const declared = JSON.parse(readFileSync(new URL("../workbench.json", import.meta.url), "utf8")).chrome;

test("the card header has the design gap and side padding", () => {
  assert.equal(declared["card-head-gap"], "8px", "card-head-gap is not 8px");
  assert.equal(declared["card-head-pad"], "10px", "card-head-pad is not 10px");
});
