// Checks that every visible object of every workbench screen is drawn through a component of the component set (F1290, AGENTS.md:
// every visible object of every screen is an instance of a component; a page declares and composes components).
//
// The component set is named by file patterns only (F1290-20), so a unit adds a component file without editing this check:
//   web: packages/workbench/components*.js, packages/workbench/settings-controls.js, packages/workbench/settings-components.js
//   mygo: packages/workbench-mygo/src/components*.go
// Every other web workbench module that creates an element (element, createElement, innerHTML, insertAdjacentHTML) is a finding.
// Every other web workbench module writes an element style only as its allowance names (docs/spec/settings.md#style-writes).
// The body of packages/workbench/index.html holds scripts only; any other element of it is a finding.
// Every other mygo draw source that calls a ui drawing primitive or takes a Painter is a finding, so a page lays out its objects only
// through components.
// A file that is absent is not a finding.
//
// Every finding names its file and line. A finding is not an exemption: the check fails until the site is drawn by a component.
//
//   node scripts/check-components.mjs
import { readdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { parse } from "acorn";
import { parse as parseHtml } from "parse5";
import { urlPath } from "./url-path.mjs";

const ROOT = urlPath(new URL("../", import.meta.url));
const WEB_DIR = "packages/workbench";
const MYGO_DIR = "packages/workbench-mygo/src";

// The web component modules: every components*.js of the workbench, and the two settings component modules.
export const WEB_COMPONENT_FILE = /^components.*\.js$/;
export const WEB_COMPONENT_MODULES = Object.freeze(["settings-controls.js", "settings-components.js"]);
// The mygo component files: every function they define is a component.
export const MYGO_COMPONENT_FILE = /^components.*\.go$/;

// element( is a bare call of the element helper: a method named element on an object (such as core.element) draws nothing.
const WEB_PRIMITIVE = /(?<![.\w])element\(|\bcreateElement\(|\.innerHTML\s*=|\.insertAdjacentHTML\(/;
// The mygo ui primitives that draw visible content: a call outside a component file is a page draw. ScrollHorizontal and NativeView
// host visible content (a tab strip, a native view). ButtonBase and Spacer are left out on purpose: a button with no look and an
// empty space draw nothing visible, and Binder.Press and Binder.PressOn build the ButtonBase of an element that a component styles.
const MYGO_PRIMITIVE = /\bui\.(Text|Row|Box|Column|Grid|Icon|Scroll|ScrollHorizontal|NativeView|TextInputBase|SwitchBase|SliderBase|SelectBase)\(/;
// A function or a callback that takes a Painter paints a visible object on the canvas of an element, so a Painter parameter outside a
// component file is a page draw as a ui primitive is.
const MYGO_PAINTER = /\*ui\.Painter\b/;

// A style write draws a look, a size or a position. A module outside the component set writes only what its allowance names
// (docs/spec/settings.md#style-writes): the layout modules write the geometry of the stored tree, the theme modules copy the declared
// tokens to the document root, and two modules write an interaction state. An entry is a property name, a token name, a token
// prefix ending in *, or * for any token of a theme module. Every other write is a finding, so a look is drawn by a component.
const STYLE_ALLOWANCE = Object.freeze({
  "plane.js": { props: ["left", "top", "width", "height", "zIndex", "transform"], tokens: ["--plane*", "--p", "--section-height"] },
  "compositor.js": { props: ["left", "top", "width", "height", "zIndex", "transform"], tokens: ["clip-path"] },
  "dialog-seat.js": { props: ["top"], tokens: [] },
  "device-grid.js": { props: [], tokens: ["--plane*"] },
  "sidebar-sections.js": { props: [], tokens: ["--section-height"] },
  "settings.js": { props: ["colorScheme"], tokens: ["*"] },
  "chrome-metrics.js": { props: [], tokens: ["*"] },
  "frame-text.js": { props: [], tokens: ["--frame-text"] },
  "card.js": { props: ["cursor", "userSelect"], tokens: [] },
  "debug-ui.js": { props: ["visibility"], tokens: [] },
});
const tokenAllowed = (token, entries) => entries.some((entry) => entry === "*" || entry === token || (entry.endsWith("*") && token.startsWith(entry.slice(0, -1))));

/** The style writes of one line: each property or token that the line assigns, with what it names. A token from a template is its text before ${. */
function styleWritesOf(line) {
  const writes = [];
  for (const match of line.matchAll(/\.style\.([A-Za-z]\w*)\s*=(?!=)/g)) writes.push({ kind: "property", name: match[1] });
  for (const match of line.matchAll(/\.style\[[^\]]*\]\s*=(?!=)/g)) writes.push({ kind: "property", name: "[dynamic]" });
  // Object.assign(el.style, { left: ..., background: ... }) assigns each key of its object as a style property.
  for (const match of line.matchAll(/Object\.assign\(\s*[\w.]*\.style\s*,\s*\{((?:[^{}]|\$\{[^}]*\})*)\}/g)) {
    for (const key of match[1].matchAll(/([A-Za-z]\w*)\s*:/g)) writes.push({ kind: "property", name: key[1] });
  }
  for (const match of line.matchAll(/\.style\.setProperty\(\s*/g)) {
    const rest = line.slice(match.index + match[0].length);
    const literal = /^"([^"]*)"/.exec(rest) ?? /^`([^`]*)`/.exec(rest);
    if (literal) writes.push({ kind: "token", name: literal[1].split("${")[0] || "*" });
    else writes.push({ kind: "token", name: "*" });
  }
  return writes;
}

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
    if (isComment(line)) return;
    const module = file.split("/").pop();
    for (const write of styleWritesOf(line)) {
      const entry = STYLE_ALLOWANCE[module];
      const allowed = entry && (write.kind === "property" ? entry.props.includes(write.name) : tokenAllowed(write.name, entry.tokens));
      if (!allowed) findings.push({ file, line: index + 1, where, what: `writes the style ${write.name} in ${where} outside its allowance and outside a component of the component set` });
    }
    if (!WEB_PRIMITIVE.test(line)) return;
    if (line.includes('createElement("template")')) return;
    const assigned = /^\s*(\w+)\.innerHTML\s*=/.exec(line);
    if (assigned && templates.has(assigned[1])) return;
    findings.push({ file, line: index + 1, where, what: `creates an element in ${where} outside a component of the component set` });
  });
  return findings;
}

