#!/usr/bin/env node
// The loose hand rules of the workbench stylesheets: the rules that no part of the inventory names (F1987-27.90). Each rule is classified
// into exactly one class by its selectors, the first that applies in this order:
//   dead      a class or an id that the rule requires is named by no page code, so no element carries it;
//   base      the rule names no class or id (html, body, :root, *, element selectors): a global rule with no part;
//   override  the rule names a class that a generated block of a spec part defines: it belongs in that part's look, state or modifier;
//   holder    page code builds the element by hand and no part generates it: it needs an inventory part and a spec component.
// The page code is the workbench and plugin kit sources (JS, MJS and HTML outside the tests), which name the classes of the elements.
// A class that a dynamic prefix builds (`bar-tab__${kind}`) counts as named.
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { blocksOf, FAMILIES } from "./generate-components.mjs";
import { INVENTORY, unplacedRules } from "./component-coverage.mjs";

const ROOT = fileURLToPath(new URL("../", import.meta.url));
const CODE_DIRS = Object.freeze(["packages/workbench", "packages/plugin-api"]);
const CODE_EXTENSIONS = /\.(m?js|html)$/;
const SKIPPED = new Set(["test", "node_modules", "dist"]);

const escape = (text) => text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");

/** The selectors of a selector list, split at the commas outside parentheses and brackets. */
export function selectorsOf(head) {
  const out = [];
  let depth = 0;
  let start = 0;
  for (let at = 0; at < head.length; at += 1) {
    const ch = head[at];
    if (ch === "(" || ch === "[") depth += 1;
    else if (ch === ")" || ch === "]") depth -= 1;
    else if (ch === "," && depth === 0) {
      out.push(head.slice(start, at).trim());
      start = at + 1;
    }
  }
  out.push(head.slice(start).trim());
  return out.filter((selector) => selector !== "");
}

