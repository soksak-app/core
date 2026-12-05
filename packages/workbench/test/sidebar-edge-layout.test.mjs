// The edge button of a hidden side is the design .edge (docs/design/settings-projects-plugins.html, lines 1311 and the .edge.l, .edge.r, .edge.t and .edge.b
// rules): a 22 point strip 2 points from its side, 30% from both ends, whose left and right labels stack vertically (vertical-rl).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const css = readFileSync(new URL("../home.css", import.meta.url), "utf8");

/** The declarations of the first rule whose selector is selector exactly, or the empty text when no rule has it. */
function rule(selector) {
  const escaped = selector.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const match = css.match(new RegExp(`(?:^|\\})\\s*${escaped}\\s*\\{([^}]*)\\}`, "m"));
  return match ? match[1] : "";
}

test("the left and right edge are a strip of the edge width, 2 points from the side, 30% from the top and the bottom", () => {
  for (const side of ["left", "right"]) {
    const body = rule(`.sidebar-edge[data-side=${side}]`);
    assert.ok(body.includes("width:var(--sidebar-edge-w)"), `${side} edge width: ${body}`);
    assert.ok(body.includes("top:var(--sidebar-edge-offset)") && body.includes("bottom:var(--sidebar-edge-offset)"), `${side} edge offsets: ${body}`);
    assert.ok(body.includes(`${side}:var(--sidebar-edge-inset)`), `${side} edge inset: ${body}`);
  }
});

test("the top and bottom edge are a strip of the edge width, 2 points from the side, 30% from the left and the right", () => {
  for (const side of ["top", "bottom"]) {
    const body = rule(`.sidebar-edge[data-side=${side}]`);
    assert.ok(body.includes("height:var(--sidebar-edge-w)"), `${side} edge height: ${body}`);
    assert.ok(body.includes("left:var(--sidebar-edge-offset)") && body.includes("right:var(--sidebar-edge-offset)"), `${side} edge offsets: ${body}`);
    assert.ok(body.includes(`${side}:var(--sidebar-edge-inset)`), `${side} edge inset: ${body}`);
  }
});

test("the label of a left or right edge stacks vertically and the others read across", () => {
  for (const side of ["left", "right"]) {
    assert.ok(rule(`.sidebar-edge[data-side=${side}] .sidebar-edge__button`).includes("writing-mode:vertical-rl"), `${side} label writing mode`);
  }
});

test("the edge label is fg3 at rest, and fg with the focus border and the accent-soft background when hovered", () => {
  assert.ok(rule(".sidebar-edge__button").includes("color:var(--fg3)"), "rest colour");
  const hover = rule(".sidebar-edge__button:hover");
  assert.ok(hover.includes("color:var(--fg)") && hover.includes("border-color:var(--focus)") && hover.includes("background:var(--acc-soft)"), `hover: ${hover}`);
});

test("the edge button shows while the content area of the stage is hovered, with the card background and the line2 border", () => {
  const shown = rule(".stage:hover .sidebar-edge__button");
  assert.ok(shown.includes("opacity:var(--opaque)") && shown.includes("border-color:var(--line2)") && shown.includes("background:var(--card)"), `area hover: ${shown}`);
});
