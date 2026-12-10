// Every shipped ES module of the workbench and of the plugin API, the view component kit among them, reads only names that it declares,
// imports or that the page gives (JavaScript and the browser). A module that calls a name that no scope declares throws a ReferenceError
// only when the page reaches the call, so a merge that drops an import passes every test that does not reach it. The pre-commit hook
// runs this check, so such a commit fails (#F1987-38.21).
//
// node scripts/check-module-names.mjs [root]
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { runInNewContext } from "node:vm";
import { parse } from "acorn";
import { createRequire } from "node:module";

// jsdom is a dependency of the workbench, whose window models the names of the browser.
const { JSDOM } = createRequire(new URL("../packages/workbench/package.json", import.meta.url))("jsdom");

/** The packages whose shipped modules the check reads: the files of the package manifest that end in .js. */
export const PACKAGES = ["packages/workbench", "packages/plugin-api"];

/** The names of a binding pattern. */
function bindingNames(pattern) {
  switch (pattern?.type) {
    case "Identifier": return [pattern];
    case "ObjectPattern": return pattern.properties.flatMap((item) => bindingNames(item.type === "RestElement" ? item.argument : item.value));
    case "ArrayPattern": return pattern.elements.flatMap(bindingNames);
    case "AssignmentPattern": return bindingNames(pattern.left);
    case "RestElement": return bindingNames(pattern.argument);
    default: return [];
  }
}

const isFunction = (node) => ["FunctionDeclaration", "FunctionExpression", "ArrowFunctionExpression"].includes(node.type);
const children = (node) => Object.values(node).flatMap((value) => (Array.isArray(value) ? value : [value])).filter((value) => typeof value?.type === "string");

/** Adds the var declarations under node to the scope. They belong to the function, whatever block holds them. */
function hoistVars(node, scope) {
  if (node.type === "VariableDeclaration" && node.kind === "var") {
    for (const { id } of node.declarations) for (const { name } of bindingNames(id)) scope.names.set(name, null);
  }
  for (const child of children(node)) if (!isFunction(child)) hoistVars(child, scope);
}

/** Adds the declarations of a statement list to its scope. A let, const or class holds the position before which its scope cannot read it. */
function declare(statements, scope) {
  for (const statement of statements) {
    const declared = statement.type.startsWith("Export") && statement.declaration ? statement.declaration : statement;
    if (declared.type === "ImportDeclaration") for (const { local } of declared.specifiers) scope.names.set(local.name, null);
    if (declared.type === "FunctionDeclaration" && declared.id) scope.names.set(declared.id.name, null);
    if (declared.type === "ClassDeclaration" && declared.id) scope.names.set(declared.id.name, declared.start);
    if (declared.type === "VariableDeclaration" && declared.kind !== "var") {
      for (const { id } of declared.declarations) for (const { name, start } of bindingNames(id)) scope.names.set(name, start);
    }
  }
}

/**
 * The failures of a script that ends in a ReferenceError: a name that no scope declares and that is no name of the page, and a
 * let, const or class that its own scope reads before the declaration, without a function between them. A read through a function
 * that runs before the declaration is not found.
 */
