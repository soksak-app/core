// The set of a card sidebar stops before the band of its grip on the inner edge of its side (docs/spec/example-model.md#example-model):
// the holder margin of sidebarSet in sidebarCard of the spec, which the generator writes for the page, mygo and gpuikit, and which no
// hand rule of the page and no hand margin of a host draws. The test reads the spec and the sources and runs the writers; it spawns nothing.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";
import { repositorySpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const read = (path) => readFileSync(join(REPOSITORY, path), "utf8");
const writerOf = (target, index = 0) => generator.TARGETS.filter((entry) => entry.target === target)[index].write;
const set = () => repositorySpec().find((component) => component.name === "sidebarSet");
// The inner edge of each side, where its grip stands: the margin of the set on that edge is the divider.
const INNER = { left: ["right", "mr", 1], right: ["left", "ml", 3], top: ["bottom", "mb", 2], bottom: ["top", "mt", 0] };

test("the set of a card side keeps the divider free on the inner edge of its side, on every host", () => {
  const component = set();
  const css = writerOf("page", 1)(component);
  const go = writerOf("mygo")(component);
  const rust = writerOf("gpuikit")(component);
  for (const [side, [, call, at]] of Object.entries(INNER)) {
    const sides = ["0", "0", "0", "0"];
    sides[at] = "var(--divider)";
    assert.ok(css.includes(`.card-sidebar[data-side="${side}"] > .set{margin:${sides.join(" ")}}`), `the page rule of the ${side} side`);
    assert.match(go, new RegExp(`if insidebarcardside${side} \\{\\n\\t\\trow\\.Margin\\(`), `mygo margins the set of the ${side} side`);
    assert.match(rust, new RegExp(`\\.when\\(self\\.insidebarcardside${side}, \\|row\\| \\{\\s*row\\.${call}\\(self\\.look\\.length\\("divider"\\)\\)`), `gpuikit margins the set of the ${side} side`);
  }
});

test("no hand rule of the page and no hand margin of a host draws the inset of the set of a card side", () => {
  const css = read("packages/workbench/app.css");
  assert.doesNotMatch(css, /\.card-sidebar\[data-side=(left|right|top|bottom)\] > \.set\{margin/, "a hand rule margins the set");
  // mygo passes the side of the card sidebar to the generated set, and its named set takes no margin of its own.
  const screen = read("packages/workbench-mygo/src/sidebar_screen.go");
  assert.match(screen, /s\.sidebarSet\(c, setWidth, setRoom, func\(\) \{/, "mygo draws the set of a sidebar by the generated sidebarSet");
  assert.doesNotMatch(read("packages/workbench-mygo/src/components_sidebar.go"), /func sidebarNamedSet\([^)]*inset/, "the named set of mygo takes the insets by hand");
  // gpuikit draws the set of a side by the generated SidebarSet with the flag of its side, in place of a hand div of its margins.
  const cards = read("packages/workbench-gpuikit/src/components_cards.rs");
  assert.doesNotMatch(cards, /"left" => set\.mr\(divider\)/, "the side column of gpuikit margins its set by hand");
  assert.match(cards, /SidebarSet::new\(/, "the side column of gpuikit draws the generated SidebarSet");
});
