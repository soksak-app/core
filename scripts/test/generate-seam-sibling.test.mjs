// A holder rule of the sibling before a part in a context of the document (F1987-61.02, docs/spec/host-parity.md#components-from-one-spec):
// the after: true entry of a holder takes a context of the root or the body with its data flag, as the second card of the look preview
// stands one line over the first while the cards share one line, :root[data-seam="line"] .set-preview__card + .set-preview__card. The
// margin of that look takes the theme length bw-back, the border width back, which app.css derives at the root (F1987-61.04).
// The page writes the context before the sibling; mygo and gpuikit take the flag after<sibling>in<context><flag><value>, which the caller sets.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { readSpec, TARGETS } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const SETTINGS = JSON.parse(readFileSync(join(REPOSITORY, "docs/spec/components/settings.json"), "utf8"));
const write = (target, comment) => TARGETS.find((each) => each.target === target && each.comment === comment).write;

const BACK = "bw-back";
const SEAM = [{ holder: "sampleCard", after: true, context: "root", flag: "seam", value: "line", look: { margin: ["u-0", "u-0", "u-0", BACK] } }];
const card = (holders) => ({
  name: "sampleCard",
  family: "settings",
  summary: "a sample card",
  element: null,
  role: null,
  params: [{ name: "children", kind: "children" }],
  parts: { kind: "row", children: "children" },
  look: { direction: "column" },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-card" } },
  ...(holders === undefined ? {} : { holders }),
});
const read = (holders) => readSpec({ components: [card(holders)] }, DECLARATION)[0];

test("the reader takes a context on a sibling entry and refuses it on another holder entry", () => {
  assert.doesNotThrow(() => read(SEAM));
  // Without after the entry is a holder of the document context, which names no holder (generate-context-holder.test.mjs).
  const { after, ...noAfter } = SEAM[0];
  assert.equal(after, true);
  assert.throws(() => read([noAfter]), /a context names no holder/);
  assert.throws(() => read([{ ...SEAM[0], after: false }]), /after is not true/);
  assert.throws(() => read([{ ...SEAM[0], context: "html" }]), /the context html is not root or body/);
  assert.throws(() => read([{ ...SEAM[0], flag: undefined }]), /needs a data flag/);
  assert.throws(() => read([{ ...SEAM[0], look: { margin: [{ times: -1, of: "bw" }] } }]), /no step u- of the scale/);
});

test("the page writes the context before the shown sibling and the border width back", () => {
  const css = write("page", "css")(read(SEAM)).split("\n");
  assert.ok(css.includes(':root[data-seam="line"] .sample-card:not([hidden]) + .sample-card{margin:0 0 0 var(--bw-back)}'), css.join("\n"));
});

test("mygo takes the flag of the sibling in the context and draws the margin while it is set", () => {
  const go = write("mygo", "go")(read(SEAM));
  assert.match(go, /aftersamplecardinrootseamline bool/);
  assert.match(go, /if aftersamplecardinrootseamline \{\n\t\trow\.Margin\(0, 0, 0, s\.palette\.BwBack\(\)\)\n\t\}/);
});

test("gpuikit takes the flag of the sibling in the context and draws the start margin in when", () => {
  const rust = write("gpuikit", "rust")(read(SEAM));
  assert.ok(rust.includes("aftersamplecardinrootseamline: bool"), rust);
  // rustfmt breaks the closure of when into a block when the chain is long.
  assert.match(rust, /\.when\(self\.aftersamplecardinrootseamline, \|row\| \{?\s*row\.ml\(self\.look\.palette\.bw_back\(\)\)\s*\}?\)/);
});

test("settingsPreviewCard is the sample card of the look preview, one line over the card before it at the seam", () => {
  const preview = SETTINGS.components.find((each) => each.name === "settingsPreviewCard");
  assert.ok(preview !== undefined, "settings.json has no settingsPreviewCard");
  assert.equal(preview.targets.page.class, "set-preview__card");
  assert.equal(preview.look.radius, "card");
  assert.deepEqual(preview.holders, [{ holder: "settingsPreviewCard", after: true, context: "root", flag: "seam", value: "line", look: { margin: ["u-0", "u-0", "u-0", BACK] } }]);
});
