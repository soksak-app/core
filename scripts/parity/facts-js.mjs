// The parity facts of JavaScript and CSS sources, read from their syntax trees with acorn and a CSS rule reader
// (docs/spec/host-parity.md#parity-facts). Each source gives one object of the form that scripts/parity-go.go and the --parity mode
// of scripts/rust-syntax give for Go and Rust, by the same rules for its language:
// - routed, refused: in a router file, the string cases of the switch (command) of the function run(command, ...); a case whose body
//   is one throw refuses its calls, and empty cases share the body that follows them.
// - hostEvents: the first string argument of a call of a member on or of listen. A name as the argument stands for the strings that
//   it is bound to in the source: a const of a string or of an array of strings, or the variable of a for-of over such an array.
// - sidecarEvents: a string that ===, !==, == or != compares with a member event.
// - requests: the first string argument (or the strings of a name, as above) of a call registry.method or <x>.registry.method, and a dotted string that one of those
//   operators compares with method or a member method.
// - members: the property name of a member of manifest, and <exposes>.<name> for a member of a value named exposes (a variable, a
//   member of manifest or of another value): the declaration kinds of plugin.json exposes.
// - drawing: each call of createElement, createElementNS or of the helper element, declared in the source or imported (the calls of
//   createElement inside a function element are that function's own; a parameter or a loop variable named element, as the factory of
//   a custom element in a list, stands for no helper and builds no element, F1987-71.46); each CSS rule and custom property of a .css file, of a <style> element of an .html file and of
//   a string or template that holds CSS text; each style attribute, assignment to a member of style or to cssText, and call of
//   style.setProperty; with the function or the selector that holds it and its line.
// - strings, contracts: in a test file, every string literal and the ids of each comment // contract: <id>, ....
import { parse } from "acorn";
import { parse as parseHtml } from "parse5";

/** Each node of a syntax tree with its ancestors, depth first in source order. */
function walk(node, visit, ancestors = []) {
  if (!node || typeof node.type !== "string") return;
  visit(node, ancestors);
  const next = [...ancestors, node];
  for (const key of Object.keys(node)) {
    if (key === "loc") continue;
    const value = node[key];
    if (Array.isArray(value)) for (const item of value) walk(item, visit, next);
    else if (value && typeof value.type === "string") walk(value, visit, next);
  }
}

const stringOf = (node) => (node?.type === "Literal" && typeof node.value === "string" ? node.value : null);
const unchain = (node) => (node?.type === "ChainExpression" ? node.expression : node);
const propertyName = (node) => {
  const member = unchain(node);
  if (member?.type !== "MemberExpression") return null;
  if (!member.computed && member.property.type === "Identifier") return member.property.name;
  return stringOf(member.property);
};
const isNamed = (node, name) => {
  const value = unchain(node);
  return (value?.type === "Identifier" && value.name === name) || propertyName(value) === name;
};
const DOTTED = /^[a-z]+(?:\.[a-z]+)+$/;

/** The names that a pattern binds: an identifier, and the names of an array or an object pattern. */
const patternNames = (pattern) => {
  if (!pattern) return [];
  if (pattern.type === "Identifier") return [pattern.name];
  if (pattern.type === "ArrayPattern") return pattern.elements.flatMap(patternNames);
  if (pattern.type === "ObjectPattern") return pattern.properties.flatMap((property) => patternNames(property.value ?? property.argument));
  if (pattern.type === "AssignmentPattern") return patternNames(pattern.left);
  if (pattern.type === "RestElement") return patternNames(pattern.argument);
  return [];
};
/** Whether a parameter or a loop variable of an ancestor binds the name element, which a call of element then calls in place of the helper. */
const shadowsHelper = (ancestors) => ancestors.some((node) => (/Function/.test(node.type) && node.params.some((param) => patternNames(param).includes("element")))
  || ((node.type === "ForOfStatement" || node.type === "ForInStatement") && node.left.type === "VariableDeclaration"
    && node.left.declarations.some((declaration) => patternNames(declaration.id).includes("element"))));

/** The name of the function that encloses a node: a declaration, a method, or a function bound to a variable or a property. */
function enclosingFunction(ancestors) {
  for (let index = ancestors.length - 1; index >= 0; index -= 1) {
    const node = ancestors[index];
    if (!/Function/.test(node.type)) continue;
    if (node.id?.name) return node.id.name;
    const parent = ancestors[index - 1];
    if (parent?.type === "MethodDefinition" || parent?.type === "Property") return parent.key.name ?? stringOf(parent.key) ?? "<function>";
    if (parent?.type === "VariableDeclarator" && parent.id.type === "Identifier") return parent.id.name;
  }
  return "<file>";
}

/**
 * The rules of a CSS text, each with its selector (after the at-rules that hold it) and the line where the selector starts, and each
 * declaration of a custom property (a theme token among them) as `<selector> --<name>` with property true.
 */
