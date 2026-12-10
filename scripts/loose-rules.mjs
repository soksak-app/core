#!/usr/bin/env node
// The loose hand rules of the workbench stylesheets: the rules that no part of the inventory names (F1987-27.90). Each rule is classified
// into exactly one class by its selectors, the first that applies in this order:
//   dead      a class or an id that the rule requires is named by no page code, and no element of the recorded page cases carries it
//             (scripts/page-dom.mjs reads them), so no element can match the rule;
//   base      the rule names no class or id (html, body, :root, *, element selectors): a global rule with no part;
//   holder    page code builds the element by hand: the rule belongs to a part of the inventory that the page draws by hand, or to a
//             part that does not exist yet, which needs the inventory part and a spec component;
//   override  a generated block of a spec part draws the element the rule names, or the holder of it: the rule belongs in the look,
//             the state or the modifier of that component.
// The element a rule draws is the subject of its selector, else the nearest compound above it that names a class. The page code is the
// workbench and plugin kit sources (JS, MJS and HTML outside the tests), which name the classes of the elements; a class that a dynamic
// prefix builds (`bar-tab__${kind}`) counts as named. The report and an apply read the record of the page cases:
//   node scripts/loose-rules.mjs --record            runs the tests that play a case and writes build/loose-rules/page-dom.json
//   node scripts/loose-rules.mjs --report            the table of the loose rules; writes nothing
//   node scripts/loose-rules.mjs --apply dead [--dry] removes the dead rules when the oracle finds that the page draws the same
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { DECLARATION, FAMILIES, TARGETS, blocksOf, readFamilies, readSpec, repositorySpec, specFile } from "./generate-components.mjs";
import { INVENTORY, coverage, unplacedRules } from "./component-coverage.mjs";
import { baseClassOf, convertClass, creatorsOf, cssRules, groupOf, lookOf, missingOf, pageSources, sortHandParts } from "./spec-from-page.mjs";
import { capturePageDom, elementKey, filesOf, indexSelectors, matchesOf, selectorTable } from "./page-dom.mjs";
import { elementsOf } from "./page-element.mjs";
import { cascadeOf, compoundsOf, declarationsOf, differences, hasState, simpleOf, specificity, splitTop } from "./style-oracle.mjs";

const ROOT = fileURLToPath(new URL("../", import.meta.url));
const CODE_DIRS = Object.freeze(["packages/workbench", "packages/plugin-api"]);
const CODE_EXTENSIONS = /\.(m?js|html)$/;
const SKIPPED = new Set(["test", "node_modules", "dist"]);
/** The record of the elements of the recorded page cases, which --report and an apply read; SOK_LOOSE_RULES_RECORD names another. */
export const RECORD = join(ROOT, "build/loose-rules/page-dom.json");
/** The family of the draft of a class that no part names, by the stylesheet that holds its rule. */
const FAMILY_OF_SHEET = Object.freeze({ "settings.css": "settings", "home.css": "home" });

const escape = (text) => text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");

