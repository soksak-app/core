// Checks that every visible object of every workbench screen is drawn through a component of the component set (F1290, AGENTS.md:
// every visible object of every screen is an instance of a component; a page declares and composes components).
//
// The component set is named by file patterns only (F1290-20), so a unit adds a component file without editing this check:
//   web: packages/workbench/components*.js, packages/workbench/settings-controls.js, packages/workbench/settings-components.js
//   mygo: packages/workbench-mygo/src/components*.go
// Every other web workbench module that creates an element (element, createElement, innerHTML, insertAdjacentHTML) is a finding.
// Every other mygo draw source that calls a ui drawing primitive is a finding. b.group and s.sideRows lay out a section and a side list
// by hand, so each call is a finding too. A file that is absent is not a finding.
//
// Every finding names its file and line. A finding is not an exemption: the check fails until the site is drawn by a component.
//
//   node scripts/check-components.mjs
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = new URL("../", import.meta.url).pathname;
const WEB_DIR = "packages/workbench";
const MYGO_DIR = "packages/workbench-mygo/src";

// The web component modules: every components*.js of the workbench, and the two settings component modules.
export const WEB_COMPONENT_FILE = /^components.*\.js$/;
export const WEB_COMPONENT_MODULES = Object.freeze(["settings-controls.js", "settings-components.js"]);
// The mygo component files: every function they define is a component.
export const MYGO_COMPONENT_FILE = /^components.*\.go$/;

// element( is a bare call of the element helper: a method named element on an object (such as core.element) draws nothing.
const WEB_PRIMITIVE = /(?<![.\w])element\(|\bcreateElement\(|\.innerHTML\s*=|\.insertAdjacentHTML\(/;
const MYGO_PRIMITIVE = /\bui\.(Text|Row|Box|Column|Grid|Icon|Scroll|TextInputBase|SwitchBase|SliderBase|SelectBase)\(/;
const HAND_DRAWN = Object.freeze([
  { pattern: /\bb\.group\(/, what: "b.group lays out a section by hand, not through the section component" },
  { pattern: /\bs\.sideRows\(/, what: "s.sideRows lays out a side list by hand, not through a component" },
]);

const isComment = (line) => /^\s*(\/\/|\/\*|\*)/.test(line);

/** The top-level declaration that a line at column 0 opens: a function, a constant, a class or a method of mygo. */
function declarationName(line) {
  const web = /^(?:export\s+)?(?:async\s+)?(?:function\*?\s+|const\s+|let\s+|class\s+)(\w+)/.exec(line);
  if (web) return web[1];
  const mygo = /^func\s+(?:\([^)]*\)\s*)?(\w+)/.exec(line);
  return mygo ? mygo[1] : null;
}

/** The web findings of one workbench module: each line that creates an element, with the top-level declaration that holds it. */
export function auditWebModule(file, text) {
  const findings = [];
  let where = "<module>";
  // A template element is never rendered, and its content is inert (HTML specification). The overlay copies only markup that
  // the page builds through its components, so a template draws no object of its own (F1290-27).
  const templates = new Set([...text.matchAll(/(\w+)\s*=\s*[\w.]*createElement\("template"\)/g)].map((match) => match[1]));
  text.split("\n").forEach((line, index) => {
    if (/^\S/.test(line)) where = declarationName(line) ?? where;
    if (isComment(line) || !WEB_PRIMITIVE.test(line)) return;
    if (line.includes('createElement("template")')) return;
    const assigned = /^\s*(\w+)\.innerHTML\s*=/.exec(line);
    if (assigned && templates.has(assigned[1])) return;
    findings.push({ file, line: index + 1, where, what: `creates an element in ${where} outside a component of the component set` });
  });
  return findings;
}

/** The mygo findings of one draw source: ui drawing primitives and the hand-drawn layouts. */
export function auditMygoFile(file, text) {
  const findings = [];
  let where = "<file>";
  text.split("\n").forEach((line, index) => {
    if (/^\S/.test(line)) where = declarationName(line) ?? where;
    if (isComment(line)) return;
    const primitive = MYGO_PRIMITIVE.exec(line);
    if (primitive) findings.push({ file, line: index + 1, where, what: `${primitive[0]} draws an element in ${where} outside a component of the component set` });
    for (const { pattern, what } of HAND_DRAWN) {
      if (pattern.test(line)) findings.push({ file, line: index + 1, where, what });
    }
  });
  return findings;
}

/** The web workbench modules that the check reads: every .js of the workbench except the component modules. */
export function webModules(names) {
  return names.filter((name) => name.endsWith(".js") && !WEB_COMPONENT_FILE.test(name) && !WEB_COMPONENT_MODULES.includes(name));
}

/** The mygo draw sources that the check reads: every .go of the mygo workbench except the test files and the component files. */
export function mygoSources(names) {
  return names.filter((name) => name.endsWith(".go") && !name.endsWith("_test.go") && !MYGO_COMPONENT_FILE.test(name));
}

/** Runs the check over the repository and returns its findings. */
export function auditRepository(root = ROOT) {
  const webFiles = webModules(readdirSync(join(root, WEB_DIR)));
  const webFindings = webFiles.flatMap((name) => auditWebModule(`${WEB_DIR}/${name}`, readFileSync(join(root, WEB_DIR, name), "utf8")));
  const mygoFiles = mygoSources(readdirSync(join(root, MYGO_DIR)));
  const mygoFindings = mygoFiles.flatMap((name) => auditMygoFile(`${MYGO_DIR}/${name}`, readFileSync(join(root, MYGO_DIR, name), "utf8")));
  return { findings: [...webFindings, ...mygoFindings] };
}

function main() {
  const { findings } = auditRepository();
  for (const { file, line, what } of findings) console.error(`${file}:${line}: ${what}`);
  if (findings.length > 0) {
    console.error(`Component checks failed: ${findings.length} finding(s).`);
    process.exitCode = 1;
    return;
  }
  console.log("Component checks passed.");
}

if (process.argv[1] === fileURLToPath(import.meta.url)) main();
