// The record of the elements of the recorded page cases (F1987-27.93). A page-wire case holds no element: the page draws while a test
// plays the case in jsdom. scripts/page-dom.mjs runs those tests under a capture that reads every element the page could draw: the
// classes it carries and the selectors of the stylesheets it matches in the rest state, in the engaged state and for a pseudo element.
// A change below an element reaches it through a descendant selector, and a class counts from the creation of its element.
import assert from "node:assert/strict";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { elementKey, capturePageDom, indexSelectors, matchesOf, pageCaseTests, selectorTable } from "../page-dom.mjs";

const SELECTORS = [".act:hover", ".holder .act", ".gone", ".holder::after", "[data-on=true]", ".holder.on .act", ".x.y", ":root:not(:hover)"];
// A page in a document: a holder with a button the pointer can engage and an element that leaves at once, then a class on the holder
// and on an element that came later, which a descendant selector and the selectors of the two classes read.
const PAGE = [
  'import { JSDOM } from "jsdom";',
  'const dom = new JSDOM(\'<!doctype html><html><head></head><body><div class="holder"><button class="act" data-on="true">x</button><i class="gone"></i></div></body></html>\');',
  'const document = dom.window.document;',
  'document.querySelector(".gone").remove();',
  'const late = document.createElement("i"); late.className = "x"; document.body.append(late);',
  'late.className = "x y";',
  'document.querySelector(".holder").classList.add("on");',
  'document.querySelector(".act").setAttribute("style", "left: 4px; --own: 1");',
].join("\n");

/** Runs the capture on a test file of the given source and removes the folder; {record, folder}. */
async function capture(source, selectors = SELECTORS) {
  const folder = mkdtempSync(join(tmpdir(), "soksak-page-dom-"));
  try {
    const file = join(folder, "fixture.test.mjs");
    writeFileSync(file, source);
    const record = await capturePageDom({ selectors, tests: [file], concurrency: 1, out: join(folder, "run") });
    const table = selectorTable(selectors);
    return { ...record, folder, lines: record.contexts.map(([key, sets]) => `${key} => ${JSON.stringify(Object.fromEntries(Object.entries(sets).map(([state, ids]) => [state, ids.map((id) => table[id].text).sort()])))}`).sort() };
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}

test("the record holds each class an element carries and the selectors each element matches in each state", async () => {
  const { classes, lines, documents, failed, unsupported } = await capture(PAGE);
  assert.deepEqual(failed, []);
  assert.equal(documents, 1);
  assert.deepEqual(unsupported, []);
  assert.deepEqual(classes, ["act", "gone", "holder", "on", "x", "y"]);
  assert.deepEqual(lines, [
    'button.act[data-on="true"]{--own,left} < div.holder.on < body < html => {"on":[".act:hover"],"rest":[".holder .act",".holder.on .act","[data-on=true]"]}',
    'div.holder.on < body < html => {"rest after":[".holder::after"]}',
    "html => {\"rest\":[\":root:not(:hover)\"]}",
    "i.x.y < body < html => {\"rest\":[\".x.y\"]}",
  ]);
});

test("a test that fails under the capture is named with the code of its process", async () => {
  const { failed, contexts } = await capture(['import test from "node:test";', 'test("fails", () => { throw new Error("the fixture fails"); });'].join("\n"));
  assert.equal(failed.length, 1);
  assert.equal(failed[0].code, 1);
  assert.match(failed[0].tail, /the fixture fails/);
  assert.deepEqual(contexts, []);
});

test("the tests that play a recorded page case are the test files of the workbench that select one", () => {
  const tests = pageCaseTests();
  assert.ok(tests.includes("packages/workbench/test/home-folder-asks.test.mjs"), tests.slice(0, 5).join("\n"));
  assert.ok(tests.length > 150, String(tests.length));
  assert.ok(tests.every((file) => file.endsWith(".test.mjs") && !file.includes("/runtime/") && !file.includes("/support/")));
});

test("the name of an element keeps the values a selector reads and the names of the rest", () => {
  const { JSDOM } = createRequire(join(import.meta.dirname, "../../packages/workbench/package.json"))("jsdom");
  const document = new JSDOM('<!doctype html><html><body data-screen="home"><div class="b a" id="root" title="t" style="left:1px; --own:0"><span class="c"></span></div></body></html>').window.document;
  // The id names the element for a test only: two elements the page draws alike have one name.
  assert.equal(elementKey(document.querySelector(".c")), 'span.c < div.a.b[title="t"]{--own,left} < body[data-screen="home"] < html');
  const selectors = [".a", ".a .c", ".c:hover", ".a::after", "[data-screen=home] > *", "span"];
  const table = selectorTable(selectors);
  const read = (element) => Object.fromEntries(Object.entries(matchesOf(element, table, indexSelectors(table))).map(([state, ids]) => [state, ids.map((id) => table[id].text).sort()]));
  // A selector that names no state matches the same in the engaged state; one of a pseudo element matches its originating element.
  assert.deepEqual(read(document.querySelector(".c")), { rest: [".a .c", "span"], on: [".a .c", ".c:hover", "span"] });
  assert.deepEqual(read(document.querySelector(".a")), {
    rest: [".a", "[data-screen=home] > *"], on: [".a", "[data-screen=home] > *"], "rest after": [".a::after"], "on after": [".a::after"],
  });
});