/** The class and id names of a selector, each once, in the order of the selector; attribute values are no names. */
export function namesOf(selector) {
  const plain = selector.replace(/\[[^\]]*\]/g, "");
  const names = [...plain.matchAll(/[.#](-?[_a-zA-Z][\w-]*)/g)].map((match) => match[0]);
  return [...new Set(names)];
}

/** The names that a selector requires: those outside the negations and the alternatives of :not, :is, :where and :has. */
export function requiredNamesOf(selector) {
  let plain = selector.replace(/\[[^\]]*\]/g, "");
  let before;
  do {
    before = plain;
    plain = plain.replace(/:(?:not|is|where|has)\([^()]*\)/g, " ");
  } while (plain !== before);
  return namesOf(plain);
}

/** Whether page code names the class or id: its complete name, or a prefix of it that ends at a separator and is followed by a quote or ${. */
function namedIn(code, name) {
  const bare = name.slice(1);
  const token = (text) => new RegExp(`(?<![\\w-])${escape(text)}(?![\\w-])`).test(code);
  if (token(bare)) return true;
  for (let at = 1; at < bare.length; at += 1) {
    if (!/[-_]/.test(bare[at - 1])) continue;
    const prefix = bare.slice(0, at);
    if (new RegExp(`(?<![\\w-])${escape(prefix)}(?=["'\`$])`).test(code)) return true;
  }
  return false;
}

/**
 * The classes and ids that each generated block of the stylesheets defines, as a map from the bare name (without its . or #) to the
 * component that owns the block. files gives {path, text} of each stylesheet.
 */
export function generatedNames(files) {
  const owners = new Map();
  for (const { path, text } of files) {
    for (const [component, block] of blocksOf(text, path)) {
      const lines = text.split("\n").slice(block.start, block.end + 1).join("\n");
      for (const name of namesOf(lines)) if (!owners.has(name.slice(1))) owners.set(name.slice(1), component);
    }
  }
  return owners;
}

/**
 * The class of one selector, with the target part for an override: {class, target}. code is the text of the page code, generated maps
 * each name of a generated block to its component.
 */
export function classOfSelector(selector, { code, generated }) {
  const names = namesOf(selector);
  const required = requiredNamesOf(selector);
  // A name of a generated block is named too: the generator writes the element that carries it with the block.
  const named = (name) => generated.has(name.slice(1)) || namedIn(code, name);
  if (required.some((name) => !named(name))) return { class: "dead" };
  if (names.length === 0) return { class: "base" };
  const owned = names.find((name) => generated.has(name.slice(1)));
  if (owned !== undefined) return { class: "override", target: generated.get(owned.slice(1)) };
  if (names.some(named)) return { class: "holder" };
  return { class: "base" };
}

const PRECEDENCE = Object.freeze(["override", "holder", "base", "dead"]);

/**
 * Classifies each loose rule (as unplacedRules gives it: file, line, selector, head, body) into one class. A rule with several selectors
 * takes the class of its selectors that are not dead, the first of the precedence override, holder, base; a rule whose selectors are all
 * dead is dead. Returns the rules with class, target (the component of an override), and names (the names of its selectors).
 */
export function classifyRules(rules, { code, generated }) {
  return rules.map((rule) => {
    const selectors = selectorsOf(rule.head ?? rule.selector);
    const parts = selectors.map((selector) => ({ selector, ...classOfSelector(selector, { code, generated }) }));
    const live = parts.filter((part) => part.class !== "dead");
    const best = PRECEDENCE.find((klass) => live.some((part) => part.class === klass)) ?? "dead";
    const pick = live.find((part) => part.class === best) ?? parts[0];
    return { ...rule, class: best, target: pick.target ?? null, names: namesOf(rule.head ?? rule.selector) };
  });
}

/** The text of the page code: the JS, MJS and HTML sources of the code directories, without the tests. */
export function codeOf(root = ROOT) {
  const out = [];
  const walk = (dir) => {
    for (const entry of readdirSync(join(root, dir), { withFileTypes: true })) {
      if (SKIPPED.has(entry.name)) continue;
      const path = `${dir}/${entry.name}`;
      if (entry.isDirectory()) walk(path);
      else if (CODE_EXTENSIONS.test(entry.name)) out.push(readFileSync(join(root, path), "utf8"));
    }
  };
  for (const dir of CODE_DIRS) walk(dir);
  return out.join("\n");
}

/** The stylesheets of the families, each as {path, text}. */
export function stylesheetsOf(root = ROOT) {
  const paths = [...new Set(Object.values(FAMILIES).map((family) => family?.css).filter((path) => typeof path === "string"))];
  return paths.map((path) => ({ path, text: readFileSync(join(root, path), "utf8") }));
}

/** The classified loose rules of the repository, with the page code and the generated names of its stylesheets. */
export function repositoryLooseRules(root = ROOT) {
  const files = stylesheetsOf(root);
  const rules = unplacedRules();
  return classifyRules(rules, { code: codeOf(root), generated: generatedNames(files) });
}

/** The row of the report of a classified rule: its class, the inventory part of an override, and the draft status of its target. */
export function reportRow(rule, inventory) {
  const part = rule.class === "override" ? inventory.parts.find((each) => each.spec === rule.target) : undefined;
  const status = { dead: "-", base: "-", override: "generated", holder: "new part" }[rule.class];
  return { rule: rule.selector, at: `${rule.file}:${rule.line}`, class: rule.class, target: part?.name ?? rule.target ?? "-", status };
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const inventory = JSON.parse(readFileSync(join(ROOT, INVENTORY), "utf8"));
  const [mode] = process.argv.slice(2);
  if (mode !== "--report") {
    console.error("usage: node scripts/loose-rules.mjs --report");
    process.exit(2);
  }
  const rows = repositoryLooseRules().map((rule) => reportRow(rule, inventory));
  const width = (key) => Math.max(key.length, ...rows.map((row) => String(row[key]).length));
  const columns = ["rule", "at", "class", "target", "status"];
  const widths = Object.fromEntries(columns.map((key) => [key, width(key)]));
  console.log(columns.map((key) => key.padEnd(widths[key])).join("  "));
  for (const row of rows) console.log(columns.map((key) => String(row[key]).padEnd(widths[key])).join("  "));
  const counts = Object.fromEntries(["dead", "override", "holder", "base"].map((klass) => [klass, rows.filter((row) => row.class === klass).length]));
  console.log(`${rows.length} loose hand rules: ${Object.entries(counts).map(([klass, count]) => `${klass} ${count}`).join(", ")}`);
}
