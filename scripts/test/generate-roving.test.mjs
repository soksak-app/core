// A tab list of roving keys (F1987-27): the arrows, Home and End move the focus among its tabs in every host, with one tablist in the
// accessibility tree: the keydown of the page, the focus group of mygo and the Tabs of gpui-base in gpuikit.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));

const sample = (behaviors, role = "tablist") => ({
  name: "sampleStrip",
  family: "sidebar",
  summary: "a sample strip of tabs",
  element: "name",
  role,
  params: [{ name: "name", kind: "element" }, { name: "children", kind: "children" }],
  parts: { kind: "row", children: [{ kind: "slot", children: "children" }] },
  look: { gap: "u-2" },
  states: [],
  behaviors,
  targets: { page: { class: "sample-strip" } },
});

const write = (target, component) => generator.TARGETS.filter((entry) => entry.target === target).map((entry) => entry.write(component)).join("\n");

test("a tab list of roving keys moves the focus with the arrows, Home and End in every host", () => {
  const [component] = generator.readSpec({ components: [sample(["roving"])] }, DECLARATION);
  const page = write("page", component);
  assert.match(page, /addEventListener\("keydown"/);
  assert.match(page, /Home: 0, End: live\.length - 1/);
  assert.match(write("mygo", component), /\.Role\(ui\.RoleTabList\)[^\n]*\.FocusGroup\(ui\.Horizontal\)/);
  const gpuikit = write("gpuikit", component);
  assert.match(gpuikit, /gpui_kit::base::Tabs::new\(id\)/);
  assert.doesNotMatch(gpuikit, /accessible\(div\(\)\.id\(id\), "tablist"/);
});

test("roving is refused outside a row of the role tablist", () => {
  assert.throws(() => generator.readSpec({ components: [sample(["roving"], "group")] }, DECLARATION), /roving needs a row of the role tablist/);
});
