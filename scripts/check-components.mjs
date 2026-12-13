// Checks that every visible object of every workbench screen is drawn through a component of the component set (F1290, AGENTS.md:
// every visible object of every screen is an instance of a component; a page declares and composes components).
//
// The check reads the workbenches from the workbench implementations table (docs/spec/hosts.md#workbench-implementations) and reads
// each package of a row with the reader of its language, so it names no workbench (docs/spec/host-parity.md#workbench-conformance).
// The component set is named by file patterns only (F1290-20), so a unit adds a component file without editing this check:
//   JavaScript: components*.js, settings-controls.js and settings-components.js of a package
//   Go: src/components*.go of a package
//   Rust: src/components*.rs of a package, directly in src/
// Every other JavaScript module of a package that creates an element (element, createElement, innerHTML, insertAdjacentHTML) is a
// finding, and it writes an element style only as its allowance names (docs/spec/settings.md#style-writes). The body of the index.html
// of a package holds scripts only; any other element of it is a finding.
// Every other Go source is read by go/parser (scripts/go-syntax.go): it names the ui package of mygo only as ui, and names an item of it
// only when the page allowlist holds it, so a page lays out its objects only through components.
// Every other Rust source under src/ is a page, read by syn (scripts/rust-syntax): it names an item of a GPUI crate only when the page
// allowlist holds it, names no GPUI crate under an alias, imports no glob of one and lays out or paints no element by hand, and a Rust
// component file re-exports no item of a GPUI crate (docs/spec/hosts.md#gpuikit-component-set). No Rust source caches a view. The
// readers parse the sources, so comments and literals hold no code, and the items that only test builds compile are no code either.
// A package that the table names and that does not exist is a finding.
//
// Every finding names its file and line. A finding is not an exemption: the check fails until the site is drawn by a component.
//
//   node scripts/check-components.mjs
import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { parse } from "acorn";
import { parse as parseHtml } from "parse5";
import { parse as parseToml } from "smol-toml";
import { urlPath } from "./url-path.mjs";
import { HOSTS_SPEC, repositoryWorkbenches } from "./workbench-implementations.mjs";
import { cargoCommand } from '@soksak/window-check/cargo.mjs';
import { isProgram } from "./program.mjs";

const ROOT = urlPath(new URL("../", import.meta.url));

// The web component modules: every components*.js of the workbench, and the two settings component modules.
export const WEB_COMPONENT_FILE = /^components.*\.js$/;
export const WEB_COMPONENT_MODULES = Object.freeze(["settings-controls.js", "settings-components.js"]);
// The Go component files: every function they define is a component.
export const GO_COMPONENT_FILE = /^components.*\.go$/;