/** The class and id names of a selector, each once, in the order of the selector; attribute values are no names. */
export function namesOf(selector) {
  const plain = selector.replace(/\[[^\]]*\]/g, "");
  const names = [...plain.matchAll(/[.#](-?[_a-zA-Z][\w-]*)/g)].map((match) => match[0]);
  return [...new Set(names)];
}

/**
 * The names that a selector requires: those outside the negations and the alternatives of :not, :is and :where. The names in :has()
 * stay: an element matches only while a descendant carries one of them.
 */
export function requiredNamesOf(selector) {
  let plain = selector.replace(/\[[^\]]*\]/g, "");
  let before;
  do {
    before = plain;
    plain = plain.replace(/:(?:not|is|where)\([^()]*\)/g, " ");
  } while (plain !== before);
  return namesOf(plain);
}

/**
 * Whether page code names the class or id by its complete name, or, when dynamic is set, by a prefix of it that ends at a separator
 * and is followed by a quote or ${: a builder of ids and of classes names many a class it never builds, so the prefix counts only
 * when no record of the page cases tells which classes the elements carry.
 */
function namedIn(code, name, dynamic) {
  const bare = name.slice(1);
  const token = (text) => new RegExp(`(?<![\\w-])${escape(text)}(?![\\w-])`).test(code);
  if (token(bare)) return true;
  if (!dynamic) return false;
  for (let at = 1; at < bare.length; at += 1) {
    if (!/[-_]/.test(bare[at - 1])) continue;
    const prefix = bare.slice(0, at);
    if (new RegExp(`(?<![\\w-])${escape(prefix)}(?=["'\`$])`).test(code)) return true;
  }
  return false;
}

/**
 * The classes that the generated blocks of the stylesheets name, as a map from the bare name to the component whose block names it:
 * a class that the subject of a rule of a block carries comes first, then a class that a block names elsewhere in a selector.
 * files gives {path, text} of each stylesheet.
 */
export function generatedNames(files) {
  const owners = new Map();
  const subjects = new Map();
  for (const { path, text } of files) {
    for (const { component, block } of blocks(text, path)) {
      for (const name of namesOf(block)) if (!owners.has(name.slice(1))) owners.set(name.slice(1), component);
      for (const { selectors } of cssRules(block)) {
        for (const selector of selectors) {
          for (const { kind, name } of simpleOf(compoundsOf(selector).at(-1))) {
            if (kind === "class" && !subjects.has(name)) subjects.set(name, component);
          }
        }
      }
    }
  }
  return new Map([...owners, ...subjects]);
}

/** The generated blocks of a stylesheet as {component, block} with the text of the block in the place of its lines. */
function blocks(text, path) {
  const lines = text.split("\n");
  return [...blocksOf(text, path)].map(([component, block]) => ({ component, block: lines.slice(block.start, block.end + 1).join("\n") }));
}

/**
 * The names of the element a selector draws: the classes of its subject, else those of the nearest compound above it that names a
 * class; the ids of the selector when it names no class.
 */
export function subjectClassesOf(selector) {
  const compounds = compoundsOf(selector);
  const classesOf = (compound) => simpleOf(compound).filter(({ kind }) => kind === "class").map(({ name }) => name);
  const classes = [compounds.at(-1), ...compounds.slice(0, -1).reverse()].flatMap(classesOf);
  return classes.length > 0 ? classes : namesOf(selector).filter((name) => name.startsWith("#")).map((name) => name.slice(1));
}

/**
 * The class of one selector, with what it targets: {class, target, subject}. target is the component of an override, the part of the
 * inventory of a holder, or null for a base rule and for a holder that needs a part; subject is the class of the element the rule
 * draws. The world is {code, generated, carried, creators, parts, hand}: the page code, the classes of the generated blocks, the
 * classes the elements of the page cases carry (null without a record), the page functions that create an element of a class, the
 * parts of the inventory and, when known, the names of those the page draws by hand.
 */
export function classOfSelector(selector, world) {
  const names = namesOf(selector);
  const missing = requiredNamesOf(selector).find((name) => !namedBy(world, name));
  if (missing !== undefined) return { class: "dead", target: null, subject: null, why: `${missing} is named by no page code and no element of the page cases carries it` };
  if (names.length === 0) return { class: "base", target: null, subject: null, why: "the rule names no class or id" };
  const subjects = subjectClassesOf(selector);
  for (const cls of subjects) {
    // Page code that builds the element by hand draws it, whatever a generated block writes for the class elsewhere.
    const part = handPartOf(cls, world);
    if (part !== undefined) return { class: "holder", target: part, subject: subjects[0], why: part === null ? `page code builds .${cls} by hand and no part of the inventory names it` : `page code builds .${cls} by hand: the part ${part}` };
    if (world.generated.has(cls)) return { class: "override", target: world.generated.get(cls), subject: subjects[0], why: `${world.generated.get(cls)} of the spec generates .${cls}` };
  }
  return { class: "holder", target: null, subject: subjects[0], why: `an element of the page cases carries .${subjects[0]} and neither the spec nor a part of the inventory names who draws it` };
}

/**
 * Whether a class or an id of a selector is alive: a generated block names it, the page code names it, a page function creates an
 * element of it, or an element of the page cases carries it. Without a record (carried is null) a dynamic prefix of the page code
 * names a class too; with one, the elements that carry a class are the record's.
 */
const namedBy = (world, name) => world.generated.has(name.slice(1)) || (world.carried ?? new Set()).has(name.slice(1)) || namedIn(world.code, name, world.carried === null)
  || (name.startsWith(".") && world.creators(name.slice(1)).length > 0);

/**
 * The part of the inventory that draws a class by hand on the page: the part whose page place is a function that creates an element
 * of the class, else the part whose first page class it is; undefined when the page does not draw the class by hand, null when it
 * does and no part of the inventory names it.
 */
function handPartOf(cls, world) {
  const creators = world.creators(cls);
  const places = new Set(creators);
  const byCreator = world.parts.find((part) => (part.page ?? []).some(({ file, symbol }) => file.endsWith(".js") && places.has(`${file}:${symbol}`)));
  // A part that names the class and draws it by hand on the page; a part the page draws from the spec does not.
  const byClass = world.parts.find((part) => baseClassOf(part) === cls && (world.hand === null || world.hand.has(part.name)));
  if (byCreator !== undefined) return byCreator.name;
  if (creators.length > 0) return null;
  return byClass === undefined ? undefined : byClass.name;
}

const PRECEDENCE = Object.freeze(["override", "holder", "base", "dead"]);

/**
 * Classifies each loose rule (as unplacedRules gives it: file, line, selector, head, body) into one class. A rule with several selectors
 * takes the class of its selectors that are not dead, the first of the precedence override, holder, base; a rule whose selectors are
 * all dead is dead. Returns the rules with class, target, subject and why.
 */
export function classifyRules(rules, world) {
  return rules.map((rule) => {
    const head = rule.head ?? rule.selector;
    const parts = splitTop(head, ",").map((selector) => ({ selector, ...classOfSelector(selector, world) }));
    const live = parts.filter((part) => part.class !== "dead");
    const best = PRECEDENCE.find((klass) => live.some((part) => part.class === klass)) ?? "dead";
    return { ...rule, class: best, selectors: splitTop(head, ","), ...((live.find((part) => part.class === best) ?? parts[0])) };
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

/** The page that links the stylesheets of the workbench, whose order is the order of their cascade. */
const PAGE = "packages/workbench/index.html";

/**
 * The stylesheets of the families, each as {path, text}, in the order the page links them, so a later sheet wins a rule of the same
 * specificity as in the window; a sheet that the page links not, as room.css of the plugin kit, stands after them (F1987-56.01).
 */
export function stylesheetsOf(root = ROOT) {
  const paths = [...new Set(Object.values(FAMILIES).map((family) => family?.css).filter((path) => typeof path === "string"))];
  const linked = [...readFileSync(join(root, PAGE), "utf8").matchAll(/<link rel="stylesheet" href="\.\/([^"]+)">/g)].map((match) => `packages/workbench/${match[1]}`);
  const at = (path) => (linked.includes(path) ? linked.indexOf(path) : linked.length);
  return paths.map((path, index) => ({ path, index })).sort((a, b) => at(a.path) - at(b.path) || a.index - b.index)
    .map(({ path }) => ({ path, text: readFileSync(join(root, path), "utf8") }));
}

/** The selector texts of the stylesheets, each once: the selectors of their rules in the order of the sheets. */
export function sheetSelectors(files = stylesheetsOf()) {
  return files.flatMap(({ text }) => cssRules(text).flatMap(({ selectors }) => selectors.flatMap((list) => splitTop(list, ",").map((selector) => selector.replace(/\s+/g, " ")))));
}

/**
 * The record of the elements of the recorded page cases as the repository holds it, or null when there is none or the page sources
 * changed since it was taken: the classes its elements carry are then those of another page. path names the record.
 */
export function readRecord(path = process.env.SOK_LOOSE_RULES_RECORD ?? RECORD) {
  let record;
  try {
    record = JSON.parse(readFileSync(path, "utf8"));
  } catch {
    return null;
  }
  return record.sources !== undefined && record.sources !== pageSourcesHash() ? null : record;
}

/** The hash of the page sources and of the tests that play a case: what a record depends on. */
export function pageSourcesHash(root = ROOT) {
  return createHash("sha256").update(filesOf("packages/workbench", root)
    .filter((file) => /\.(m?js|css|html)$/.test(file))
    .map((file) => `${file}\n${readFileSync(join(root, file), "utf8")}`).join("\n")).digest("hex");
}

/**
 * What the classification reads of the repository: {code, generated, carried, creators, parts}. record is the record of the page
 * cases or null; creators names, for a class, the page functions that create an element of it as file:symbol, outside the
 * generated blocks of the page code.
 */
export function worldOf(root = ROOT, record = null) {
  const read = (path) => readFileSync(join(root, path), "utf8");
  const { listing, code } = pageSources(read);
  const cache = new Map();
  return {
    code: codeOf(root),
    generated: generatedNames(stylesheetsOf(root)),
    carried: record === null ? null : new Set(record.classes ?? []),
    creators(cls) {
      if (!cache.has(cls)) cache.set(cls, creatorsOf(cls, code).map(({ file, fn }) => `${file}:${fn}`));
      return cache.get(cls);
    },
    parts: listing.parts,
    hand: new Set(coverage(listing, read).filter((state) => state.hosts.page === "hand").map((state) => state.name)),
  };
}

// ---- the draft status ---------------------------------------------------------------------------------------------------------------

let componentsByName = null;
let handDrafts = null;
const classDrafts = new Map();

/** The component of the spec of a name, or undefined. */
export function componentOf(name) {
  if (componentsByName === null) componentsByName = new Map(repositorySpec().map((component) => [component.name, component]));
  return componentsByName.get(name);
}

/** The draft of a part the page draws by hand, as scripts/spec-from-page.mjs sorts it: {name, family, group, missing} or null. */
export function handDraftOf(name) {
  if (handDrafts === null) handDrafts = new Map(sortHandParts().map((part) => [part.name, part]));
  return handDrafts.get(name) ?? null;
}

/** The draft of a class that no part names, for the rule of a holder: {group, missing}. */
export function classDraftOf(cls, family) {
  const key = `${family}:${cls}`;
  if (!classDrafts.has(key)) {
    const { todo } = convertClass(cls, family);
    classDrafts.set(key, { group: groupOf(todo), missing: missingOf(todo) });
  }
  return classDrafts.get(key);
}

/**
 * Where an override rule goes in its component and what it waits for: {todo, into, look}, as the converter writes it. into is {place:
 * "look"} for a rule of the class alone, {place: "state", name} for a rule of a state the component has and {place: "modifier", name}
 * for one of its modifiers, else null: a rule of a state or a modifier the component lacks, of a pseudo element, or under a holder or a
 * context is a todo of its own. look is what the declarations give for the kind of the component. A rule of several selectors moves
 * by the first that names the class of the component.
 */
export function overrideMove(rule, component, world = {}) {
  const decls = cssRules(`.x{${rule.body}}`)[0].decls;
  const written = decls.map(([property, value]) => `${property}: ${value}`).join("; ");
  const base = component.targets.page.class;
  const own = rule.selectors.filter((selector) => subjectClassesOf(selector).some((cls) => cls === base || cls.startsWith(`${base}--`)));
  const selector = own[0] ?? rule.selectors[0];
  const compounds = compoundsOf(selector);
  const simple = simpleOf(compounds.at(-1));
  const modifier = simple.filter(({ kind }) => kind === "class").map(({ name }) => name).find((name) => name.startsWith(`${base}--`));
  if (simple.some(({ kind }) => kind === "pseudoElement")) return { todo: [{ kind: "generator", where: selector, what: "pseudo element", why: "a part drawn by a pseudo element of a rule, which no part kind draws" }], into: null, look: {} };
  if (modifier !== undefined) {
    const name = modifier.slice(base.length + 2).replace(/-([a-z0-9])/g, (_, letter) => letter.toUpperCase());
    const held = (component.modifiers ?? []).find((each) => each.modifier === name);
    const { look, todo } = lookOf(decls, component.parts.kind, selector);
    return held === undefined
      ? { todo: [{ kind: "generator", where: selector, what: `modifier ${name}`, why: `the component has no modifier ${name}` }], into: null, look: {} }
      : { todo, into: { place: "modifier", name }, look };
  }
  // A rule that hides the part while the caller sets its hidden attribute is the look hidden of a row or a button, which the
  // generator writes as the same rule (F1987-45.34).
  const hiddenOnly = simple.length === 2 && simple[0].kind === "class" && simple[0].name === base && simple[1].kind === "attr" && simple[1].name === "hidden"
    && compounds.at(-1).slice(simple[1].start, simple[1].end) === "[hidden]";
  if (compounds.length === 1 && hiddenOnly && ["row", "button"].includes(component.parts.kind)) {
    if (decls.length === 1 && decls[0][0] === "display" && decls[0][1] === "none") return { todo: [], into: { place: "look" }, look: { hidden: true } };
  }
  if (simple.some(({ kind }) => ["pseudo", "attr"].includes(kind))) {
    const known = (component.states ?? []).map(({ state }) => state);
    // A rule of a state the component has is the look of that state.
    if (simple.every(({ kind, name }) => kind === "class" || (kind === "pseudo" && known.includes(name)))) {
      const { look, todo } = lookOf(decls, component.parts.kind, selector);
      return { todo, into: { place: "state", name: simple.find(({ kind }) => kind === "pseudo").name }, look };
    }
    return { todo: [{ kind: "state", where: selector, what: written, why: "a state rule; the spec needs its flag and state" }], into: null, look: {} };
  }
  if (compounds.length > 1) {
    const held = holderMoveOf(selector, compounds, simple, base, decls, component, world);
    if (held !== null) return held;
    return { todo: [{ kind: "conditional", where: selector, what: written, why: "a rule of a holder, a descendant or a media query" }], into: null, look: {} };
  }
  const { look, todo } = lookOf(decls, component.parts.kind, selector);
  return { todo, into: { place: "look" }, look };
}

/** The holder of a page class: the component of the spec whose page class it is, else undefined. */
const componentOfClass = (cls, world) => {
  const components = world.components ?? repositorySpec();
  return components.find((each) => each.targets?.page?.class === cls);
};

/**
 * The move of a rule under one holder into a holder entry of its component (F1987-45.34), or null when the rule is no such rule: the
 * selector is two compounds, the holder and the part, joined by a child or a descendant combinator; the part is the class of the
 * component alone; the holder is the class of a component of the spec with at most one condition, a data attribute of a choice or a
 * flag of it, or a hover or focus within. The look is what the declarations give for the kind of the component.
 */
function holderMoveOf(selector, compounds, simple, base, decls, component, world) {
  if (compounds.length !== 2 || simple.length !== 1 || simple[0].kind !== "class" || simple[0].name !== base) return null;
  const between = selector.slice(selector.indexOf(compounds[0]) + compounds[0].length, selector.lastIndexOf(compounds[1])).trim();
  if (between === "+") return siblingMoveOf(selector, compounds, decls, component, world);
  if (between !== "" && between !== ">") return null;
  const outer = simpleOf(compounds[0]);
  const classes = outer.filter(({ kind }) => kind === "class");
  if (classes.length !== 1 || outer.some(({ kind }) => !["class", "attr", "pseudo"].includes(kind))) return null;
  const holder = componentOfClass(classes[0].name, world);
  if (holder === undefined || holder.name === component.name) return null;
  const conditions = outer.filter(({ kind }) => kind !== "class");
  if (conditions.length > 1) return null;
  const entry = { holder: holder.name };
  if (conditions.length === 1) {
    const [condition] = conditions;
    if (condition.kind === "pseudo" && condition.name === "hover") entry.flag = "hover";
    else if (condition.kind === "pseudo" && condition.name === "focus-within") entry.flag = "focus";
    else if (condition.kind === "attr") {
      const text = compounds[0].slice(condition.start, condition.end);
      const match = /^\[data-([a-z][a-z0-9-]*)(?:=(?:"([^"]*)"|([\w-]+)))?\]$/.exec(text);
      if (match === null) return null;
      entry.flag = match[1].replace(/-([a-z0-9])/g, (_, letter) => letter.toUpperCase());
      const value = match[2] ?? match[3];
      if (value !== undefined) entry.value = value;
    } else return null;
  }
  if (between === ">") entry.direct = true;
  const { look, todo } = lookOf(decls, component.parts.kind, selector);
  return { todo, into: { place: "holder", holder: holder.name, entry }, look };
}

/**
 * The move of a rule of a part directly after a shown sibling, `.<sibling>:not([hidden]) + .<part>`, into a holder entry after: true of
 * its component (F1987-46.2), or null: the sibling is the class of another component of the spec, shown, as the generator writes it.
 */
function siblingMoveOf(selector, compounds, decls, component, world) {
  const outer = simpleOf(compounds[0]);
  if (outer.length !== 2 || outer[0].kind !== "class" || outer[1].kind !== "pseudo" || outer[1].name !== "not" || outer[1].arg !== "[hidden]") return null;
  const sibling = componentOfClass(outer[0].name, world);
  if (sibling === undefined || sibling.name === component.name) return null;
  const { look, todo } = lookOf(decls, component.parts.kind, selector);
  return { todo, into: { place: "holder", holder: sibling.name, entry: { holder: sibling.name, after: true } }, look };
}

/** What the move of an override rule waits for: the todo of overrideMove. */
export function overrideTodo(rule, component) {
  return overrideMove(rule, component).todo;
}

/**
 * The draft status of a rule in its target: A its declarations are look fields, B only gestures and states wait, C a field the
 * generator lacks first, with missing, what it waits for. "-" for a dead rule and "base" for a base rule. The world gives the
 * component of an override, the draft of a part drawn by hand and the draft of a class no part names.
 */
export function statusOf(rule, world = {}) {
  if (rule.class === "dead") return { status: "-", missing: [] };
  if (rule.class === "base") return { status: "base", missing: [] };
  if (rule.class === "holder") {
    const draft = rule.target === null
      ? (world.classDraftOf ?? classDraftOf)(rule.subject, FAMILY_OF_SHEET[rule.file.split("/").at(-1)] ?? "menu")
      : (world.handDraftOf ?? handDraftOf)(rule.target);
    return draft === null ? { status: "no draft", missing: [] } : { status: draft.group, missing: draft.missing ?? [] };
  }
  const component = (world.componentOf ?? componentOf)(rule.target);
  const { todo, into, look } = overrideMove(rule, component);
  // The reader of the generator reads the look with the fields of the move: a field it refuses waits for a generator key.
  if (todo.length === 0 && into !== null) {
    const raw = (world.rawOf ?? rawComponentOf)(rule.target);
    try {
      readSpec({ components: [mergedComponent(raw, into, look)] }, (world.declaration ?? declarationOf()));
    } catch (error) {
      todo.push({ kind: "generator", where: specFile(raw.family), what: "readSpec", why: error.message.replace(/^[^:]*: component \w+: /, "") });
    }
  }
  return { status: groupOf(todo), missing: missingOf(todo) };
}

let declarationValue = null;
/** The declaration of the workbench as the generator reads it. */
export function declarationOf() {
  if (declarationValue === null) declarationValue = JSON.parse(readFileSync(join(ROOT, DECLARATION), "utf8"));
  return declarationValue;
}

const rawComponents = new Map();
/** The component of the spec files as it is written, before the reader of the generator reads it. */
export function rawComponentOf(name, spec = specOf()) {
  const texts = [...(spec instanceof Map ? spec.values() : Object.values(spec))];
  const key = `${name}\n${texts.join("\n")}`;
  if (!rawComponents.has(key)) {
    const found = texts.map((text) => JSON.parse(text)).flatMap((file) => file.components).find((component) => component.name === name);
    if (found === undefined) throw new Error(`no spec file holds the component ${name}`);
    rawComponents.set(key, structuredClone(found));
  }
  return structuredClone(rawComponents.get(key));
}

/** The files of the spec as the repository holds them: path → text. */
export function specOf(root = ROOT) {
  return Object.fromEntries(readdirSync(join(root, "docs/spec/components")).filter((name) => name.endsWith(".json")).map((name) => [`docs/spec/components/${name}`, readFileSync(join(root, "docs/spec/components", name), "utf8")]));
}

/** The component with the look of a move written into its place: the look, a state or a modifier. */
export function mergedComponent(raw, into, look) {
  const component = structuredClone(raw);
  // A move under a holder adds a holder entry of its condition, or draws its look into the entry of the same condition (F1987-45.34).
  if (into.place === "holder") {
    const same = (each) => each.holder === into.entry.holder && each.flag === into.entry.flag && each.value === into.entry.value && each.direct === into.entry.direct
      && each.after === into.entry.after;
    component.holders = [...(component.holders ?? [])];
    const held = component.holders.find(same);
    if (held === undefined) component.holders.push({ ...into.entry, look: { ...look } });
    else Object.assign(held.look, look);
    return component;
  }
  const place = into.place === "look" ? component.look
    : (into.place === "state" ? component.states : component.modifiers).find((each) => each[into.place] === into.name).look;
  Object.assign(place, look);
  return component;
}

/**
 * The JSON value at a position of a text with the span of each of its parts: an object names its members with the span of each key
 * and value, an array its items. The spans let a change rewrite one value and keep every other byte.
 */
function jsonNode(text, at) {
  const skip = (from) => { let i = from; while (/\s/.test(text[i] ?? "")) i += 1; return i; };
  const start = skip(at);
  const head = text[start];
  if (head === "{" || head === "[") {
    const node = { start, end: 0, kind: head === "{" ? "object" : "array", members: [], items: [] };
    let i = skip(start + 1);
    if (text[i] === (head === "{" ? "}" : "]")) { node.end = i + 1; return node; }
    for (;;) {
      if (head === "{") {
        const key = jsonNode(text, i);
        const colon = skip(key.end);
        const value = jsonNode(text, colon + 1);
        node.members.push({ name: JSON.parse(text.slice(key.start, key.end)), keyStart: key.start, value });
        i = skip(value.end);
      } else {
        const value = jsonNode(text, i);
        node.items.push(value);
        i = skip(value.end);
      }
      if (text[i] === ",") { i = skip(i + 1); continue; }
      node.end = i + 1;
      return node;
    }
  }
  if (head === "\"") {
    let i = start + 1;
    while (text[i] !== "\"") i += text[i] === "\\" ? 2 : 1;
    return { start, end: i + 1, kind: "scalar" };
  }
  const end = text.slice(start).search(/[\s,\]}]|$/);
  return { start, end: start + end, kind: "scalar" };
}

/** The whitespace at the start of the line that holds a position. */
function indentAt(text, at) {
  const line = text.lastIndexOf("\n", at - 1) + 1;
  return /^[ \t]*/.exec(text.slice(line))[0];
}

/** A value written as the file writes a new one: two spaces each level, from the indent of its line, or on one line in a compact span. */
function writtenValue(value, indent, compact) {
  return compact ? JSON.stringify(value).replace(/([,:])(?=["{[\d\-tfn])/g, "$1 ") : JSON.stringify(value, null, 2).split("\n").join(`\n${indent}`);
}

/**
 * The text of a value with the value changed to the next one: a value that stays keeps its bytes, an object keeps its members that stay
 * and adds, rewrites and drops only the ones that change, and an array of the same length changes item by item.
 */
function patchedJson(text, node, before, after) {
  if (JSON.stringify(before) === JSON.stringify(after)) return text.slice(node.start, node.end);
  const span = text.slice(node.start, node.end);
  const compact = !span.includes("\n");
  const plain = (value) => value !== null && typeof value === "object";
  const sameKind = node.kind === "object" ? plain(after) && !Array.isArray(after) : node.kind === "array" && Array.isArray(after) && after.length === before.length;
  if (!sameKind || node.kind === "scalar") return writtenValue(after, indentAt(text, node.start), compact);
  const parts = [];
  let cursor = node.start;
  const keep = (to) => { parts.push(text.slice(cursor, to)); cursor = to; };
  if (node.kind === "array") {
    node.items.forEach((item, index) => {
      keep(item.start);
      parts.push(patchedJson(text, item, before[index], after[index]));
      cursor = item.end;
    });
    keep(node.end);
    return parts.join("");
  }
  // A member that leaves writes the object again: a move only adds and changes members, so this keeps the rest byte for byte.
  if (node.members.some(({ name }) => !Object.hasOwn(after, name))) return writtenValue(after, indentAt(text, node.start), compact);
  for (const member of node.members) {
    keep(member.value.start);
    parts.push(patchedJson(text, member.value, before[member.name], after[member.name]));
    cursor = member.value.end;
  }
  const added = Object.keys(after).filter((name) => !Object.hasOwn(before, name));
  if (added.length === 0) { keep(node.end); return parts.join(""); }
  const last = node.members.at(-1);
  const indent = last === undefined ? `${indentAt(text, node.start)}  ` : indentAt(text, last.keyStart);
  const close = node.end - 1;
  const entries = added.map((name) => `${JSON.stringify(name)}: ${writtenValue(after[name], indent, compact)}`);
  if (compact) {
    keep(last === undefined ? close : last.value.end);
    parts.push(`${last === undefined ? " " : ", "}${entries.join(", ")}${last === undefined ? " " : ""}`);
  } else {
    keep(last === undefined ? node.start + 1 : last.value.end);
    parts.push(`${last === undefined ? "" : ","}${entries.map((entry) => `\n${indent}${entry}`).join(",")}`);
    if (last === undefined) { parts.push(`\n${indentAt(text, node.start)}`); cursor = close; }
  }
  keep(node.end);
  return parts.join("");
}

/**
 * The text of a spec file with the component in the place of the one of its name. Only the values of the component that change are
 * written again; every other byte of the file stays, the compact one-line objects of the file included (F1987-45.36).
 */
export function withComponent(text, component) {
  const file = jsonNode(text, 0);
  const components = file.members.find(({ name }) => name === "components").value;
  const before = JSON.parse(text).components;
  const at = before.findIndex((each) => each.name === component.name);
  const node = components.items[at];
  return `${text.slice(0, node.start)}${patchedJson(text, node, before[at], component)}${text.slice(node.end)}`;
}

/**
 * The stylesheet with the block of the component written again from the spec, or null when the stylesheet holds no block of the
 * component. The component is as the reader of the generator reads it.
 */
export function withBlock(text, path, component) {
  const block = blocksOf(text, path).get(component.name);
  if (block === undefined) return null;
  const body = TARGETS.find(({ target, comment }) => target === "page" && comment === "css").write(component);
  const lines = text.split("\n");
  const begin = `/* generated:begin ${component.name} by scripts/generate-components.mjs from ${specFile(component.family)}; edit the spec, not this block */`;
  return [...lines.slice(0, block.start), begin, ...body.split("\n"), `/* generated:end ${component.name} */`, ...lines.slice(block.end + 1)].join("\n");
}



/** The row of the report of a classified rule: the rule, its place, its class, its target and its draft status with what it waits for. */
export function reportRow(rule, world = {}) {
  const target = { dead: "-", base: "-", override: rule.target, holder: rule.target ?? `new part .${rule.subject}` }[rule.class];
  const { status, missing } = statusOf(rule, world);
  return { rule: rule.selector, at: `${rule.file}:${rule.line}`, class: rule.class, target, status, missing: missing.join("; ") };
}

/** The classified loose rules of the repository with their status, read with the record of the page cases; {rules, record, world}. */
export function repositoryLooseRules(record = readRecord(), root = ROOT) {
  const world = worldOf(root, record);
  return { rules: classifyRules(unplacedRules(), world), record, world };
}

/**
 * The rules of stylesheets in the order the page loads them: {selectors: [[text, specificity]], decls, condition, order}. sheets is
 * one stylesheet or a list of them; a rule inside an at-rule of a condition keeps the text of the condition.
 */
export function rulesOf(sheets) {
  const rules = [];
  for (const text of typeof sheets === "string" ? [sheets] : sheets) {
    for (const { selectors, body, media } of cssRules(text)) {
      rules.push({
        selectors: selectors.flatMap((list) => splitTop(list, ",").map((selector) => {
          const bare = selector.replace(/\s+/g, " ");
          return [bare, specificity(bare)];
        })),
        decls: declarationsOf(body),
        condition: media,
        order: rules.length,
      });
    }
  }
  return rules;
}

/**
 * The elements of documents of markup that a selector of the table matches: {key, sets, inline}, the last the declarations of the
 * style attribute of the element or null.
 */
function elementsOfMarkup(markup, table) {
  const { JSDOM } = createRequire(join(ROOT, "packages/workbench/package.json"))("jsdom");
  const index = indexSelectors(table);
  const out = [];
  for (const html of markup) {
    const window = new JSDOM(html).window;
    for (const element of window.document.querySelectorAll("*")) {
      const sets = matchesOf(element, table, index);
      if (Object.keys(sets).length === 0) continue;
      const texts = Object.fromEntries(Object.entries(sets).map(([state, ids]) => [state, ids.map((id) => table[id].text)]));
      // A style attribute of only spaces holds no declaration.
      const style = element.getAttribute("style");
      out.push({ key: elementKey(element), sets: texts, inline: style === null || declarationsOf(style).length === 0 ? null : declarationsOf(style) });
    }
    window.close();
  }
  return out;
}

/**
 * The elements of a record of scripts/page-dom.mjs: its contexts with the texts of the selectors in place of their numbers and the
 * declarations of the style attribute of each element, which the record keeps by the names of their properties. rules are the rules
 * of the two states of the stylesheets: a selector that the record does not hold was matched on no element, so the record is refused.
 */
function elementsOfRecord(record, ...states) {
  const textOf = new Map(record.selectors.map((text, id) => [id, text]));
  const held = new Set(record.selectors);
  for (const rule of states.flat()) {
    for (const [text] of rule.selectors) {
      if (!held.has(text)) throw new Error(`the record holds no match of the selector ${text}: take it again with every selector of the stylesheets before and after`);
    }
  }
  return record.contexts.map(([key, sets]) => ({
    key,
    sets: Object.fromEntries(Object.entries(sets).map(([state, ids]) => [state, ids.map((id) => textOf.get(id))])),
    inline: inlineOfKey(key),
  }));
}

/** The declarations of the style attribute of an element as its name keeps them: each property it sets, with a value the record does not hold. */
function inlineOfKey(key) {
  const names = /\{([^}]*)\}/.exec(key.split(" < ")[0])?.[1].split(",").filter(Boolean) ?? [];
  return names.length === 0 ? null : names.map((name) => [name, "<style attribute>", false]);
}

/**
 * The cascaded values of one element in each state and under each condition a rule it matches stands in: state → Map(property →
 * value). byText maps the text of a selector to the rules that hold it. In the engaged state a selector that names no state matches
 * the same elements as in the rest state.
 */
function cascadedOf(byText, { sets, inline }) {
  const out = {};
  for (const [state, texts] of Object.entries(sets)) {
    const form = state.split(" ")[0];
    const rest = form === "on" ? (sets[`rest${state.slice("on".length)}`] ?? []).filter((text) => !hasState(text)) : [];
    const matched = new Set([...texts, ...rest]);
    const touched = new Map();
    for (const text of matched) {
      for (const rule of byText.get(text) ?? []) {
        if (!touched.has(rule.condition)) touched.set(rule.condition, new Set());
        touched.get(rule.condition).add(rule);
      }
    }
    for (const [condition, rules] of touched) out[condition === null ? state : `${state} ${condition}`] = cascadeOf([...rules], matched, inline);
  }
  return out;
}

/**
 * What two states of the stylesheets draw apart (F1987-27.92): for each element, the cascaded value of each property before and
 * after, in the rest state, in the engaged state, for each pseudo element and under each condition of an at-rule. The elements are
 * the elements of a record of scripts/page-dom.mjs, or else each element of the documents of markup. Each difference names the
 * element, the state, the property and both values; an empty list means the two states draw the same. properties limits the
 * properties read; without it the oracle reads each property a declaration sets. selectors gives a selector for each rule an
 * apply reads: the element built for it stands beside the elements of the record.
 */
export function drawnDifferences(input) {
  return drawn(input).found;
}

/**
 * What two states of the stylesheets draw apart, with the selectors whose element the builder cannot draw: {found, unbuilt}. The
 * selectors are those of the rules an apply reads: for each scripts/page-element.mjs builds the element, which stands beside the
 * elements of the record, because a case draws a part of the page only.
 */
/**
 * The tag that the page draws for each page class of a button part of the spec, whose generated rules name it as button.<class>
 * (F1987-45.42): the element that the builder draws for a selector of that class is a button, as the page draws it.
 */
export function partTags(components = repositorySpec()) {
  return new Map(components.filter((component) => component.parts?.kind === "button" && typeof component.targets?.page?.class === "string")
    .map((component) => [component.targets.page.class, "button"]));
}

let repositoryTags = null;

export function drawn({ before, after, markup = null, record = null, properties = null, selectors = [], tags = (repositoryTags ??= partTags()) }) {
  const states = [rulesOf(before), rulesOf(after)];
  const table = selectorTable(states.flatMap((rules) => rules.flatMap((rule) => rule.selectors.map(([text]) => text))));
  const elements = [...(record === null ? elementsOfMarkup(markup, table) : elementsOfRecord(record, ...states)), ...elementsOfSelectors(selectors, table, tags)];
  const unbuilt = elementsOf(selectors, tags).filter((each) => each.element === null).map((each) => each.selector);
  const found = [];
  for (const element of elements) {
    const [first, second] = states.map((rules) => {
      const byText = new Map();
      for (const rule of rules) for (const [text] of rule.selectors) {
        if (!byText.has(text)) byText.set(text, []);
        byText.get(text).push(rule);
      }
      return new Map([[element.key, cascadedOf(byText, element)]]);
    });
    const apart = differences(first, second);
    found.push(...(properties === null ? apart : apart.filter((each) => properties.includes(each.property))));
  }
  return { found, unbuilt };
}

/** The elements built for the selectors that give one: {key, sets, inline}, the key naming the selector before the element. */
function elementsOfSelectors(selectors, table, tags) {
  const index = indexSelectors(table);
  return elementsOf(selectors, tags).filter(({ element }) => element !== null).map(({ selector, element }) => {
    const sets = matchesOf(element, table, index);
    const texts = Object.fromEntries(Object.entries(sets).map(([state, ids]) => [state, ids.map((id) => table[id].text)]));
    return { key: `${selector} => ${elementKey(element)}`, sets: texts, inline: null };
  });
}

/**
 * The stylesheet without the rules that start at the lines, each from its first line to the line that holds its closing brace. A
 * blank line that the removal leaves twice becomes one.
 */
export function withoutRules(text, lines) {
  const source = text.split("\n");
  const drop = new Set();
  for (const line of lines) {
    let depth = 0;
    let opened = false;
    for (let at = line - 1; at < source.length; at += 1) {
      drop.add(at);
      for (const ch of source[at]) {
        if (ch === "{") {
          depth += 1;
          opened = true;
        } else if (ch === "}") depth -= 1;
      }
      if (opened && depth === 0) break;
    }
  }
  const kept = source.filter((_, at) => !drop.has(at));
  // The blank line before a removed rule and the one after it are one blank line.
  const first = Math.min(...drop);
  const last = Math.max(...drop);
  if (source[first - 1] === "" && source[last + 1] === "") kept.splice(kept.indexOf(source[last + 1], first - 1), 1);
  return kept.join("\n");
}

/**
 * The plan of an apply of the class dead (F1987-27.101): each dead rule leaves its stylesheet on its own, and the oracle reads what
 * its leaving draws apart on the elements of the page cases. A rule whose leaving draws something apart stays: an element matches
 * it, so it is not dead. Returns {files: the stylesheets after, removed: the rules that leave, found: what the leaving of the rules
 * that stay would draw apart, each with the rule}.
 */
export function planDead(rules, files, record) {
  const before = files.map((file) => file.text);
  const removed = [];
  const found = [];
  for (const rule of rules.filter((each) => each.class === "dead")) {
    const after = files.map((file) => (file.path === rule.file ? withoutRules(file.text, [rule.line]) : file.text));
    const drawn = drawnDifferences({ before, after, record });
    if (drawn.length === 0) removed.push(rule);
    else found.push(...drawn.map((each) => ({ ...each, rule: `${rule.file}:${rule.line} ${rule.selector}` })));
  }
  const lines = new Map();
  for (const rule of removed) lines.set(rule.file, [...(lines.get(rule.file) ?? []), rule.line]);
  return { files: files.map((file) => ({ path: file.path, text: lines.has(file.path) ? withoutRules(file.text, lines.get(file.path)) : file.text })), removed, found };
}

/**
 * The plan of an apply of the class override (F1987-27.107). For each rule of the class override: a rule of an empty draft moves
 * into the look, the state or the modifier of its component, which the reader of the generator reads, and the generator writes the
 * block of the component again; a rule that the page draws the same without, on the elements of the record and on the element of its
 * selector, leaves as it is, because the block already draws it; the rest stays with what it waits for. The oracle reads each rule
 * on its own and then every move together. Returns {sheets: the stylesheets after, spec: path → text after, moved, redundant, stays,
 * found: what the moves together would draw apart, needs: selectors the record does not hold}; with a finding or a need the plan
 * changes nothing. record, sheets, spec and declaration default to those of the repository.
 */
/**
 * The component as the reader of the generator reads it, with the components it names as holders read beside it, which a holder entry
 * needs (F1987-45.34): each holder as the plan holds it, else as the spec files write it.
 */
function readWithHolders(merged, held, spec, declaration) {
  // The reader resolves the names a component gives (its holders, the parts of its bars, the part of a reveal) among the components it
  // reads, so the component is read with every component of the spec, each as the plan holds it (F1987-45.34).
  const texts = [...(spec instanceof Map ? spec.values() : Object.values(spec))];
  const others = texts.flatMap((text) => JSON.parse(text).components).filter((each) => each.name !== merged.name).map((each) => held.get(each.name) ?? each);
  const read = readSpec({ components: [...others, merged] }, declaration);
  return read.find((each) => each.name === merged.name);
}

export function planOverride(rules, { record, sheets = stylesheetsOf(), spec = specOf(), declaration = declarationOf() } = {}) {
  const before = sheets.map((file) => file.text);
  const components = new Map(readSpec(readFamilies(Object.fromEntries(Object.entries(spec).map(([path, text]) => [path, JSON.parse(text)]))), declaration).map((component) => [component.name, component]));
  // The component of each move with the looks of the moves that hold, and the components as the spec files write them.
  const mergedByComponent = new Map();
  const raws = new Map();
  const needs = new Set();
  // The oracle for an after state: a selector the record does not hold is a need, which ends the plan with nothing changed; the record
  // names the selector that it lacks, which an after state writes, so --apply records again with it (F1987-45.41).
  const oracle = (after, selectors) => {
    try {
      return drawn({ before, after, record, selectors });
    } catch (error) {
      const lacked = /^the record holds no match of the selector (.+?): take it again/.exec(error.message)?.[1];
      if (lacked === undefined) throw error;
      needs.add(lacked);
      return { found: [], unbuilt: [], lacked };
    }
  };
  const same = ({ found, unbuilt, lacked }) => lacked === undefined && found.length === 0 && unbuilt.length === 0;
  const moved = [];
  const redundant = [];
  const stays = [];
  for (const rule of rules.filter((each) => each.class === "override")) {
    const component = components.get(rule.target);
    const without = sheets.map((file) => (file.path === rule.file ? withoutRules(file.text, [rule.line]) : file.text));
    if (same(oracle(without, rule.selectors))) {
      redundant.push(rule);
      continue;
    }
    const { todo, into, look } = overrideMove(rule, component, { components: [...components.values()] });
    if (todo.length > 0) {
      stays.push({ rule, why: missingOf(todo) });
      continue;
    }
    if (!raws.has(rule.target)) raws.set(rule.target, mergedByComponent.has(rule.target) ? mergedByComponent.get(rule.target) : rawComponentOf(rule.target, spec));
    const merged = mergedComponent(raws.get(rule.target), into, look);
    let read;
    try {
      read = readWithHolders(merged, raws, spec, declaration);
    } catch (error) {
      stays.push({ rule, why: [`generator refuses: ${error.message.replace(/^[^:]*: component \w+: /, "")}`] });
      continue;
    }
    // The block of the component is in one of the stylesheets, which need not be the stylesheet of the rule; the others keep their text.
    const written = without.map((text, at) => withBlock(text, sheets[at].path, read));
    if (written.every((text) => text === null)) {
      stays.push({ rule, why: [`no generated block of the stylesheets holds ${rule.target}`] });
      continue;
    }
    const after = written.map((text, at) => text ?? without[at]);
    const apart = oracle(after, rule.selectors);
    if (apart.lacked !== undefined) {
      stays.push({ rule, why: [`the record holds no match of ${apart.lacked}`] });
      continue;
    }
    if (!same(apart)) {
      stays.push({ rule, why: ["the generator draws it in another form than the page"], found: apart.found });
      continue;
    }
    // The move holds: the component keeps it for the moves that follow and for the plan.
    mergedByComponent.set(rule.target, merged);
    moved.push({ rule, into });
  }
  const leaves = [...redundant, ...moved.map(({ rule }) => rule)];
  const lines = new Map();
  for (const rule of leaves) lines.set(rule.file, [...(lines.get(rule.file) ?? []), rule.line]);
  const after = sheets.map((file) => ({ path: file.path, text: lines.has(file.path) ? withoutRules(file.text, lines.get(file.path)) : file.text }));
  const specAfter = new Map(Object.entries(spec));
  for (const merged of mergedByComponent.values()) {
    const path = specFile(merged.family);
    specAfter.set(path, withComponent(specAfter.get(path), merged));
    for (const file of after) {
      const text = withBlock(file.text, file.path, readWithHolders(merged, mergedByComponent, spec, declaration));
      if (text !== null) file.text = text;
    }
  }
  const together = oracle(after.map((file) => file.text), leaves.flatMap((rule) => rule.selectors));
  if (same(together)) return { sheets: after, spec: specAfter, moved, redundant, stays, found: [], needs: [...needs].sort() };
  // What the moves draw apart together leaves everything as it is.
  return { sheets, spec: new Map(Object.entries(spec)), moved: [], redundant: [], stays: [...moved.map(({ rule }) => ({ rule, why: ["the moves together draw something apart"] })), ...stays], found: together.found, needs: [...needs].sort() };
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const [mode, arg] = process.argv.slice(2);
  if (mode === "--record") {
    // The selectors of the stylesheets as the page loads them: a rule that moves changes them, so an apply records again.
    const out = arg ?? RECORD;
    const selectors = [...new Set(sheetSelectors())];
    const record = await capturePageDom({ selectors });
    mkdirSync(join(out, ".."), { recursive: true });
    writeFileSync(out, JSON.stringify({ selectors, ...record, sources: pageSourcesHash(), head: execFileSync("git", ["rev-parse", "HEAD"], { cwd: ROOT, encoding: "utf8" }).trim() }));
    const failed = record.failed.map(({ file, code }) => `${file} (${code ?? "killed"})`).join(", ");
    console.log(`${record.contexts.length} elements of ${record.tests} tests that play a page case carry ${record.classes.length} classes; ${record.unsupported.length} selectors jsdom cannot match`);
    console.log(`${record.failed.length} tests ended with another code than 0 under the capture${failed === "" ? "" : `: ${failed}`}`);
    console.log(`the record is at ${out}`);
  } else if (mode === "--report") {
    const record = readRecord(arg);
    if (record === null) {
      console.error(`no record of the page cases at ${arg ?? RECORD}, or the page sources changed since it was taken: run node scripts/loose-rules.mjs --record`);
      process.exit(2);
    }
    const rows = repositoryLooseRules(record).rules.map((rule) => reportRow(rule));
    const columns = ["rule", "at", "class", "target", "status", "missing"];
    const width = (key) => Math.min(60, Math.max(key.length, ...rows.map((row) => String(row[key]).length)));
    const widths = Object.fromEntries(columns.map((key) => [key, width(key)]));
    console.log(columns.map((key) => key.padEnd(widths[key])).join("  "));
    for (const row of rows) console.log(columns.map((key) => String(row[key]).padEnd(widths[key])).join("  "));
    const count = (of) => rows.filter(of).length;
    const classes = ["dead", "override", "holder", "base"].map((klass) => `${klass} ${count((row) => row.class === klass)}`).join(", ");
    const statuses = ["A", "B", "C"].map((status) => `${status} ${count((row) => row.status === status)}`).join(", ");
    console.log(`${rows.length} loose hand rules: ${classes}; drafts: ${statuses}`);
  } else if (mode === "--apply") {
    const rest = process.argv.slice(4);
    const dry = rest.includes("--dry");
    if (!["dead", "override"].includes(arg)) {
      console.error("usage: node scripts/loose-rules.mjs --apply <dead|override> [--dry] [<record>]");
      process.exit(2);
    }
    let record = readRecord(rest.find((each) => !each.startsWith("--")));
    if (record === null) {
      console.error(`no record of the page cases, or the page sources changed since it was taken: run node scripts/loose-rules.mjs --record`);
      process.exit(2);
    }
    if (arg === "override") {
      let plan = planOverride(repositoryLooseRules(record).rules, { record });
      if (plan.needs.length > 0) {
        // A block written again names a selector the record does not hold: record again with every selector of both states.
        const selectors = [...new Set([...sheetSelectors(), ...plan.needs])];
        const again = await capturePageDom({ selectors });
        record = { selectors, classes: again.classes, contexts: again.contexts, unsupported: again.unsupported };
        plan = planOverride(repositoryLooseRules(record).rules, { record });
      }
      for (const rule of plan.redundant) console.log(`leaves, drawn by its block: ${rule.selector}  ${rule.file}:${rule.line}`);
      for (const { rule, into } of plan.moved) console.log(`moves into the ${into.place}${into.name === undefined ? "" : ` ${into.name}`} of ${rule.target}: ${rule.selector}  ${rule.file}:${rule.line}`);
      for (const { rule, why } of plan.stays) console.log(`stays ${rule.selector}  ${rule.file}:${rule.line}: ${why.join("; ")}`);
      for (const each of plan.found) console.log(`drawn apart ${each.element} ${each.state} ${each.property}: ${each.before} -> ${each.after}`);
      console.log(`the page draws the same: ${plan.redundant.length} rules leave, ${plan.moved.length} move into the spec, ${plan.stays.length} stay`);
      if (dry) {
        console.log("--dry: nothing is written");
      } else if (plan.needs.length > 0) {
        console.error(`the record holds no match of ${plan.needs.join(", ")}: run node scripts/loose-rules.mjs --record again`);
        process.exit(2);
      } else {
        for (const { path, text } of plan.sheets) writeFileSync(join(ROOT, path), text);
        for (const [path, text] of plan.spec) writeFileSync(join(ROOT, path), text);
        for (const script of ["generate-components.mjs", "generate-view-ui.mjs"]) execFileSync(process.execPath, [join(ROOT, "scripts", script)], { cwd: ROOT, stdio: "inherit" });
        console.log(`${plan.redundant.length} rules left the stylesheets and ${plan.moved.length} moved into the spec; the generated files are written again`);
      }
      process.exit(0);
    }
    const plan = planDead(repositoryLooseRules(record).rules, stylesheetsOf(), record);
    for (const rule of plan.removed) console.log(`${rule.selector}  ${rule.file}:${rule.line}`);
    for (const { rule, element, state, property, before, after } of plan.found) console.log(`stays ${rule}: ${element} ${state} ${property}: ${before} -> ${after}`);
    console.log(`the page draws the same: ${plan.removed.length} rules leave${plan.found.length === 0 ? "" : `, ${new Set(plan.found.map((each) => each.rule)).size} stay`}`);
    if (dry) {
      console.log("--dry: nothing is written");
    } else {
      for (const { path, text } of plan.files) writeFileSync(join(ROOT, path), text);
      // The generated files follow the stylesheets: a rule of the kit leaves its copy as well.
      for (const script of ["generate-components.mjs", "generate-view-ui.mjs"]) execFileSync(process.execPath, [join(ROOT, "scripts", script)], { cwd: ROOT, stdio: "inherit" });
      console.log(`${plan.removed.length} rules left the stylesheets; the generated files are written again`);
    }
  } else {
    console.error("usage: node scripts/loose-rules.mjs --record [<path>] | --report [<path>] | --apply <dead|override> [--dry] [<record>]");
    process.exit(2);
  }
}
