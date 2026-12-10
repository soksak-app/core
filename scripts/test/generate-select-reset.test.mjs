// The select of a choice resets its font to the font of its place (F1987-24): the spec names the reset, and the page writes the reset
// before the font of the box, so the plugin kit, which copies the page block, draws the same box (docs/spec/host-parity.md#components-from-one-spec).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const read = (path) => readFileSync(join(REPOSITORY, path), "utf8");

test("the spec of controlsSelect names the font reset", () => {
  const select = JSON.parse(read("docs/spec/components/controls.json")).components.find((each) => each.name === "controlsSelect");
  assert.equal(select.look.reset, "font");
});

test("the page block of controlsSelect resets the font before its font", () => {
  const css = read("packages/workbench/settings.css");
  const begin = css.indexOf("generated:begin controlsSelect ");
  const end = css.indexOf("generated:end controlsSelect");
  assert.ok(begin >= 0 && end > begin, "the block of controlsSelect exists");
  const block = css.slice(begin, end);
  assert.match(block, /\.set-select\{font:inherit;letter-spacing:inherit;/);
});