/** The mygo findings of one draw source: ui drawing primitives and the hand-drawn layouts. */
export function auditMygoFile(file, text) {
  // A component file draws its objects through the primitives; it is the component set, so it is no finding.
  if (MYGO_COMPONENT_FILE.test(file.split("/").pop())) return [];
  const findings = [];
  let where = "<file>";
  text.split("\n").forEach((line, index) => {
    if (/^\S/.test(line)) where = declarationName(line) ?? where;
    if (isComment(line)) return;
    const primitive = MYGO_PRIMITIVE.exec(line);
    if (primitive) findings.push({ file, line: index + 1, where, what: `${primitive[0]} draws an element in ${where} outside a component of the component set` });
    const painter = MYGO_PAINTER.exec(line);
    if (painter) findings.push({ file, line: index + 1, where, what: `${painter[0]} paints in ${where} outside a component of the component set` });
  });
  return findings;
}

/**
 * The findings of the workbench page: every element of its body other than a script. The page holds no markup of its own; a component of
 * components-shell.js creates the shell, so each visible object of the page is an instance of a component.
 */
export function auditPageMarkup(file, text) {
  const html = parseHtml(text, { sourceCodeLocationInfo: true }).childNodes.find((node) => node.nodeName === "html");
  const body = html?.childNodes.find((node) => node.nodeName === "body");
  if (!body) throw new Error(`${file} has no body`);
  return body.childNodes.filter((node) => node.tagName !== undefined && node.tagName !== "script").map((node) => ({
    file, line: node.sourceCodeLocation.startLine, where: "body",
    what: `<${node.tagName}> is markup of the page outside a component of the component set`,
  }));
}

/** The web workbench modules that the check reads: every .js of the workbench except the component modules. */
export function webModules(names) {
  return names.filter((name) => name.endsWith(".js") && !WEB_COMPONENT_FILE.test(name) && !WEB_COMPONENT_MODULES.includes(name));
}

// A generic element factory draws objects that no component names: a function of a component module whose createElement takes a tag that
// is a parameter (F1290-32). The module is parsed with acorn, so the check reads the calls and not their text.
const ACORN_OPTIONS = { ecmaVersion: "latest", sourceType: "module", locations: true };
/** Whether a web module of the workbench belongs to the component set. */
const isComponentFile = (file) => {
  const name = file.split("/").pop();
  return WEB_COMPONENT_FILE.test(name) || WEB_COMPONENT_MODULES.includes(name);
};
const FUNCTION_TYPES = ["FunctionDeclaration", "FunctionExpression", "ArrowFunctionExpression"];

/** Each node of a syntax tree, depth first. */
function* nodesOf(node) {
  if (!node || typeof node.type !== "string") return;
  yield node;
  for (const key of Object.keys(node)) {
    if (key === "loc") continue;
    const value = node[key];
    if (Array.isArray(value)) for (const child of value) yield* nodesOf(child);
    else if (value && typeof value.type === "string") yield* nodesOf(value);
  }
}

/** The top-level functions of a module: the name, the function node and the line of each declaration. */
function topLevelFunctions(ast) {
  const found = [];
  for (const statement of ast.body) {
    const declaration = statement.type === "ExportNamedDeclaration" ? statement.declaration : statement;
    if (!declaration) continue;
    const line = statement.loc.start.line;
    const exported = statement.type === "ExportNamedDeclaration";
    if (declaration.type === "FunctionDeclaration") found.push({ name: declaration.id.name, fn: declaration, line, exported });
    if (declaration.type === "VariableDeclaration") {
      for (const item of declaration.declarations) {
        if (item.init && FUNCTION_TYPES.includes(item.init.type)) found.push({ name: item.id.name, fn: item.init, line, exported });
      }
    }
  }
  return found;
}

