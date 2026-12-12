// The edge button of a hidden side that has a choice shows the button named by the side where the window sidebar would stand; its command is the
// side switch with the value true and the scope of the side (docs/spec/external-sidebars.md#sidebar-head-and-edge).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import exposureFile from "../exposure.json" with { type: "json" };

const dom = new JSDOM('<!doctype html><body><div id="edges"></div></body>', { url: "http://localhost/" });
globalThis.window = dom.window;
globalThis.document = dom.window.document;
const { installExposure } = await import("../exposure.js");
installExposure(exposureFile);
const { createSidebarEdges } = await import("../sidebar-edges.js");

// The applied value of a side and the scope it comes from, as the settings module reports them for the common scope.
const appliedPatch = (side, value) => ({ patch: { [side]: value }, scope: "common" });

test("each side's edge button is named by the side and changes the side to shown with its scope", () => {
  const edges = createSidebarEdges(document.getElementById("edges"), { appliedPatch, links: () => [], value: () => false });
  edges.draw(false);
  const labels = [...document.querySelectorAll(".sidebar-edge")].map((edge) => [edge.dataset.side, edge.querySelector("button").textContent]);
  assert.deepEqual(labels, [["left", "왼쪽"], ["right", "오른쪽"], ["top", "위"], ["bottom", "아래"]]);
  const button = document.querySelector('.sidebar-edge[data-side="top"] button');
  assert.equal(button.dataset.expose, "core.sidebar.edge");
  assert.equal(button.dataset.command, "core.settings.change");
});

test("an edge shows only for a hidden side that has a choice, and never on the project home or in the settings tab", () => {
  const links = [{ place: "left", plugin: null, set: "fixture-set" }, { place: "window-top", plugin: "fixture", set: "fixture-set" }];
  const visible = { left: false, right: false, top: false, bottom: false };
  const edges = createSidebarEdges(document.getElementById("edges"), { appliedPatch, links: () => links, value: (side) => visible[side] });
  // An edge that does not apply is hidden by its hidden attribute, which the generated rule .sidebar-edge[hidden] keeps over the flex
  // box of the edge; the page writes no display of its own (F2174-1).
  const shown = () => {
    const all = [...document.querySelectorAll(".sidebar-edge")];
    assert.deepEqual(all.map((edge) => edge.style.display), all.map(() => ""), "the page writes the display of an edge");
    return all.filter((edge) => !edge.hidden).map((edge) => edge.dataset.side);
  };
  edges.draw(false);
  assert.deepEqual(shown(), ["left", "top"], "a hidden side with a general or a plugin choice shows its edge");
  visible.left = true;
  edges.draw(false);
  assert.deepEqual(shown(), ["top"], "a shown side has no edge");
  edges.draw(true);
  assert.deepEqual(shown(), [], "no edge while the project home or the settings tab is in front");
});

test("the generated edge keeps its hidden attribute over its flex box", () => {
  const css = readFileSync(new URL("../app.css", import.meta.url), "utf8");
  assert.ok(css.includes(".sidebar-edge[hidden]{display:none}"), "app.css has no generated rule .sidebar-edge[hidden]");
});
