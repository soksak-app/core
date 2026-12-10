// The edge of a hidden side is the generated sidebarEdge and sidebarEdgeButton (F1987-42.18, docs/spec/components/sidebar.json): the page
// places a left, right, top or bottom edge at the lengths of its side, a strip 22 points wide, 2 points from its side and 30% short at each
// end, and the generated rules of app.css show the button while the content area of the stage is hovered. The test reads the generated
// block of app.css and runs the page place function; it spawns nothing.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { sidebarEdgePlace } from "../components-sidebar.js";

const css = readFileSync(new URL("../app.css", import.meta.url), "utf8");
const chrome = readFileSync(new URL("../workbench.json", import.meta.url), "utf8");

/** The generated block of the component name in app.css, the text between its two marker lines. */
function block(name) {
  const begin = css.indexOf(`/* generated:begin ${name} `);
  const end = css.indexOf(`/* generated:end ${name} */`);
  assert.ok(begin >= 0 && end > begin, `the generated block ${name} is in app.css`);
  return css.slice(begin, end);
}

/** The declarations of the first rule whose selector is selector exactly, or the empty text when no rule has it. */
function rule(text, selector) {
  const escaped = selector.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const match = text.match(new RegExp(`(?:^|\\})\\s*${escaped}\\s*\\{([^}]*)\\}`, "m"));
  return match ? match[1] : "";
}

/** The place lengths that the page sets on an edge of side: the lengths that are not empty. */
function placed(side) {
  const el = { style: {} };
  sidebarEdgePlace(el, { side });
  return Object.fromEntries(Object.entries(el.style).filter(([, value]) => value !== ""));
}

test("the chrome of the edge is a 22 point strip, 2 points from its side and 30% short at each end", () => {
  assert.ok(chrome.includes('"sidebar-edge-w": "22px"') && chrome.includes('"sidebar-edge-inset": "2px"') && chrome.includes('"sidebar-edge-offset": "30%"'), "the chrome values");
});

test("the left and right edge are a strip of the edge width, 2 points from the side, 30% from the top and the bottom", () => {
  assert.deepEqual(placed("left"), { left: "var(--sidebar-edge-inset)", top: "var(--sidebar-edge-offset)", bottom: "var(--sidebar-edge-offset)", width: "var(--sidebar-edge-w)" });
  assert.deepEqual(placed("right"), { right: "var(--sidebar-edge-inset)", top: "var(--sidebar-edge-offset)", bottom: "var(--sidebar-edge-offset)", width: "var(--sidebar-edge-w)" });
});

test("the top and bottom edge are a strip of the edge width, 2 points from the side, 30% from the left and the right", () => {
  assert.deepEqual(placed("top"), { top: "var(--sidebar-edge-inset)", left: "var(--sidebar-edge-offset)", right: "var(--sidebar-edge-offset)", height: "var(--sidebar-edge-w)" });
  assert.deepEqual(placed("bottom"), { bottom: "var(--sidebar-edge-inset)", left: "var(--sidebar-edge-offset)", right: "var(--sidebar-edge-offset)", height: "var(--sidebar-edge-w)" });
});

test("the edge is absolute and shows at no opacity until the content area of the stage is hovered", () => {
  const edge = block("sidebarEdge");
  assert.ok(rule(edge, ".sidebar-edge").includes("position:absolute") && rule(edge, ".sidebar-edge").includes("opacity:0"), edge);
  assert.ok(rule(edge, ".stage:hover .sidebar-edge").includes("opacity:var(--opaque)"), edge);
});

test("the edge label is fg3 at rest, and fg with the accent-soft background when hovered", () => {
  const button = block("sidebarEdgeButton");
  assert.ok(rule(button, "button.sidebar-edge__button").includes("color:var(--fg3)"), "rest colour");
  const hover = rule(button, "button.sidebar-edge__button:hover");
  assert.ok(hover.includes("color:var(--fg)") && hover.includes("background:var(--acc-soft)"), `hover: ${hover}`);
  // The design takes the accent (--acc, the rail of the theme) for the border of the hovered edge (design line 79).
  assert.ok(hover.includes("border-color:var(--rail)"), `hover: ${hover}`);
});

test("the stage hover draws the dashed line2 border over the bg2 background of the edge", () => {
  const edge = block("sidebarEdge");
  assert.ok(edge.includes(".stage:hover .sidebar-edge{border:var(--bw) dashed var(--line2);background:var(--bg2)}"), edge);
});
