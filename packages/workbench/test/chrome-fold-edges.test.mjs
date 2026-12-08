// The fold of a chrome row takes its declared metrics from chromeEdges and its measured rects, and never from computed style, which gives
// "auto" and "normal" in a runtime without layout (docs/spec/groups.md#headers). The plane is read as a namespace, so a missing export fails
// the test body with its name.
import assert from "node:assert/strict";
import test from "node:test";
import { arrange } from "./support/group-page.mjs";
import { CHROME } from "../chrome-metrics.js";
import * as plane from "../plane.js";

const measured = { width: 300, toolsWidth: 70, keptWidths: [20, 20], tabWidths: [80, 60], tabMoreWidth: 28, overlaysWidth: 0 };

test("the fold edges follow the declared chrome metrics in a table", () => {
  const base = { button: "card-button", gap: "card-head-gap", pad: "card-head-pad", tabGap: "card-tabs-gap", dot: "card-head-dot" };
  // The lead is the accent dot, the head gap after it and the leading button, as cardHead draws them.
  const lead = (change) => { const m = { ...CHROME, ...change }; return parseFloat(m[base.dot]) + parseFloat(m[base.gap]) + parseFloat(m[base.button]); };
  // Each row changes one declared metric to 2x its declared value (or to 7px for the tab gap), and expects the edge it feeds.
  const rows = [
    { name: "the declared metrics", change: null },
    { name: "a wider button", change: { "card-button": "28px" }, edge: { lead: lead({ "card-button": "28px" }), moreWidth: 28 } },
    { name: "a wider head padding", change: { "card-head-pad": "9px" }, edge: { paddingLeft: 9, paddingRight: 9 } },
    { name: "a wider head gap", change: { "card-head-gap": "6px" }, edge: { gap: 6, lead: lead({ "card-head-gap": "6px" }), keptWidth: 40 + 2 * 6 } },
    { name: "a wider accent dot", change: { "card-head-dot": "9px" }, edge: { lead: lead({ "card-head-dot": "9px" }) } },
    { name: "a wider tab gap", change: { "card-tabs-gap": "7px" }, edge: { tabGap: 7 } },
  ];
  const declared = {
    lead: lead({}), moreWidth: parseFloat(CHROME[base.button]),
    paddingLeft: parseFloat(CHROME[base.pad]), paddingRight: parseFloat(CHROME[base.pad]),
    gap: parseFloat(CHROME[base.gap]), tabGap: parseFloat(CHROME[base.tabGap]),
    keptWidth: 40 + 2 * parseFloat(CHROME[base.gap]), width: 300, toolsWidth: 70, tabWidths: [80, 60], tabMoreWidth: 28,
  };
  const mismatches = [];
  for (const row of rows) {
    const edges = plane.chromeEdges({ ...CHROME, ...row.change }, measured);
    const want = { ...declared, ...row.edge };
    for (const key of Object.keys(want)) {
      if (JSON.stringify(edges[key]) !== JSON.stringify(want[key])) mismatches.push(`${row.name}: ${key} ${JSON.stringify(edges[key])}, want ${JSON.stringify(want[key])}`);
    }
  }
  assert.deepEqual(mismatches, []);
});

test("the fold takes the width of the overlay toggles of the shown tab beside the lead, so it can fold them into the menu", () => {
  // docs/spec/plugins.md#tab-overlays: the fold counts the toggles with the lead and folds them into ⋯ before the tab drops.
  const bare = plane.chromeEdges(CHROME, measured);
  const toggled = plane.chromeEdges(CHROME, { ...measured, overlaysWidth: 64 });
  assert.equal(toggled.lead, bare.lead);
  assert.equal(toggled.overlaysWidth, 64);
  assert.equal(bare.overlaysWidth, 0);
  assert.throws(() => plane.chromeEdges(CHROME, { ...measured, overlaysWidth: undefined }), /measured overlaysWidth is not a width/);
});

test("a declared metric that is not a length is refused by name", () => {
  assert.throws(() => plane.chromeEdges({ ...CHROME, "card-button": "auto" }, measured), /chrome metric card-button is not a length/);
});

test("the fold of the page in the test runtime takes finite edges", async () => {
  await arrange();
  const chrome = document.querySelector(".chrome");
  const strip = chrome.querySelector(".chrome__tabs");
  const edges = plane.chromeFitEdges(chrome, strip);
  const bad = Object.entries(edges).filter(([, value]) => typeof value === "number" ? !Number.isFinite(value) : Array.isArray(value)
    ? value.some((n) => !Number.isFinite(n)) : true).map(([key]) => key);
  assert.deepEqual(bad, [], `fold edges that are not finite numbers: ${bad.join(", ")}`);
});
