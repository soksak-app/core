// A size parameter takes a fill on an axis: the room that its holder leaves on that axis (docs/spec/host-parity.md#components-from-one-spec).
// An axis is a number of px, null for the content, or "fill". The page writes the fill as flex 1 1 0 with a zero minimum, mygo grows the
// element with Grow(1) on the axis, and gpuikit takes the fill as a flex grow, so the section of a tabs set takes the height that its
// strip leaves. The test reads the spec and runs the page, mygo and gpuikit writers only; it spawns nothing.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import * as generator from "../generate-components.mjs";
import { readSpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const SPEC = JSON.parse(readFileSync(join(REPOSITORY, "docs/spec/components/sidebar.json"), "utf8"));
// The look reveal of sidebarEdge names planeStage, which card.json holds, so the reads take both families as the generator does.
const FAMILIES = { components: [...SPEC.components, ...JSON.parse(readFileSync(join(REPOSITORY, "docs/spec/components/card.json"), "utf8")).components] };
const writerOf = (target, index = 0) => generator.TARGETS.filter((entry) => entry.target === target)[index].write;
const section = readSpec(FAMILIES, DECLARATION).find((component) => component.name === "sidebarSection");

test("the sidebar spec reads the size fill of a section body", () => {
  const body = readSpec(FAMILIES, DECLARATION).find((component) => component.name === "sidebarSectionBody");
  assert.ok(body, "sidebarSectionBody is in the spec");
  assert.ok(body.params.some((param) => param.kind === "size"), "the body takes a size");
});

test("the page writes the fill of an axis as flex 1 1 0 with a zero minimum", () => {
  const drawn = writerOf("page")(section);
  assert.ok(drawn.includes('=== "fill"'), "the page reads the fill of an axis");
  assert.ok(drawn.includes('flex = "1 1 0"'), "the page grows the fill");
  assert.ok(drawn.includes("minHeight = \"0\""), "the page keeps no minimum on the fill axis");
});

test("mygo sizes the row through sizeAxes, which grows the fill axis with Grow(1) and no minimum", () => {
  const drawn = writerOf("mygo")(section);
  assert.ok(drawn.includes("sizeAxes("), "mygo sizes the row by the size axes of the helper");
  const helper = readFileSync(join(REPOSITORY, "packages/workbench-mygo/src/size_axes.go"), "utf8");
  assert.ok(helper.includes("sizeFill"), "the helper names the fill of an axis");
  assert.ok(helper.includes(".Grow(1).Basis(0)"), "the helper grows the fill axis");
});

test("gpuikit takes the fill of an axis as a flex grow", () => {
  const drawn = writerOf("gpuikit")(section);
  assert.ok(drawn.includes("SpecLength::Fill"), "gpuikit names the fill of an axis");
  assert.ok(drawn.includes("flex_grow"), "gpuikit grows the fill axis");
});
