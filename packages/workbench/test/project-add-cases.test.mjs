// The shared cases of a folder that the project home adds as a project (docs/spec/cases/project-add.json,
// docs/spec/projects.md#project-folder): the layout of its first space from the workspace grid of the environment, and its color.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import { pageMarkup } from "./support/page-markup.mjs";

const cases = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/project-add.json", import.meta.url), "utf8"));

// The page of the window is drawn in this document, which the plane reads at its import (plane.js).
const dom = new JSDOM(pageMarkup(), { url: "http://localhost/" });
dom.window.matchMedia = (query) => ({ media: query, matches: true, addEventListener: () => {}, removeEventListener: () => {} });
globalThis.window = dom.window;
globalThis.document = dom.window.document;
globalThis.location = dom.window.location;
globalThis.getComputedStyle = dom.window.getComputedStyle.bind(dom.window);
globalThis.CSS = dom.window.CSS;

const { installEnvironment } = await import("../environment.js");
const { begin } = await import("../projects.js");
const { fresh } = await import("../plane.js");
const { openColor, projectColor } = await import("../home.js");

const ISSUED_TAB = /^tab-[a-z2-7]{6}$/;

/** It replaces each issued tab id of layout by tab-<n>, n counting the tabs in the order of the tree from 1. */
function numbered(layout) {
  const ids = [];
  const walk = (node) => {
    if (node.kids) node.kids.forEach((kid) => walk(kid.node));
    for (const tab of node.data?.tabs ?? []) ids.push(tab.id);
  };
  walk(layout.state.root);
  let text = JSON.stringify(layout);
  ids.forEach((id, index) => {
    assert.match(id, ISSUED_TAB);
    text = text.replaceAll(JSON.stringify(id), JSON.stringify(`tab-${index + 1}`));
  });
  assert.equal(new Set(ids).size, ids.length, `the tab ids ${ids} repeat`);
  return JSON.parse(text);
}

// contract: project.add.layout-and-color
test("each shared project add case gives the layout of the first space and the color", () => {
  assert.deepEqual(installEnvironment({ runtime: "runtime", ...cases.environment, sidebars: { sets: [], links: [] } }, { plugins: [] }), []);
  begin({ common: {}, open: [], projects: [] });
  assert.deepEqual(numbered(fresh()), cases.layout);
  for (const item of cases.colors) assert.equal(projectColor(item.used), item.color, item.name);
});

// contract: project.open.color
test("each shared open color case gives the color of core.project.open or its refusal", () => {
  for (const item of cases.openColors) {
    const params = item.color === null ? { root: "/work/opened" } : { root: "/work/opened", color: item.color };
    if (item.error === null) assert.equal(openColor(params), item.opened, item.name);
    else assert.throws(() => openColor(params), { message: item.error }, item.name);
  }
});
