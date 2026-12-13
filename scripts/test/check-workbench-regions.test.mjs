// The inventory of the workbench regions (scripts/check-workbench-regions.mjs, F2190): what is a layout call in each language, which
// function and component holds it, and that the record refuses a new function, a higher count, a stale count and a component of no region.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { auditRegions, layoutCalls, lowered, readComponents, readLayout, RECORD, regionCounts } from "../check-workbench-regions.mjs";

const empty = () => ({ page: {}, mygo: {}, gpuikit: {} });
const layoutOf = (hand) => Object.fromEntries(Object.entries({ ...empty(), ...hand }).map(([host, sites]) => [host, { hand: sites, generated: {} }]));
const recordOf = (hand, components = ["homeRow"]) => ({ regions: [{ name: "home", summary: "", engine: false, components, hand: { ...empty(), ...hand } }] });

test("a layout call is counted in its function and a generated one in its component", () => {
  const go = "func (s *Shell) drawHome(c *ui.Context) {\n\tui.Column(c).Grow(1).FillWidth()\n}\n// generated:begin homeRow by x\nfunc (s *Shell) homeRow(c *ui.Context) {\n\tui.Row(c).Gap(2)\n}\n// generated:end homeRow\n";
  assert.deepEqual(layoutCalls("home.go", go), { hand: { drawHome: 3 }, generated: { homeRow: 2 } });
  const rust = "impl RenderOnce for Head {\n    fn render(self) {\n        div()\n            .flex()\n            .w(px(2.))\n    }\n}\nfn free() {\n    div().size_full()\n}\n";
  assert.deepEqual(layoutCalls("head.rs", rust), { hand: { "Head::render": 2, free: 1 }, generated: {} });
  assert.deepEqual(layoutCalls("a.js", "function place(el) {\n  el.style.left = \"0px\";\n}\n").hand, { place: 1 });
  assert.deepEqual(layoutCalls("a.css", ".a{display:flex;gap:2px}\n:root{--stage-pad:0px}\n").hand, { stylesheet: 2 });
});

test("a getter, a read, a comment and a screen order are no layout calls", () => {
  assert.deepEqual(layoutCalls("a.go", "func f() {\n\tw := grid.Width() // ui.Row(c)\n}\n").hand, {});
  assert.deepEqual(layoutCalls("a.rs", "fn f() {\n    card.size(axis);\n    bounds.top();\n    tree.grid();\n    draw.top(Some(surfaces), \"notices\");\n}\n").hand, {});
  assert.deepEqual(layoutCalls("a.js", "function f(el) {\n  return el.style.left === \"0px\"; // el.style.top = 1\n}\n").hand, {});
  assert.deepEqual(layoutCalls("a.html", "<script>const a = { grid: 1 };</script><style>a{color:red}</style>").hand, {});
});

test("the record refuses a new function, a higher count, a stale count and a component of no region", () => {
  const site = { mygo: { "home.go drawHome": 2 } };
  assert.deepEqual(auditRegions(recordOf(site), layoutOf(site), ["homeRow"]), []);
  assert.match(auditRegions(recordOf({}), layoutOf(site), ["homeRow"])[0], /drawHome lays out by hand \(2 calls\) and stands in no region/);
  assert.match(auditRegions(recordOf(site), layoutOf({ mygo: { "home.go drawHome": 3 } }), ["homeRow"])[0], /3 calls, above the recorded 2/);
  assert.match(auditRegions(recordOf(site), layoutOf({}), ["homeRow"])[0], /0 calls, below the recorded 2/);
  assert.match(auditRegions(recordOf({}), layoutOf({}), ["homeRow", "homePad"])[0], /homePad of .* stands in no region/);
  assert.match(auditRegions(recordOf({}), layoutOf({}), [])[0], /homeRow is not in/);
});

test("the record is lowered to the code and never raised", () => {
  const record = recordOf({ mygo: { "home.go drawHome": 2, "home.go gone": 1 } });
  const layout = layoutOf({ mygo: { "home.go drawHome": 5, "home.go fresh": 1 } });
  assert.deepEqual(lowered(record, layout).regions[0].hand.mygo, { "home.go drawHome": 2 });
});

test("the record holds every region of the repository", () => {
  const record = JSON.parse(readFileSync(new URL(`../../${RECORD}`, import.meta.url), "utf8"));
  const layout = readLayout();
  assert.deepEqual(auditRegions(record, layout, readComponents()), []);
  assert.equal(regionCounts(record, layout).length, record.regions.length);
});
