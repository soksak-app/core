// The project bar zooms by the frame factor in each of its places, the column at a side of the work area too, as mygo and gpuikit read
// the lengths of the column through the frame factor (docs/spec/text-size.md).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const css = readFileSync(new URL("../app.css", import.meta.url), "utf8");
/** The selectors of the rules that zoom by --frame-text. */
const zoomed = () => [...css.matchAll(/([^{}]+)\{zoom:var\(--frame-text\)\}/g)].flatMap((rule) => rule[1].replace(/\/\*[\s\S]*?\*\//g, "").split(",").map((each) => each.trim()));

test("the project bar zooms by the frame factor in the first row, in the row under the work area and in the column", () => {
  for (const selector of [":root[data-frame-text] .chrome-bar > .tabs--project", ":root[data-frame-text] .workarea > .tabs--project",
    ":root[data-frame-text] .tabs--space", ":root[data-frame-text] .workarea > .project-column"]) {
    assert.ok(zoomed().includes(selector), `${selector} takes no zoom: ${zoomed().join(" | ")}`);
  }
});