export function unresolvedNames(source, known) {
  const found = [];
  const child = (parent, boundary = false) => ({ parent, boundary, names: new Map() });

  function read({ name, start }, scope) {
    let crossed = false;
    for (let at = scope; at; at = at.parent) {
      if (at.names.has(name)) {
        const declaredAt = at.names.get(name);
        if (!crossed && declaredAt !== null && start < declaredAt) found.push(`${name} before its declaration`);
        return;
      }
      crossed ||= at.boundary;
    }
    if (!known.has(name)) found.push(name);
  }

  function visitFunction(node, parent) {
    const scope = child(parent, true);
    if (node.type !== "ArrowFunctionExpression") scope.names.set("arguments", null);
    if (node.type === "FunctionExpression" && node.id) scope.names.set(node.id.name, null);
    for (const param of node.params) for (const { name } of bindingNames(param)) scope.names.set(name, null);
    node.params.forEach((param) => visit(param, scope));
    if (node.body.type !== "BlockStatement") return visit(node.body, scope);
    hoistVars(node.body, scope);
    declare(node.body.body, scope);
    node.body.body.forEach((statement) => visit(statement, scope));
  }

  function visit(node, scope) {
    if (!node) return;
    if (isFunction(node)) return visitFunction(node, scope);
    switch (node.type) {
      case "Identifier": return read(node, scope);
      case "ImportDeclaration": case "LabeledStatement": case "BreakStatement": case "ContinueStatement": case "MetaProperty":
        return node.type === "LabeledStatement" ? visit(node.body, scope) : undefined;
      case "ExportNamedDeclaration": return node.source ? undefined : node.declaration ? visit(node.declaration, scope) : node.specifiers.forEach(({ local }) => visit(local, scope));
      case "ExportAllDeclaration": return undefined;
      case "MemberExpression":
        visit(node.object, scope);
        return node.computed ? visit(node.property, scope) : undefined;
      case "UnaryExpression":
        // A typeof of an undeclared name is the one read that does not throw.
        return node.operator === "typeof" && node.argument.type === "Identifier" ? undefined : visit(node.argument, scope);
      case "Property": case "PropertyDefinition": case "MethodDefinition":
        if (node.computed) visit(node.key, scope);
        return visit(node.value, node.type === "PropertyDefinition" ? child(scope, true) : scope);
      case "ClassDeclaration": case "ClassExpression": {
        visit(node.superClass, scope);
        const inside = child(scope);
        if (node.id) inside.names.set(node.id.name, null);
        return node.body.body.forEach((member) => visit(member, inside));
      }
      case "BlockStatement": case "StaticBlock": {
        const inside = child(scope, node.type === "StaticBlock");
        declare(node.body, inside);
        return node.body.forEach((statement) => visit(statement, inside));
      }
      case "ForStatement": case "ForInStatement": case "ForOfStatement": {
        const inside = child(scope);
        const head = node.type === "ForStatement" ? node.init : node.left;
        if (head?.type === "VariableDeclaration") declare([head], inside);
        return children(node).forEach((item) => visit(item, inside));
      }
      case "SwitchStatement": {
        visit(node.discriminant, scope);
        const inside = child(scope);
        declare(node.cases.flatMap((item) => item.consequent), inside);
        return node.cases.forEach((item) => { visit(item.test, inside); item.consequent.forEach((statement) => visit(statement, inside)); });
      }
      case "CatchClause": {
        const inside = child(scope);
        for (const { name } of bindingNames(node.param)) inside.names.set(name, null);
        visit(node.param, inside);
        return visit(node.body, inside);
      }
      default:
        return children(node).forEach((item) => visit(item, scope));
    }
  }

  const program = parse(source, { ecmaVersion: "latest", sourceType: "module" });
  const top = child(null, true);
  hoistVars(program, top);
  declare(program.body, top);
  program.body.forEach((statement) => visit(statement, top));
  return found;
}

/** The names that an object holds and inherits, as the global object of a page reads them. */
function namesOf(object) {
  const names = [];
  for (let at = object; at; at = Object.getPrototypeOf(at)) names.push(...Object.getOwnPropertyNames(at));
  return names;
}

// The names of a page: JavaScript, the browser that the window of the parser models, and the browser names that it leaves out.
export const pageNames = new Set([
  ...namesOf(runInNewContext("globalThis")),
  ...namesOf(new JSDOM("", { pretendToBeVisual: true }).window),
  "ResizeObserver", "IntersectionObserver", "matchMedia", "structuredClone", "MessageChannel", "fetch",
]);


/**
 * The shipped modules that run in Node, not in a page: the test support of the plugin API. They also read the names of Node.
 */
const NODE_MODULES = new Set(["packages/plugin-api/testing.js", "packages/plugin-api/wire-case.js"]);
const nodeNames = new Set([...pageNames, ...namesOf(globalThis)]);

/** The text of a shipped module as the page runs it: background.js is staged with the chrome metric SCRIM_BLUR declared before it. */
async function shipped(root, pkg, file) {
  const source = readFileSync(join(root, pkg, file), "utf8");
  if (pkg !== "packages/workbench" || file !== "background.js") return source;
  const { backgroundScript } = await import(pathToFileURL(join(root, pkg, "chrome-metrics.js")).href);
  return backgroundScript(source);
}

/** The failures of the shipped modules of the packages under root: "<package>/<file>: <name>" for each name that no scope declares. */
export async function moduleNameFailures(root, packages = PACKAGES) {
  const failures = [];
  for (const pkg of packages) {
    const manifest = JSON.parse(readFileSync(join(root, pkg, "package.json"), "utf8"));
    // default: a package without a files list ships no module that this check reads.
    for (const file of (manifest.files ?? []).filter((name) => name.endsWith(".js"))) {
      for (const name of new Set(unresolvedNames(await shipped(root, pkg, file), NODE_MODULES.has(`${pkg}/${file}`) ? nodeNames : pageNames))) failures.push(`${pkg}/${file}: ${name}`);
    }
  }
  return failures;
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const root = resolve(process.argv[2] ?? join(fileURLToPath(import.meta.url), "../.."));
  const failures = await moduleNameFailures(root);
  if (failures.length > 0) {
    console.error(`Module name check failed: ${failures.length} name(s) that no scope declares or imports`);
    for (const failure of failures) console.error(`- ${failure}`);
    process.exit(1);
  }
  console.log("Module name check passed");
}
