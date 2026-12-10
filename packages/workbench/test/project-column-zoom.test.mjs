// The project bar zooms by the frame factor in each of its places, the column at a side of the work area too, as mygo and gpuikit read
// the lengths of the column through the frame factor (docs/spec/text-size.md).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

// The column and the row under the work area are projectColumn and projectRow of home.css, whose frame look zooms them (F1987-34.16).
const css = ["../app.css", "../home.css"].map((file) => readFileSync(new URL(file, import.meta.url), "utf8")).join("\n");
/** The selectors of the rules that zoom by --frame-text. */
const zoomed = () => [...css.matchAll(/([^{}]+)\{zoom:var\(--frame-text\)\}/g)].flatMap((rule) => rule[1].replace(/\/\*[\s\S]*?\*\//g, "").split(",").map((each) => each.trim()));

test("the project bar zooms by the frame factor in the first row, in the row under the work area and in the column", () => {
  // The row of the project tabs in the title bar is projectTabs of docs/spec/components/menu.json, whose frame look zooms the class .tabs
  // that the row carries (F1987-56.06).
  for (const selector of [":root[data-frame-text] .tabs", ":root[data-frame-text] .project-row",
    ":root[data-frame-text] .tabs--space", ":root[data-frame-text] .project-column"]) {
    assert.ok(zoomed().includes(selector), `${selector} takes no zoom: ${zoomed().join(" | ")}`);
  }
});
