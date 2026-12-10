// An inline script of a page has no importer, so no test runs it, and a name that it does not declare fails only when the
// page opens. This reads every script of the pages and every shipped module with a parser and resolves each name in its scope.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import { backgroundScript } from "../chrome-metrics.js";
import { pageNames, unresolvedNames } from "../../../scripts/check-module-names.mjs";

const url = (file) => new URL(`../${file}`, import.meta.url);
const text = (file) => readFileSync(url(file), "utf8");
test("the check finds a name that no scope declares, as a page finds it when it opens", () => {
  const names = (source) => unresolvedNames(source, new Set(["document"]));
  assert.deepEqual(names("function draw() { keep(into, []); } function keep() {}"), ["into"]);
  assert.deepEqual(names("export function draw() { return () => { if (true) { missing(); } }; }"), ["missing"]);
  assert.deepEqual(names("const value = { key: 1, shorthand };"), ["shorthand"]);
  assert.deepEqual(names("const { a = fallback } = document;"), ["fallback"]);
  assert.deepEqual(names("undeclared = 1;"), ["undeclared"]);
  assert.deepEqual(names("{ const inner = 1; } inner;"), ["inner"]);
  assert.deepEqual(names("class A extends Base { field = absent; }"), ["Base", "absent"]);
});

test("the check finds a let, const or class that its scope reads before the declaration", () => {
  const names = (source) => unresolvedNames(source, new Set());
  assert.deepEqual(names("late; const late = 1;"), ["late before its declaration"]);
  assert.deepEqual(names("new Later(); class Later {}"), ["Later before its declaration"]);
  assert.deepEqual(names("const read = () => late; const late = 1;"), []);
});

test("the check takes every declaration and every name that is no read", () => {
  const sources = [
    'import one, { two as three } from "./module.js"; import * as four from "./other.js"; one(three, four);',
    "early(); function early() { return arguments; }",
    "function f({ a, b: [c] }, ...rest) { return [a, c, rest]; } f();",
    "const f = function named() { return named; }; f();",
    "if (true) { var lifted = 1; } lifted;",
    "for (const item of []) item; for (let i = 0; i < 1; i++) i; for (const key in {}) key;",
    "try { throw 1; } catch ({ message }) { message; }",
    "switch (1) { case 1: const a = 1; a; }",
    "const value = typeof absent; value;",
    "const object = { key: 1, method() {} }; object.key; object.other; outer: for (;;) { break outer; }",
    "class C { static s = C; field = 1; method() { return C; } } new C();",
    "export const a = 1; export { a as b };",
  ];
  for (const source of sources) assert.deepEqual(unresolvedNames(source, new Set()), [], source);
});

for (const page of ["index.html", "overlay.html"]) {
  test(`every inline script of ${page} declares the names that it reads`, () => {
    const { document } = new JSDOM(text(page)).window;
    const scripts = [...document.querySelectorAll("script:not([src]):not([type=importmap])")];
    assert.ok(scripts.length > 0, `${page} has no inline script`);
    for (const script of scripts) assert.deepEqual(unresolvedNames(script.textContent, pageNames), [], page);
  });
}

test("every shipped module declares the names that it reads", () => {
  const modules = JSON.parse(text("package.json")).files.filter((name) => name.endsWith(".js"));
  assert.ok(modules.includes("bar-tabs.js"));
  // background.js is shipped as backgroundScript stages it, with the chrome metric SCRIM_BLUR declared before it (chrome-metrics.js).
  const shipped = (file) => (file === "background.js" ? backgroundScript(text(file)) : text(file));
  const failures = Object.fromEntries(modules.map((file) => [file, unresolvedNames(shipped(file), pageNames)]).filter(([, names]) => names.length));
  assert.deepEqual(failures, {});
});