export function cssRules(text) {
  const rules = [];
  const stack = [];
  let prelude = "";
  let line = 1;
  let preludeLine = 1;
  for (let index = 0; index < text.length; index += 1) {
    const character = text[index];
    if (character === "/" && text[index + 1] === "*") {
      const end = text.indexOf("*/", index + 2);
      const comment = text.slice(index, end < 0 ? undefined : end + 2);
      line += comment.split("\n").length - 1;
      index = end < 0 ? text.length : end + 1;
      continue;
    }
    if (character === '"' || character === "'") {
      let end = index + 1;
      while (end < text.length && text[end] !== character) end += text[end] === "\\" ? 2 : 1;
      if (prelude.trim() === "") preludeLine = line;
      prelude += text.slice(index, end + 1);
      index = end;
      continue;
    }
    if (character === "{") {
      const head = prelude.trim().replace(/\s+/g, " ");
      if (head.startsWith("@")) stack.push(head);
      else {
        rules.push({ selector: [...stack.filter(Boolean), head].join(" "), line: preludeLine });
        stack.push(head);
      }
      prelude = "";
    } else if (character === "}" || character === ";") {
      const declaration = /^\s*(--[A-Za-z0-9_-]+)\s*:/.exec(prelude);
      if (declaration) rules.push({ selector: `${stack.filter(Boolean).join(" ")} ${declaration[1]}`.trim(), line: preludeLine, property: true });
      if (character === "}") stack.pop();
      prelude = "";
    } else {
      if (prelude.trim() === "" && !/\s/.test(character)) preludeLine = line;
      prelude += character;
    }
    if (character === "\n") line += 1;
  }
  return rules;
}

/** The drawing sites of a CSS text that starts at line offset + 1: each rule (css) and each custom property (css-property). */
function cssDrawing(text, offset, where) {
  return cssRules(text).map(({ selector, line, property }) => ({ where: `${where}${selector}`, call: property ? "css-property" : "css", line: line + offset }));
}

