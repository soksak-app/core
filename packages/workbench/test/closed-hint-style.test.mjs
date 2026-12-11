// The page stylesheet omits the closed-settings hint after its removal.
import assert from "node:assert/strict";
import test from "node:test";
import { readFileSync } from "node:fs";

const css = readFileSync(new URL("../app.css", import.meta.url), "utf8");

test("the page stylesheet no longer draws a closed-settings hint", () => {
  assert.doesNotMatch(css, /\.closed-hint/);
});
