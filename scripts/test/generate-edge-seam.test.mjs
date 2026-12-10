// The grip of a card sidebar (F1987-42.15, docs/spec/example-model.md#example-model) is a seam on the inner edge of its side: the
// element of its name of the role separator on every host, named by its title, the band of its thickness along the inner edge of its
// side with the resize cursor of that side, the pointer while its side is folded, and then three dots at its center in the fill of the
// grip and in the active color under the pointer. A press folds or opens the side and a drag sizes it. The test reads the spec and runs
// the writers only; it spawns nothing.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";
import { readSpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const SIDEBAR = JSON.parse(readFileSync(join(REPOSITORY, "docs/spec/components/sidebar.json"), "utf8"));
const writerOf = (target, index = 0) => generator.TARGETS.filter((entry) => entry.target === target)[index].write;
const grip = () => readSpec({ components: [SIDEBAR.components.find((each) => each.name === "sidebarGrip")] }, DECLARATION)[0];

test("the sidebar grip is a seam of its side, folded flag and title", () => {
  const component = grip();
  assert.equal(component.role, "separator");
  assert.deepEqual(component.parts, { kind: "seam", side: "side", fold: "folded", label: "title" });
  assert.deepEqual(component.behaviors, ["press", "drag"]);
});

test("the page draws the grip on the inner edge of its side and three dots while it is folded", () => {
  const component = grip();
  const js = writerOf("page")(component);
  assert.match(js, /el\.setAttribute\("role", "separator"\);/);
  assert.match(js, /el\.setAttribute\("aria-label", title\);/);
  assert.match(js, /el\.dataset\.sideOf = side;/);
  assert.match(js, /el\.dataset\.folded = String\(folded\);/);
  const css = writerOf("page", 1)(component);
  assert.match(css, /\.card-sidebar__grip\[data-side-of=left\]\{right:0\}/);
  assert.match(css, /\.card-sidebar__grip\[data-side-of=top\],\.card-sidebar__grip\[data-side-of=bottom\]\{left:0;right:0;height:var\(--divider\);cursor:row-resize\}/);
  assert.match(css, /\.card-sidebar__grip\[data-folded=true\]\{cursor:pointer\}/);
  assert.match(css, /\.card-sidebar__grip\[data-folded=true\]::after\{content:"";[^}]*width:var\(--grip-dot\)/);
});

test("mygo draws the grip as a splitter of its title on the inner edge of its side, with three dots while folded", () => {
  const go = writerOf("mygo")(grip());
  assert.match(go, /func \(s \*Shell\) sidebarGrip\(c \*ui\.Context, side ui\.Rect, name, command, key, edge, title string, folded bool, input func\(run func\(params any\)\) func\(ui\.InputEvent\) bool\) ui\.Element \{/);
  assert.match(go, /\.Role\(ui\.RoleSplitter\)\.Label\(title\)\.Tooltip\(title\)/);
  assert.match(go, /cursor = ui\.CursorPointer/);
  assert.match(go, /for at := float32\(-1\); at <= 1; at\+\+ \{/);
});

test("gpuikit draws the grip as a separator of its title that a press and a drag run", () => {
  const rust = writerOf("gpuikit")(grip());
  assert.match(rust, /pub struct SidebarGrip \{/);
  assert.match(rust, /pub struct SidebarGripDrag \{/);
  assert.match(rust, /crate::components::accessible\([\s\S]*?"separator",\s*self\.title\.clone\(\),?\s*\)/);
  assert.match(rust, /\.on_drag\(\s*SidebarGripDrag \{/);
  assert.match(rust, /Bound::new\(self\.binder\.clone\(\), self\.name\.clone\(\), strip\)[\s\S]*?\.role\("separator"\)/);
});