// A text that holds a CSS rule: a selector of selector characters with a class, an id, a pseudo-class, an attribute, a combinator or an
// at-rule, a block, and a declaration of a property in it, so a message that holds braces is no CSS.
const CSS_TEXT = /(?:^|[};]\s*)[\w\s,*>+~-]*[.#:[@][\w\s.#:>+~*[\]="'(),%@-]*\{\s*[a-z-]+\s*:[^{}]*\}/;

/** The drawing sites of an HTML text, read by parse5: the CSS of each <style> element and each style attribute. */
function htmlDrawing(text) {
  const sites = [];
  const visit = (node) => {
    if (node.tagName === "style") {
      const content = node.childNodes?.map((child) => child.value ?? "").join("") ?? "";
      const line = node.sourceCodeLocation?.startTag?.endLine ?? node.sourceCodeLocation?.startLine ?? 1;
      sites.push(...cssDrawing(content, line - 1, "<style> "));
    }
    const style = node.attrs?.find(({ name }) => name === "style");
    if (style) sites.push({ where: `<${node.tagName}>`, call: "style-attribute", line: node.sourceCodeLocation?.attrs?.style?.startLine ?? node.sourceCodeLocation?.startLine ?? 1 });
    for (const child of node.childNodes ?? []) visit(child);
    if (node.content) visit(node.content);
  };
  visit(parseHtml(text, { sourceCodeLocationInfo: true }));
  return sites;
}

/** The empty raw facts of a file. */
export function emptyRawFacts(file) {
  return { file, routed: [], refused: [], hostEvents: [], sidecarEvents: [], requests: [], members: [], listeners: [], drawing: [], strings: [], contracts: [] };
}

/** The raw facts of one JavaScript or CSS source {file, text, router, test}, or {file, error} for a source that does not parse. */
export function javascriptRawFacts({ file, text, router = false, test = false }) {
  const facts = emptyRawFacts(file);
  if (file.endsWith(".css")) {
    if (!test) facts.drawing = cssDrawing(text, 0, "");
    return facts;
  }
  if (file.endsWith(".html")) {
    if (!test) facts.drawing = htmlDrawing(text);
    return facts;
  }
  const comments = [];
  let tree;
  try {
    tree = parse(text, { ecmaVersion: "latest", sourceType: "module", locations: true, allowHashBang: true, onComment: comments });
  } catch (error) {
    return { file, error: error.message };
  }
  if (test) {
    for (const { type, value } of comments) {
      const declaration = type === "Line" ? /^\s*contract:\s*(.*)$/.exec(value) : null;
      if (declaration) facts.contracts.push(...declaration[1].split(",").map((id) => id.trim()).filter(Boolean));
    }
  }
  // The strings that a name stands for in this source: a const bound to a string or to an array of strings, and the variable of a
  // for-of over such an array, so that a listener or a request named through a constant or a loop counts as the literal does.
  const bound = new Map();
  walk(tree, (node) => {
    if (node.type === "VariableDeclarator" && node.id.type === "Identifier" && node.init) {
      const value = stringOf(node.init);
      const items = node.init.type === "ArrayExpression" ? node.init.elements.map(stringOf) : null;
      if (value !== null) bound.set(node.id.name, [value]);
      else if (items && items.length > 0 && items.every((item) => item !== null)) bound.set(node.id.name, items);
    }
  });
  const loopStrings = (loop) => {
    if (loop.right.type === "ArrayExpression") {
      const items = loop.right.elements.map(stringOf);
      return items.every((item) => item !== null) ? items : [];
    }
    return loop.right.type === "Identifier" ? bound.get(loop.right.name) ?? [] : [];
  };
  const stringsOf = (node, ancestors) => {
    const value = stringOf(node);
    if (value !== null) return [value];
    if (node?.type !== "Identifier") return [];
    const loop = ancestors.findLast((item) => item.type === "ForOfStatement" && item.left.type === "VariableDeclaration"
      && item.left.declarations[0]?.id.type === "Identifier" && item.left.declarations[0].id.name === node.name);
    return loop ? loopStrings(loop) : bound.get(node.name) ?? [];
  };
  walk(tree, (node, ancestors) => {
    if (test) {
      if (node.type === "Literal" && typeof node.value === "string") facts.strings.push(node.value);
      if (node.type === "TemplateElement" && typeof node.value?.cooked === "string") facts.strings.push(node.value.cooked);
      return;
    }
    if (router && node.type === "SwitchStatement" && isNamed(node.discriminant, "command")) {
      const run = ancestors.findLast((item) => /Function/.test(item.type));
      if (run?.id?.name === "run" && run.params[0]?.type === "Identifier" && run.params[0].name === "command") {
        let pending = [];
        for (const branch of node.cases) {
          const name = stringOf(branch.test);
          if (name === null) { pending = []; continue; }
          pending.push(name);
          if (branch.consequent.length === 0) continue;
          const refuses = branch.consequent.length === 1 && branch.consequent[0].type === "ThrowStatement";
          (refuses ? facts.refused : facts.routed).push(...pending);
          pending = [];
        }
      }
    }
    if (node.type === "CallExpression") {
      const callee = unchain(node.callee);
      const first = stringsOf(node.arguments[0], ancestors);
      const name = callee.type === "Identifier" ? callee.name : propertyName(callee);
      if ((name === "on" && callee.type === "MemberExpression") || (name === "listen" && callee.type === "Identifier")) facts.hostEvents.push(...first);
      if (name === "method" && callee.type === "MemberExpression" && isNamed(callee.object, "registry")) facts.requests.push(...first);
      const where = enclosingFunction(ancestors);
      if ((name === "createElement" || name === "createElementNS") && where !== "element") facts.drawing.push({ where, call: name, line: node.loc.start.line });
      if (callee.type === "Identifier" && name === "element" && !shadowsHelper(ancestors)) facts.drawing.push({ where, call: name, line: node.loc.start.line });
      if (name === "setProperty" && propertyName(callee.object) === "style") facts.drawing.push({ where, call: "style.setProperty", line: node.loc.start.line });
      if (name === "setAttribute" && stringOf(node.arguments[0]) === "style") facts.drawing.push({ where, call: "style-attribute", line: node.loc.start.line });
    }
    if (node.type === "AssignmentExpression" && unchain(node.left).type === "MemberExpression") {
      const target = unchain(node.left);
      if (propertyName(target.object) === "style" || propertyName(target) === "cssText") {
        facts.drawing.push({ where: enclosingFunction(ancestors), call: "style-assignment", line: node.loc.start.line });
      }
    }
    const cssText = node.type === "TemplateLiteral" ? node.quasis.map((quasi) => quasi.value.cooked ?? "").join("0") : node.type === "Literal" && typeof node.value === "string" ? node.value : null;
    if (cssText !== null && CSS_TEXT.test(cssText) && ancestors.at(-1)?.type !== "TemplateLiteral") {
      facts.drawing.push(...cssDrawing(cssText, node.loc.start.line - 1, `${enclosingFunction(ancestors)} `).map((site) => ({ ...site, call: `${site.call}-in-js` })));
    }
    if (node.type === "BinaryExpression" && ["===", "!==", "==", "!="].includes(node.operator)) {
      for (const [side, other] of [[node.left, node.right], [node.right, node.left]]) {
        const value = stringOf(other);
        if (value === null) continue;
        if (propertyName(side) === "event") facts.sidecarEvents.push(value);
        if (isNamed(side, "method") && DOTTED.test(value)) facts.requests.push(value);
      }
    }
    if (node.type === "MemberExpression" && isNamed(node.object, "manifest") && unchain(node.object).type === "Identifier") {
      const member = propertyName(node);
      if (member) facts.members.push(member);
    }
    if (node.type === "MemberExpression" && isNamed(node.object, "exposes")) {
      const member = propertyName(node);
      if (member) facts.members.push(`exposes.${member}`);
    }
  });
  return facts;
}
