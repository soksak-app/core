// The heading of a group of the picker (.vs-qp-g of the design) is pickerGroup of the spec on every host: the map of the plane of the
// group, u-12 wide and size-lead high at the named stroke picker-group in muted, and the name of the group, both keyed by the group. No
// workbench draws the map or the name by hand.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { coverage, INVENTORY } from "../component-coverage.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const read = (path) => readFileSync(join(REPOSITORY, path), "utf8");
const spec = JSON.parse(read("docs/spec/components/menu.json")).components.find((component) => component.name === "pickerGroup");
const declaration = JSON.parse(read("packages/workbench/workbench.json"));

test("pickerGroup draws the map of the plane and the name of the group, keyed by the group", () => {
  const children = spec.parts.children;
  assert.ok(Array.isArray(children), "pickerGroup has no nested parts");
  const map = children.find((child) => child.kind === "svg");
  assert.deepEqual([map?.name, map?.look], ["core.picker.group-icon", { size: "size-lead", width: "u-12", stroke: "picker-group", color: "muted" }]);
  const name = children.find((child) => child.kind === "text");
  assert.equal(name?.name, "core.picker.group-name");
  assert.ok(spec.params.some((param) => param.kind === "item"), "the parts are not keyed by the group");
});

test("the map strokes at the named stroke picker-group, which replaces the chrome metric picker-group-stroke", () => {
  assert.equal(declaration.iconStrokes["picker-group"], ".6");
  assert.equal(Object.hasOwn(declaration.chrome, "picker-group-stroke"), false);
});

test("every workbench draws pickerGroup from the spec", () => {
  const inventory = JSON.parse(read(INVENTORY));
  const states = coverage(inventory, read);
  const state = (states.states ?? states).find((entry) => entry.name === "pickerGroup");
  for (const host of ["page", "mygo", "gpuikit"]) assert.equal(state.hosts[host], "spec", `pickerGroup in ${host}`);
});
