// Parts of the card family that the components spec writes in every host (F1987-8.21 and on, docs/spec/host-parity.md#components-from-one-spec):
// each part names its component, every workbench draws it only inside the generated block of that component, and the hand code is gone.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { fileURLToPath } from "node:url";

const read = (path) => readFileSync(fileURLToPath(new URL(`../../${path}`, import.meta.url)), "utf8");
const inventory = JSON.parse(read("docs/spec/component-inventory.json"));
const card = JSON.parse(read("docs/spec/components/card.json"));

/** The component name of the card spec and the coverage state of its part in the three workbenches. */
async function generatedPart(name) {
  const { repositoryCoverage } = await import("../component-coverage.mjs");
  const component = card.components.find((item) => item.name === name);
  assert.ok(component, `the card spec declares ${name}`);
  assert.equal(inventory.parts.find((item) => item.name === name)?.spec, name, `the part ${name} names its component`);
  const state = repositoryCoverage().find((item) => item.name === name);
  return { component, hosts: { page: state.hosts.page, mygo: state.hosts.mygo, gpuikit: state.hosts.gpuikit } };
}

test("the frame of the group split buttons is the generated cardToolPair in the three workbenches", async () => {
  const { component, hosts } = await generatedPart("cardToolPair");
  // One rounded frame of card-group-frame-radius in edge holds the two buttons card-acts-gap apart inside card-group-frame-pad; it is a
  // group of the element tree named by the names of its two buttons (docs/spec/groups.md#headers).
  assert.equal(component.role, "group");
  assert.equal(component.parts.label, "label");
  assert.deepEqual(hosts, { page: "spec", mygo: "spec", gpuikit: "spec" });
  assert.match(read("packages/workbench/card-tools.js"), /cardToolPairElement\(toolbar\.ownerDocument\.createElement\("span"\)/);
  assert.match(read("packages/workbench-mygo/src/cards.go"), /s\.cardToolPair\(c, names\["group-x"\]\+", "\+names\["group-y"\]/);
  assert.match(read("packages/workbench-gpuikit/src/components_cards.rs"), /CardToolPair::new\(pair_label\(\)/);
  assert.doesNotMatch(read("packages/workbench/components-bars.js"), /cardFramePairElement/);
});

test("the row of the overlay toggles of a card head is the generated cardOverlayRow in the three workbenches", async () => {
  const { component, hosts } = await generatedPart("cardOverlayRow");
  // The toggles stand card-acts-gap apart in a row that keeps its width, between the tab strip and the tools
  // (docs/spec/plugins.md#tab-overlays); the row takes the free room of the head before it, so no hand rule places it.
  assert.deepEqual(component.look, { align: "center", gap: "card-acts-gap", fixed: true, end: true });
  assert.doesNotMatch(read("packages/workbench/app.css"), /\.chrome > \.chrome__overlays\{margin-left:auto\}/);
  assert.match(read("packages/workbench/app.css"), /\.chrome__overlays\{[^}]*margin-left:auto/);
  assert.match(read("packages/workbench-mygo/src/components_cards.go"), /\.Margin\(0, 0, 0, ui\.Auto\)\.AlignItems/);
  assert.deepEqual(hosts, { page: "spec", mygo: "spec", gpuikit: "spec" });
  assert.match(read("packages/workbench/components-card.js"), /cardOverlayRowElement\(document\.createElement\("div"\)\)/);
  assert.match(read("packages/workbench-mygo/src/tab_overlays.go"), /s\.cardOverlayRow\(c, func\(\) \{/);
  assert.match(read("packages/workbench-gpuikit/src/components_cards.rs"), /CardOverlayRow::new\(head_dot_look\(look\)\)\.children\(toggles\)/);
  assert.doesNotMatch(read("packages/workbench-mygo/src/components_cards.go"), /func \(s \*Shell\) overlayToggleRow/);
});