/** Whether a function creates an element whose tag is one of its parameters. */
function createsWithParameterTag(fn) {
  const parameters = new Set(fn.params.filter((param) => param.type === "Identifier").map((param) => param.name));
  for (const node of nodesOf(fn.body)) {
    if (node.type !== "CallExpression") continue;
    const callee = node.callee;
    const named = (callee.type === "MemberExpression" && !callee.computed && callee.property.name === "createElement") ||
      (callee.type === "Identifier" && callee.name === "createElement");
    if (named && node.arguments[0]?.type === "Identifier" && parameters.has(node.arguments[0].name)) return true;
  }
  return false;
}

/**
 * The generic element factories of the workbench modules and their call sites outside the component set. modules holds {file, text}
 * of each workbench .js module; a factory defined in a component module is a finding at its line, and each call of an exported factory
 * from a module outside the component set is a finding at the call.
 */
export function auditGenericFactories(modules) {
  const findings = [];
  const exported = new Map();
  for (const { file, text } of modules) {
    if (!isComponentFile(file)) continue;
    const ast = parse(text, ACORN_OPTIONS);
    const names = new Map();
    // Only an exported factory is a finding: a private helper builds the named components of its own module and gives no page an
    // arbitrary object, so it is not checked (F1290-32).
    for (const { name, fn, line, exported: isExported } of topLevelFunctions(ast)) {
      if (!isExported || !createsWithParameterTag(fn)) continue;
      findings.push({ file, line, where: name, what: `generic element factory ${name} creates an element whose tag is a parameter` });
      names.set(name, line);
    }
    for (const statement of ast.body) {
      if (statement.type === "ExportNamedDeclaration" && statement.declaration) {
        const declared = statement.declaration.type === "FunctionDeclaration" ? [statement.declaration.id.name]
          : statement.declaration.declarations?.map((item) => item.id.name) ?? [];
        for (const name of declared) if (names.has(name)) exported.set(`${file}#${name}`, true);
      }
    }
  }
  for (const { file, text } of modules) {
    if (isComponentFile(file) || exported.size === 0) continue;
    const ast = parse(text, ACORN_OPTIONS);
    const local = new Map();
    for (const statement of ast.body) {
      if (statement.type !== "ImportDeclaration") continue;
      const from = `${dirname(file)}/${statement.source.value.replace(/^\.\//, "")}`;
      for (const specifier of statement.specifiers) {
        const key = `${from}#${specifier.imported?.name}`;
        if (specifier.type === "ImportSpecifier" && exported.has(key)) local.set(specifier.local.name, specifier.imported.name);
      }
    }
    if (local.size === 0) continue;
    for (const node of nodesOf(ast)) {
      if (node.type !== "CallExpression" || node.callee.type !== "Identifier" || !local.has(node.callee.name)) continue;
      const name = local.get(node.callee.name);
      findings.push({ file, line: node.loc.start.line, where: name, what: `calls the generic element factory ${name} outside a component module` });
    }
  }
  return findings;
}

/**
 * The components that two component modules export under the same name (F1764). One object has one component, so a second module that
 * exports a function of the same name draws that object a second time, or wraps the component of the other module; each is a finding at
 * its line in every module after the first that exports the name. modules holds {file, text} of each workbench .js module.
 */
export function auditDuplicateComponents(modules) {
  const findings = [];
  const owner = new Map();
  for (const { file, text } of [...modules].sort((a, b) => a.file.localeCompare(b.file))) {
    if (!isComponentFile(file)) continue;
    for (const { name, line, exported } of topLevelFunctions(parse(text, ACORN_OPTIONS))) {
      if (!exported) continue;
      if (owner.has(name)) findings.push({ file, line, where: name, what: `exports the component ${name}, which ${owner.get(name)} exports too; one object has one component` });
      else owner.set(name, file);
    }
  }
  return findings;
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
  const webModuleTexts = readdirSync(join(root, WEB_DIR)).filter((name) => name.endsWith(".js")).map((name) => ({ file: `${WEB_DIR}/${name}`, text: readFileSync(join(root, WEB_DIR, name), "utf8") }));
  const duplicateFindings = auditDuplicateComponents(webModuleTexts);
  const factoryFindings = auditGenericFactories(readdirSync(join(root, WEB_DIR)).filter((name) => name.endsWith(".js")).map((name) => ({ file: `${WEB_DIR}/${name}`, text: readFileSync(join(root, WEB_DIR, name), "utf8") })));
  const pageFindings = auditPageMarkup(`${WEB_DIR}/index.html`, readFileSync(join(root, WEB_DIR, "index.html"), "utf8"));
  return { findings: [...webFindings, ...mygoFindings, ...factoryFindings, ...duplicateFindings, ...pageFindings] };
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
