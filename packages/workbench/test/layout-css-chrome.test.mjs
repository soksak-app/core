// The tools that read the cases of the layout engine in Chrome (packages/layout/css/README.md, F2183): the form of each case, the rects
// that Chrome gives for trees whose rects CSS states in words, and the stored cases against the Chrome that is installed. This test spawns
// Chrome.
import assert from "node:assert/strict";
import test from "node:test";
import { caseFiles, casesText, readCases } from "../../layout/css/cases.mjs";
import { chromeVersion, measure, measureFine } from "../../layout/css/chrome.mjs";
import { caseValue, styleFindings } from "../../layout/css/style.mjs";

const BOX = { display: "flex", "box-sizing": "border-box", position: "relative" };
const node = (id, style = {}, ...children) => ({ id, style: { ...BOX, ...style }, ...(children.length > 0 ? { children } : {}) });
const flat = (tree) => [tree, ...(tree.children ?? []).flatMap(flat)];

test("Chrome lays a leaf out by its width, its height and its longest word", async () => {
  const [row, narrow, hidden, refused, twice] = await measure([
    { name: "a text gives way, a box does not", seat: { w: 100, h: 50 }, tree: node("r", { width: "100%", height: "100%" }, node("text"), node("box", { "flex-shrink": 0 })),
      measure: { text: [90, 16, 20], box: [40, 16] } },
    { name: "a text stops at its longest word", seat: { w: 10, h: null }, tree: node("r", { width: "100%" }, node("text")), measure: { text: [90, 16, 20] } },
    { name: "a node of display none has no box", seat: { w: 10, h: 10 }, tree: node("r", { display: "none" }, node("under")) },
    { name: "a value that is no CSS", seat: { w: 10, h: 10 }, tree: node("r", { width: "wide" }) },
    { name: "an id twice", seat: { w: 10, h: 10 }, tree: node("r", {}, node("r")) },
  ]);
  assert.deepEqual(row.rects, { r: { x: 0, y: 0, w: 100, h: 50 }, text: { x: 0, y: 0, w: 60, h: 50 }, box: { x: 60, y: 0, w: 40, h: 50 } });
  assert.deepEqual(narrow.rects, { r: { x: 0, y: 0, w: 10, h: 16 }, text: { x: 0, y: 0, w: 20, h: 16 } });
  assert.deepEqual(hidden.rects, { r: null, under: null });
  assert.equal(refused.error, "Chrome takes no width: wide");
  assert.equal(twice.error, "the id r stands twice");
});

test("a fine measure has no grid of 1/64 px", async () => {
  const cases = [{ name: "thirds", seat: { w: 100, h: 10 }, tree: node("r", { width: "100%", height: "100%" }, ...["a", "b", "c"].map((id) => node(id, { "flex-grow": 1 }))) }];
  const [[coarse], [fine]] = [await measure(cases), await measureFine(cases)];
  assert.equal(coarse.rects.a.w, 33.328125);
  assert.ok(Math.abs(fine.rects.a.w - 100 / 3) <= 1 / 4096, String(fine.rects.a.w));
});

test("a case takes only the values of its properties", () => {
  assert.equal(caseValue("width", "12.5px"), 12.5);
  assert.equal(caseValue("width", "50%"), "50%");
  assert.equal(caseValue("flex-grow", "2"), 2);
  assert.equal(caseValue("aspect-ratio", "3 / 2"), 1.5);
  for (const [property, text] of [["width", "12"], ["flex-grow", "2px"], ["width", "max-content"], ["padding-top", "auto"], ["padding", "1px"], ["float", "left"]]) assert.equal(caseValue(property, text), undefined, `${property}: ${text}`);
  assert.deepEqual(styleFindings({ id: "a", style: { display: "flex", width: "12px" } }), ["a: no box-sizing", "a: no position", 'a: width "12px" is no value of a case']);
});

for (const name of caseFiles()) {
  test(`${name}: each case has the form of a case`, () => {
    const file = readCases(name);
    const names = new Set();
    const findings = [];
    for (const each of file.cases) {
      if (names.has(each.name)) findings.push(`${each.name}: the name stands twice`);
      names.add(each.name);
      const nodes = flat(each.tree);
      const ids = nodes.map(({ id }) => id);
      findings.push(...nodes.flatMap(styleFindings).map((finding) => `${each.name}: ${finding}`));
      for (const key of nodes.flatMap(Object.keys)) if (!["id", "style", "children"].includes(key)) findings.push(`${each.name}: a node has the field ${key}`);
      for (const id of Object.keys(each.measure)) if (nodes.find((held) => held.id === id)?.children !== undefined || !ids.includes(id)) findings.push(`${each.name}: the measure ${id} is of no leaf`);
      if (JSON.stringify(Object.keys(each.rects).sort()) !== JSON.stringify([...ids].sort())) findings.push(`${each.name}: the rects are not those of its nodes`);
    }
    assert.deepEqual(findings, []);
    assert.ok(file.cases.length > 0);
  });

  test(`${name}: Chrome gives the stored rects`, async () => {
    const file = readCases(name);
    const answers = await measureFine(file.cases);
    const changed = file.cases.filter((each, index) => JSON.stringify(answers[index].rects) !== JSON.stringify(each.rects)).map((each) => each.name);
    assert.deepEqual(changed, [], `measured by ${await chromeVersion()}, stored by ${file.chrome}`);
  });
}

test("a file of cases holds one case on a line", () => {
  const text = casesText({ summary: "s", cases: [{ name: "a" }, { name: "b" }] });
  assert.deepEqual(JSON.parse(text), { summary: "s", cases: [{ name: "a" }, { name: "b" }] });
  assert.equal(text.split("\n").filter((line) => line.includes('"name"')).length, 2);
});