// element( is a bare call of the element helper: a method named element on an object (such as core.element) draws nothing.
const WEB_PRIMITIVE = /(?<![.\w])element\(|\bcreateElement\(|\.innerHTML\s*=|\.insertAdjacentHTML\(/;
// The package of the ui library of mygo, which draws elements; a draw source names it only under its own name, ui.
const GO_UI_PACKAGE = "github.com/egoist/mygo/ui";
// The items of the ui package of mygo that a page may name: the items that build, style, lay out or paint no element, as the page
// allowlist of the Rust pages states them. They are the frame context, the element value that a component returns and a page passes
// on, the tree of the last frame that the binder reads (ElementNode, Actions, the roles and the actions of its nodes), the handle of an
// element, the geometry value Rect, the scroll state that a component reads, the input events, the keys and the modifiers, the payload
// of a drop and the image that a component shows. A color, a theme, a font, a text span, a text shape and its shaping, an alignment,
// a motion, a cursor, a path, a vector image, a layer, an element constructor and the Painter are none of them: each is the look, the
// layout or the drawing of an object, which its component holds (docs/spec/hosts.md#gpuikit-component-set).
const GO_PAGE_ITEMS = Object.freeze([
  "Actions", "Alt", "Cmd", "Context", "Ctrl", "DecodeImage", "Drop", "Element", "ElementNode", "Handle", "ImageSource", "InputEvent",
  "Key", "Modifiers", "Rect", "Role", "ScrollState", "Shift", "Super",
]);
// The constants of the input events (InputPointerDown), the keys (KeyEnter), the roles (RoleButton) and the actions (ActionPress) of
// the ui package; the package declares no function of these names.
const GO_PAGE_FAMILIES = /^(?:Action|Input|Key|Role)[A-Z0-9]\w*$/;
const GO_PAINTER = "Painter";
// The Rust component files: every item they define is a component. Only a file directly in src/ is one, as the component files of the
// Go side are.
export const RUST_COMPONENT_FILE = /^components.*\.rs$/;
// The packages of GPUI and of its libraries, whose crates draw elements and controls. gpui-kit is the one dependency of a workbench on
// them; the crate names of the others are always GPUI crates, also when the manifest does not name them.
const GPUI_PACKAGE = /^gpui(?:-|$)/;
const GPUI_KIT = "gpui-kit";
const GPUI_CRATES = Object.freeze(["gpui", "gpui_base", "gpui_component", "gpui_platform", "gpui_kit_assets"]);
// The items of gpui-kit that a page may name: the items that build, style, lay out or paint no element. They are the application, the
// window, the views and their entities, the actions and their key bindings, the shared text, the geometry values, the clipboard, the
// folder prompts and the scroll state that a component reads, and AppContext, the trait whose new creates the entity of a view, which
// a page cannot create without it in scope. An element, an element constructor, a trait that builds, styles or
// lays out an element (Styled, ParentElement, InteractiveElement, StatefulInteractiveElement, FluentBuilder, StyledExt, Element), a
// color, a text run and the prelude are none of them, and Rust calls a trait method only where its trait is in scope, so the compiler
// refuses an element that a page builds or restyles. AnyElement is none either: a component takes impl IntoElement, and a page that
// held an element could lay it out and paint it by hand.
export const RUST_PAGE_ITEMS = Object.freeze([
  "Action", "AnyView", "App", "AppContext", "AsyncApp", "AsyncWindowContext", "Bounds", "ClipboardItem", "Context", "Entity", "EntityId", "EventEmitter",
  "FocusHandle", "Focusable", "Global", "IntoElement", "KeyBinding", "Keystroke", "Modifiers", "PathPromptOptions", "Pixels", "Point",
  "Render", "ScrollHandle", "SharedString", "Size", "Subscription", "Task", "WeakEntity", "Window", "actions", "px",
]);
// The methods of GPUI that lay out or paint an element by hand, or shape text that a page would paint (gpui-pre 0.3.15: the paint
// methods of Window in window.rs, the layout and paint of AnyElement in element.rs, the shaping of WindowTextSystem in
// text_system.rs). A page calls none of them, as a method or through a path; a method of another name, such as a component method
// paint_hint, is none.
const RUST_HAND_DRAWS = Object.freeze([
  "defer_draw", "insert_hitbox", "layout_as_root", "paint", "paint_background", "paint_drop_shadows", "paint_emoji", "paint_glyph",
  "paint_image", "paint_inset_shadows", "paint_layer", "paint_path", "paint_quad", "paint_strikethrough", "paint_surface", "paint_svg",
  "paint_underline", "paint_underline_with_exclusions", "prepaint_as_root", "prepaint_at", "request_layout", "request_measured_layout",
  "shape_line", "shape_text", "with_absolute_element_offset", "with_content_mask", "with_element_offset",
]);
// A cached view replays the prepaint of its last frame without the prepaints of its elements (Window::reuse_prepaint), so the binder
// would record no element of it (docs/spec/hosts.md#gpuikit-decisions, K1). No workbench source caches a view, a component file
// neither.
const RUST_CACHE = "cached";

// A style write draws a look, a size or a position. A module outside the component set writes only what its allowance names
// (docs/spec/settings.md#style-writes): the layout modules write the geometry of the stored tree, the theme modules copy the declared
// tokens to the document root, and two modules write an interaction state. An entry is a property name, a token name, a token
// prefix ending in *, or * for any token of a theme module. Every other write is a finding, so a look is drawn by a component.
const STYLE_ALLOWANCE = Object.freeze({
  "plane.js": { props: ["left", "top", "width", "height", "zIndex", "transform"], tokens: ["--plane*", "--p", "--section-height"] },
  "compositor.js": { props: ["left", "top", "width", "height", "zIndex", "transform"], tokens: ["clip-path"] },
  "device-grid.js": { props: [], tokens: ["--plane*"] },
  "sidebar-sections.js": { props: [], tokens: ["--section-height"] },
  "settings.js": { props: ["colorScheme"], tokens: ["*"] },
  "chrome-metrics.js": { props: [], tokens: ["*"] },
  "frame-text.js": { props: [], tokens: ["--frame-text"] },
  "card.js": { props: ["cursor", "userSelect"], tokens: [] },
  "debug-ui.js": { props: ["visibility"], tokens: [] },
  // The one writer of the geometry of a spec node (F2183, docs/spec/spec-layout.md#placement): the rect of the layout engine is the only
  // geometry a spec node gets, so spec-place.js puts each node in an absolute box at its rect and frees a leaf to measure its box; no other
  // file writes the position or the size of a spec node. It reads the length of a token of an expression as the scroll margin of the root,
  // which places nothing.
  "spec-place.js": { props: ["position", "left", "top", "width", "height", "scrollMarginTop"], tokens: [] },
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

/** The top-level declaration that a line at column 0 opens: a function, a constant or a class. */
function declarationName(line) {
  const web = /^(?:export\s+)?(?:async\s+)?(?:function\*?\s+|const\s+|let\s+|class\s+)(\w+)/.exec(line);
  return web ? web[1] : null;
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

/**
 * The syntax facts of Go sources, read by go/parser (scripts/go-syntax.go): for each {file, text} of sources, in their order, its imports
 * and its selectors. A source that go/parser refuses is an error that names the file.
 */
export function readGo(sources) {
  if (sources.length === 0) return [];
  const facts = JSON.parse(execFileSync("go", ["run", `${ROOT}scripts/go-syntax.go`], { cwd: ROOT, input: JSON.stringify(sources), encoding: "utf8", maxBuffer: 1 << 28, stdio: ["pipe", "pipe", "pipe"] }));
  for (const { file, error } of facts) if (error) throw new Error(`${file}: go/parser refuses the source: ${error}`);
  return facts;
}

/**
 * The Go findings of one draw source, from its facts of readGo: the ui package under another name, and each item of the ui package
 * outside the page allowlist that it names, so a page lays out its objects only through components.
 */
export function auditGoFile(file, facts) {
  // A component file draws its objects through the primitives; it is the component set, so it is no finding.
  if (GO_COMPONENT_FILE.test(file.split("/").pop())) return [];
  const findings = [];
  let ui = false;
  for (const { line, path, name } of facts.imports) {
    if (path !== GO_UI_PACKAGE) continue;
    if (name === "" || name === "ui") ui = true;
    else findings.push({ file, line, where: "<file>", what: `imports ${GO_UI_PACKAGE} as ${name} in <file>; a draw source names the ui package only as ui` });
  }
  if (!ui) return findings;
  for (const { line, where, x, name } of facts.selectors) {
    if (x !== "ui") continue;
    if (name === GO_PAINTER) findings.push({ file, line, where, what: `*ui.Painter paints in ${where} outside a component of the component set` });
    else if (!GO_PAGE_ITEMS.includes(name) && !GO_PAGE_FAMILIES.test(name)) {
      findings.push({ file, line, where, what: `ui.${name} is outside the page allowlist in ${where}; a page names only the ui items that build, style, lay out or paint no element` });
    }
  }
  return findings.sort((a, b) => a.line - b.line);
}

/**
 * The syntax facts of Rust sources, read by syn (scripts/rust-syntax): for each {file, text} of sources, in their order, its use items,
 * its extern crate items, its paths and its method calls. A source that syn refuses is an error that names the file.
 */
export function readRust(sources) {
  if (sources.length === 0) return [];
  const facts = JSON.parse(execFileSync(cargoCommand(), ["run", "-q", "--locked", "-p", "soksak-rust-syntax"],
    { cwd: ROOT, input: JSON.stringify(sources), encoding: "utf8", maxBuffer: 1 << 28, stdio: ["pipe", "pipe", "pipe"] }));
  for (const { file, error } of facts) if (error) throw new Error(`${file}:${error}`);
  return facts;
}

/**
 * The GPUI crates of a Rust package by their crate names: kit holds the names of gpui-kit, the dependency whose items a page may name
 * from the page allowlist, and other the names of every other GPUI crate. manifest is the text of the Cargo.toml of the package or
 * null; a dependency renamed in it (name = { package = "gpui-kit" }) is a GPUI crate under its new name.
 */
export function gpuiCrates(manifest) {
  const kit = new Set(["gpui_kit"]);
  const other = new Set(GPUI_CRATES);
  if (manifest === null) return { kit, other };
  const parsed = parseToml(manifest);
  const tables = [parsed.dependencies, ...Object.values(parsed.target ?? {}).map((target) => target.dependencies)];
  for (const table of tables) {
    for (const [name, spec] of Object.entries(table ?? {})) {
      const packageName = typeof spec === "object" && spec.package ? spec.package : name;
      if (!GPUI_PACKAGE.test(packageName)) continue;
      (packageName === GPUI_KIT ? kit : other).add(name.replaceAll("-", "_"));
    }
  }
  return { kit, other };
}

/** Whether a path of a Rust source, relative to src/, is a component file: a components*.rs directly in src/. */
export const isRustComponentFile = (path) => !path.includes("/") && RUST_COMPONENT_FILE.test(path);

/**
 * The Rust findings of one source of a workbench, at path relative to src/, from its facts of readRust. A page names an item of gpui-kit
 * only from the page allowlist, names no other GPUI crate, gives no GPUI crate an alias, imports no glob of one and lays out or paints
 * no element by hand. A component file draws with GPUI and is no page, and it re-exports no item of a GPUI crate, by a use item, an
 * extern crate item, or a public type alias, constant or static, because a page that took such an item from it would build or restyle
 * an element with it. No source caches a view. crates is the result of gpuiCrates.
 */
export function auditRustFile(file, path, facts, crates = gpuiCrates(null)) {
  const component = isRustComponentFile(path);
  const findings = [];
  const add = (line, where, what) => findings.push({ file, line, where, what });
  const crateOf = new Map([...crates.kit].map((name) => [name, "kit"]).concat([...crates.other].map((name) => [name, "other"])));
  for (const { line, name, alias, public: isPublic } of facts.externCrates) {
    if (!crateOf.has(name)) continue;
    if (alias) crateOf.set(alias, crateOf.get(name));
    if (component && isPublic) add(line, "<file>", `re-exports the GPUI crate ${name} in <file>; a component file exports its components only`);
    if (!component) add(line, "<file>", `names the GPUI crate ${name} as a crate in <file>; a page names no GPUI crate`);
  }
  for (const { path: segments, alias, public: isPublic } of facts.uses) {
    if (!crateOf.has(segments[0])) continue;
    if (segments.length === 1 && alias) crateOf.set(alias, crateOf.get(segments[0]));
    // A component file that imports an item of a GPUI crate and re-exports it under its own name gives it to the pages as well.
    if (component && segments.length > 1 && !isPublic) crateOf.set(alias ?? segments.at(-1), "item");
  }
  for (const { line, path: segments, alias, glob, public: isPublic } of facts.uses) {
    const kind = crateOf.get(segments[0]);
    if (!kind) continue;
    const named = segments.join("::");
    if (component) {
      if (isPublic) add(line, "<file>", `re-exports ${named} of a GPUI crate in <file>; a component file exports its components only`);
    } else if (glob) {
      add(line, "<file>", `imports every item of ${named} in <file>; a page imports only the items of the page allowlist`);
    } else if (segments.length === 1) {
      add(line, "<file>", `names the GPUI crate ${named} as ${alias ?? named} in <file>; a page names no GPUI crate`);
    } else if (kind !== "kit" || segments.length !== 2 || !RUST_PAGE_ITEMS.includes(segments[1])) {
      add(line, "<file>", `imports ${named} in <file> outside a component of the component set; a page imports only the items of the page allowlist`);
    }
  }
  for (const { line, where, segments, export: exported } of facts.paths) {
    const kind = crateOf.get(segments[0]);
    if (segments.length > 1 && segments.at(-1) === RUST_CACHE) add(line, where, `${RUST_CACHE}( caches a view in ${where}; the binder records no element of a cached view`);
    if (component) {
      if (kind && exported) add(line, where, `re-exports ${segments.join("::")} of a GPUI crate in ${where}; a component file exports its components only`);
      continue;
    }
    if (segments.length > 1 && RUST_HAND_DRAWS.includes(segments.at(-1))) add(line, where, `${segments.at(-1)}( lays out or paints by hand in ${where} outside a component of the component set`);
    if (!kind || (kind === "kit" && segments.length > 1 && RUST_PAGE_ITEMS.includes(segments[1]))) continue;
    if (segments.length > 1) add(line, where, `names ${segments[0]}::${segments[1]} in ${where} outside a component of the component set`);
  }
  for (const { line, where, name } of facts.methods) {
    if (name === RUST_CACHE) add(line, where, `${RUST_CACHE}( caches a view in ${where}; the binder records no element of a cached view`);
    else if (!component && RUST_HAND_DRAWS.includes(name)) add(line, where, `${name}( lays out or paints by hand in ${where} outside a component of the component set`);
  }
  return findings.sort((a, b) => a.line - b.line);
}

/** The Rust sources that the check reads, as paths under src/: every .rs except the test files. */
export function rustSources(paths) {
  return paths.filter((path) => path.endsWith(".rs") && !path.endsWith("_test.rs"));
}

/** The files under a folder as paths relative to it, separated by /. */
function filesUnder(dir) {
  return readdirSync(dir, { recursive: true, withFileTypes: true }).filter((entry) => entry.isFile())
    .map((entry) => join(entry.parentPath, entry.name).slice(dir.length + 1).split("\\").join("/"));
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

/** The Go draw sources that the check reads: every .go of a src/ folder except the test files and the component files. */
export function goSources(names) {
  return names.filter((name) => name.endsWith(".go") && !name.endsWith("_test.go") && !GO_COMPONENT_FILE.test(name));
}

/** The findings of the JavaScript modules and the index.html directly in a package folder. */
function auditJavaScriptPackage(root, dir) {
  const names = readdirSync(join(root, dir));
  const modules = names.filter((name) => name.endsWith(".js")).map((name) => ({ file: `${dir}/${name}`, text: readFileSync(join(root, dir, name), "utf8") }));
  const moduleFindings = modules.filter(({ file }) => webModules([file.split("/").pop()]).length === 1).flatMap(({ file, text }) => auditWebModule(file, text));
  const pageFindings = names.includes("index.html") ? auditPageMarkup(`${dir}/index.html`, readFileSync(join(root, dir, "index.html"), "utf8")) : [];
  return [...moduleFindings, ...auditGenericFactories(modules), ...auditDuplicateComponents(modules), ...pageFindings];
}

/** The findings of the Go sources directly in src/ of a package. */
function auditGoPackage(root, dir) {
  const src = `${dir}/src`;
  const sources = goSources(readdirSync(join(root, src))).map((name) => ({ file: `${src}/${name}`, text: readFileSync(join(root, src, name), "utf8") }));
  return readGo(sources).flatMap((facts) => auditGoFile(facts.file, facts));
}

/** The findings of the Rust sources under src/ of a package, with the GPUI crates that its Cargo.toml names. */
function auditRustPackage(root, dir) {
  const src = `${dir}/src`;
  const manifest = join(root, dir, "Cargo.toml");
  const crates = gpuiCrates(existsSync(manifest) ? readFileSync(manifest, "utf8") : null);
  const paths = rustSources(filesUnder(join(root, src)));
  const facts = readRust(paths.map((path) => ({ file: `${src}/${path}`, text: readFileSync(join(root, src, path), "utf8") })));
  return paths.flatMap((path, index) => auditRustFile(`${src}/${path}`, path, facts[index], crates));
}

// The reader of each language of the implementations table.
const READERS = Object.freeze({ JavaScript: auditJavaScriptPackage, Go: auditGoPackage, Rust: auditRustPackage });

/** Runs the check over the workbenches of the implementations table of the repository at root and returns its findings. */
export function auditRepository(root = ROOT) {
  const findings = [];
  for (const { name, packages, language } of repositoryWorkbenches(root)) {
    const read = READERS[language];
    for (const dir of packages) {
      if (!existsSync(join(root, dir))) {
        findings.push({ file: HOSTS_SPEC, line: 0, where: name, what: `names the package ${dir} of the workbench ${name}, which does not exist` });
        continue;
      }
      findings.push(...read(root, dir));
    }
  }
  return { findings };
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

if (isProgram(import.meta.url)) main();
