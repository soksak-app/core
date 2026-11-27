// Checks that every visible object of every workbench screen is drawn through a component of the component set (F1290,
// AGENTS.md: every visible object of every screen is an instance of a component; a page declares and composes components).
//
// Web: the component modules are packages/workbench/components.js, settings-controls.js and settings-components.js. Every other
// workbench module that creates an element outside them (element, createElement, innerHTML, insertAdjacentHTML) is a finding.
// Mygo: the component set is every function of packages/workbench-mygo/src/components*.go and the draw functions named in
// MYGO_COMPONENTS. Every other mygo draw source that calls a ui drawing primitive outside them is a finding. b.group and s.sideRows
// lay out a section and a side list by hand, so each call is a finding too.
//
// Every finding names its file and line. A finding is not an exemption: the check fails until the site is drawn by a component.
//
//   node scripts/check-components.mjs
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = new URL("../", import.meta.url).pathname;
const WEB_DIR = "packages/workbench";
// The web component modules of the set (F1290).
export const WEB_COMPONENT_MODULES = Object.freeze(["components.js", "settings-controls.js", "settings-components.js"]);
const MYGO_DIR = "packages/workbench-mygo/src";

// The mygo component files of the set: every function they define is a component (F1290).
export const MYGO_COMPONENT_FILE = /^components.*\.go$/;

// The draw functions of mygo that are components of the set (each one draws a control, a label, or a row of a page).
export const MYGO_COMPONENTS = Object.freeze([
  "drawControl", "drawLabelArea", "drawSettingsRow", "drawSwatch", "drawSwitch", "drawSelect", "drawSlider", "drawSegment",
  "drawStepper", "drawStepButton", "drawTextControl", "drawSearchControl", "drawSetupRow", "drawAccountRow", "drawButton",
]);

const WEB_PRIMITIVE = /\belement\(|\bcreateElement\(|\.innerHTML\s*=|\.insertAdjacentHTML\(/;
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

/**
 * The web findings of one settings module: each line that creates an element, with the top-level declaration that holds it.
 * A module that is the component module of the set yields none.
 */
export function auditWebModule(file, text) {
  const findings = [];
  let where = "<module>";
  text.split("\n").forEach((line, index) => {
    if (/^\S/.test(line)) where = declarationName(line) ?? where;
    if (isComment(line) || !WEB_PRIMITIVE.test(line)) return;
    findings.push({ file, line: index + 1, where, what: `creates an element in ${where} outside a component of the component set` });
  });
  return findings;
}

/** The mygo findings of one settings source file: ui drawing primitives outside the components, and the hand-drawn layouts. */
export function auditMygoFile(file, text) {
  const findings = [];
  let where = "<file>";
  text.split("\n").forEach((line, index) => {
    if (/^\S/.test(line)) where = declarationName(line) ?? where;
    if (isComment(line)) return;
    const primitive = MYGO_PRIMITIVE.exec(line);
    if (primitive && !MYGO_COMPONENTS.includes(where)) {
      findings.push({ file, line: index + 1, where, what: `${primitive[0]} draws an element in ${where} outside a component of the component set` });
    }
    for (const { pattern, what } of HAND_DRAWN) {
      if (pattern.test(line)) findings.push({ file, line: index + 1, where, what });
    }
  });
  return findings;
}

/** Each name of MYGO_COMPONENTS that no mygo draw source defines: a stale entry would exempt nothing and fail the check. */
export function missingComponents(sources) {
  return MYGO_COMPONENTS.filter((name) => !sources.some((text) => new RegExp(`^func\\s+(?:\\([^)]*\\)\\s*)?${name}\\(`, "m").test(text)));
}

/** The web workbench modules that the check reads: every .js of the workbench except the component modules. */
export function webModules(names) {
  return names.filter((name) => name.endsWith(".js") && !WEB_COMPONENT_MODULES.includes(name));
}

/** The mygo draw sources that the check reads: every .go of the mygo workbench except the test files and the component files. */
export function mygoSources(names) {
  return names.filter((name) => name.endsWith(".go") && !name.endsWith("_test.go") && !MYGO_COMPONENT_FILE.test(name));
}

/** Runs the check over the repository and returns its findings and the mygo component names that no source defines. */
export function auditRepository(root = ROOT) {
  const webNames = readdirSync(join(root, WEB_DIR));
  const absentModules = WEB_COMPONENT_MODULES.filter((name) => !webNames.includes(name));
  const webFiles = webModules(webNames);
  const webFindings = webFiles.flatMap((name) => auditWebModule(`${WEB_DIR}/${name}`, readFileSync(join(root, WEB_DIR, name), "utf8")));
  const mygoNames = readdirSync(join(root, MYGO_DIR));
  const mygoFiles = mygoSources(mygoNames);
  const mygoFindings = mygoFiles.flatMap((name) => auditMygoFile(`${MYGO_DIR}/${name}`, readFileSync(join(root, MYGO_DIR, name), "utf8")));
  const componentTexts = mygoNames.filter((name) => name.endsWith(".go") && !name.endsWith("_test.go") && MYGO_COMPONENT_FILE.test(name))
    .map((name) => readFileSync(join(root, MYGO_DIR, name), "utf8"));
  const allMygoTexts = [...componentTexts, ...mygoFiles.map((name) => readFileSync(join(root, MYGO_DIR, name), "utf8"))];
  const missing = missingComponents(allMygoTexts);
  return { findings: [...webFindings, ...mygoFindings], missing, absentModules };
}

function main() {
  const { findings, missing, absentModules } = auditRepository();
  for (const name of absentModules) console.error(`${WEB_DIR}: component module ${name} is listed but absent`);
  for (const name of missing) console.error(`${MYGO_DIR}: component ${name} is not defined by any mygo draw source`);
  for (const { file, line, what } of findings) console.error(`${file}:${line}: ${what}`);
  if (findings.length > 0 || missing.length > 0 || absentModules.length > 0) {
    console.error(`Component checks failed: ${findings.length} finding(s), ${missing.length} missing component(s), ${absentModules.length} absent module(s).`);
    process.exitCode = 1;
    return;
  }
  console.log("Component checks passed.");
}

if (process.argv[1] === fileURLToPath(import.meta.url)) main();
