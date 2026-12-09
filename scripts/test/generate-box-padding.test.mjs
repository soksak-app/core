// A padding side is one length (F1987-33.04, docs/spec/host-parity.md#the-scale): a chrome metric of several lengths, as notice-foot-pad is
// "8px 14px", is a box of four sides, which mygo and gpuikit would read as one length for every side. A padding names one length for each
// side, so the reader refuses a box metric as a side.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { readSpec } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));

const sampleRow = (padding) => ({
  name: "sampleRow",
  family: "notice",
  summary: "a sample row",
  element: null,
  role: null,
  params: [{ name: "children", kind: "children" }],
  parts: { kind: "row", children: "children" },
  look: { align: "center", padding },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-row" } },
});

test("a padding side of a chrome metric of several lengths is refused, and one length is taken", () => {
  const declaration = { ...DECLARATION, chrome: { ...DECLARATION.chrome, "sample-box": "8px 14px", "sample-side": "8px" } };
  assert.throws(() => readSpec({ components: [sampleRow(["sample-box"])] }, declaration), /the padding side sample-box is a box of several lengths/);
  assert.ok(Array.isArray(readSpec({ components: [sampleRow(["sample-side", "u-3"])] }, declaration)));
});
