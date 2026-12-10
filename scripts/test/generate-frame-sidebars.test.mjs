// The grid of a card with its sidebars (F1987-50.04): while a card holds a sidebar, the page lays it in three columns, the left
// sidebar, the content and the right sidebar, and five rows, the head, the top sidebar, the content, the bottom sidebar and the foot, as
// `.card:has(> .card-sidebar){grid-template-columns;grid-template-rows}` of app.css drew it by hand. The size of each side is the page
// property --p<side initial>, which the plane sets on the card while its sidebar shows. A frame of the look sidebars, the component of the
// sidebar part, writes that rule; mygo and gpuikit place each sidebar by its rectangle, so they write the same frame as without it. The
// test runs only the writers of scripts/generate-components.mjs on the frame of the spec.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { readSpec, TARGETS } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const CARD = JSON.parse(readFileSync(join(REPOSITORY, "docs/spec/components/card.json"), "utf8"));
const SIDEBAR = JSON.parse(readFileSync(join(REPOSITORY, "docs/spec/components/sidebar.json"), "utf8"));
const write = (target, comment) => TARGETS.find((each) => each.target === target && each.comment === comment).write;
const side = SIDEBAR.components.find((each) => each.name === "sidebarCard");
// The parts that the flag folded of the side holds, whose holder rules read that flag (F1987-54.02).
const held = ["sidebarSet", "sidebarStatus"].map((name) => SIDEBAR.components.find((each) => each.name === name));
// The frame of the spec without the look sidebars, whatever the repository gives it.
const bare = () => {
  const component = structuredClone(CARD.components.find((each) => each.name === "cardFrame"));
  delete component.look.sidebars;
  return component;
};
const withLook = (look) => ({ ...bare(), look: { ...bare().look, ...look } });
const read = (component) => readSpec({ components: [side, component, ...held] }, DECLARATION)[1];

test("a frame takes the look sidebars of a component of the spec and refuses another name", () => {
  assert.doesNotThrow(() => read(withLook({ sidebars: "sidebarCard" })));
  assert.throws(() => read(withLook({ sidebars: "nothing" })), /the look sidebars nothing is no component of the spec/);
  assert.throws(() => read(withLook({ sidebars: 3 })), /the look sidebars 3 is no component of the spec/);
});

test("the page lays a card that holds a sidebar in the tracks of its sides", () => {
  const css = write("page", "css")(read(withLook({ sidebars: "sidebarCard" }))).split("\n");
  assert.ok(css.includes(".card:has(> .card-sidebar){grid-template-columns:var(--pl,0px) minmax(0,1fr) var(--pr,0px);"
    + "grid-template-rows:minmax(0,var(--head-h)) var(--pt,0px) minmax(0,1fr) var(--pb,0px) minmax(0,var(--foot-h))}"), css.join("\n"));
  assert.ok(!write("page", "css")(read(bare())).includes(":has("));
});

test("mygo and gpuikit write the same frame with and without the look sidebars", () => {
  assert.equal(write("mygo", "go")(read(withLook({ sidebars: "sidebarCard" }))), write("mygo", "go")(read(bare())));
  assert.equal(write("gpuikit", "rust")(read(withLook({ sidebars: "sidebarCard" }))), write("gpuikit", "rust")(read(bare())));
});

test("the frame of the spec takes the sidebars of sidebarCard and app.css holds the grid only in its block", () => {
  assert.equal(CARD.components.find((each) => each.name === "cardFrame").look.sidebars, "sidebarCard");
  const css = readFileSync(join(REPOSITORY, "packages/workbench/app.css"), "utf8");
  assert.equal(css.split(".card:has(> .card-sidebar){grid-template-columns").length, 2);
  assert.match(css, /generated:begin cardFrame[^]*\.card:has\(> \.card-sidebar\)\{grid-template-columns[^]*generated:end cardFrame/);
});
