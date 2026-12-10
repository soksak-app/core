// The edge of a hidden window side (F1987-42.18, docs/spec/external-sidebars.md#sidebar-head-and-edge): sidebarEdge is a row placed absolute
// at its side, whose modifier of side sets the place lengths of that side from the chrome of the sidebar edge, 2 points from the side and
// 30% short at each end; its button sidebarEdgeButton is a pressed button of the plus icon and the side name, shown while the content area of
// the stage is hovered (reveal of planeStage). The test reads the spec and runs the page, mygo and gpuikit writers only; it spawns nothing.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";
import { readSpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const specOf = (file) => JSON.parse(readFileSync(join(REPOSITORY, "docs/spec/components", file), "utf8")).components;
const COMPONENTS = [...specOf("sidebar.json"), ...specOf("card.json")];
const find = (name) => {
  const component = COMPONENTS.find((each) => each.name === name);
  assert.ok(component, `${name} is a component of the spec`);
  return component;
};
const readNamed = (name) => readSpec({ components: COMPONENTS }, DECLARATION).find((component) => component.name === name);
const writerOf = (target, index = 0) => generator.TARGETS.filter((entry) => entry.target === target)[index].write;
/** The place lengths of a modifier that are set, the null ones unset. */
const setLengths = (modifier) => Object.fromEntries(Object.entries(modifier.place).filter(([, value]) => value !== null));

test("sidebarEdge is a row of the sidebar family placed absolute, with a side choice", () => {
  const edge = find("sidebarEdge");
  assert.equal(edge.family, "sidebar");
  assert.equal(edge.parts.kind, "row");
  assert.deepEqual(edge.place, { position: "absolute" });
  assert.deepEqual(edge.params.find((param) => param.name === "side"), {
    name: "side", kind: "choice", values: ["left", "right", "top", "bottom"], default: "left",
  });
});

test("each side of sidebarEdge sets its place lengths from the sidebar edge chrome", () => {
  const sides = Object.fromEntries(find("sidebarEdge").modifiers.map((modifier) => [modifier.value, modifier]));
  assert.deepEqual(Object.keys(sides).sort(), ["bottom", "left", "right", "top"]);
  assert.ok(find("sidebarEdge").modifiers.every((modifier) => modifier.modifier === "side"));
  assert.deepEqual(setLengths(sides.left), { left: "sidebar-edge-inset", top: "sidebar-edge-offset", bottom: "sidebar-edge-offset", width: "sidebar-edge-w" });
  assert.deepEqual(setLengths(sides.right), { right: "sidebar-edge-inset", top: "sidebar-edge-offset", bottom: "sidebar-edge-offset", width: "sidebar-edge-w" });
  assert.deepEqual(setLengths(sides.top), { top: "sidebar-edge-inset", left: "sidebar-edge-offset", right: "sidebar-edge-offset", height: "sidebar-edge-w" });
  assert.deepEqual(setLengths(sides.bottom), { bottom: "sidebar-edge-inset", left: "sidebar-edge-offset", right: "sidebar-edge-offset", height: "sidebar-edge-w" });
});

test("the page places each side with the chrome custom properties", () => {
  const js = writerOf("page")(readNamed("sidebarEdge"));
  assert.match(js, /el\.style\.top = [^;]*var\(--sidebar-edge-offset\)/);
  assert.match(js, /var\(--sidebar-edge-inset\)/);
  assert.match(js, /var\(--sidebar-edge-w\)/);
});

test("mygo and gpuikit place the percentage of the side as a percent setter and a relative length", () => {
  const edge = readNamed("sidebarEdge");
  assert.match(writerOf("mygo")(edge), /\.TopPercent\(30\)/);
  assert.match(writerOf("gpuikit")(edge), /gpui_kit::relative\(0\.3\)/);
});

test("the edge is shown while the content area of the stage is hovered", () => {
  const edge = find("sidebarEdge");
  assert.deepEqual(edge.look.reveal, { flags: [], on: "hover", of: "planeStage", hoverLook: { border: "line2", background: "bg2" } });
  assert.deepEqual(readNamed("sidebarEdge").look.reveal, { flags: [], on: "hover", of: "planeStage", hoverLook: { border: "line2", background: "bg2" }, group: "stage" });
  assert.match(writerOf("page", 1)(readNamed("sidebarEdge")), /\.stage:hover \.sidebar-edge\{opacity:var\(--opaque\)\}/);
  // While the stage is hovered the edge draws the dashed line2 border and the bg2 background, as .area:hover .edge does (design line 78).
  assert.ok(writerOf("page", 1)(readNamed("sidebarEdge")).includes(".stage:hover .sidebar-edge{border:var(--bw) dashed var(--line2);background:var(--bg2)}"));
});

test("sidebarEdgeButton draws a dashed hover border on every host", () => {
  const button = readNamed("sidebarEdgeButton");
  assert.match(writerOf("page", 1)(button), /button\.sidebar-edge__button:hover[^{}]*\{[^}]*border-style:dashed/);
  assert.match(writerOf("mygo")(button), /BorderStyle\(ui\.BorderDashed\)/);
  assert.match(writerOf("gpuikit")(button), /\.border_dashed\(\)/);
});

test("sidebarEdgeButton has a generated focus-visible style on every host", () => {
  const button = readNamed("sidebarEdgeButton");
  assert.match(writerOf("page", 1)(button), /button\.sidebar-edge__button:focus-visible\{/);
  assert.match(writerOf("mygo")(button), /FocusVisible\(\)/);
  assert.match(writerOf("gpuikit")(button), /\.focus_visible\(/);
});

test("sidebarEdgeButton is a pressed button of the plus icon and the side name", () => {
  const button = find("sidebarEdgeButton");
  assert.equal(button.role, "button");
  assert.equal(button.parts.kind, "button");
  assert.equal(button.parts.kind, "button");
  assert.equal(button.parts.text, "label");
  assert.deepEqual(button.parts.children.map((child) => [child.kind, child.kind === "icon" ? child.icon : child.text]), [["icon", "icon"], ["text", "label"]]);
  assert.deepEqual(button.params.map((param) => [param.name, param.kind]), [["name", "element"], ["label", "text"], ["icon", "icon"], ["item", "item"], ["side", "choice"]]);
  assert.deepEqual(button.behaviors, ["press"]);
  // The label of a left or right edge is written vertical, one character per line; the top and bottom edges read across (design line 80).
  assert.deepEqual(button.modifiers.map((modifier) => [modifier.modifier, modifier.value, modifier.look]), [["side", "left", { writing: "vertical" }], ["side", "right", { writing: "vertical" }]]);
  assert.ok(writerOf("page", 1)(readNamed("sidebarEdgeButton")).includes('button.sidebar-edge__button[data-side="left"]{writing-mode:vertical-rl}'));
  assert.deepEqual(button.states.find((state) => state.state === "hover").look, { color: "fg", background: "acc-soft", border: "rail", dashed: true });
  assert.equal(button.look.color, "fg3");
});
