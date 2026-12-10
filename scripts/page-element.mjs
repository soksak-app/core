// The element of a selector (F1987-27.104): a document of jsdom in which the selector matches its subject. The oracle of an apply
// (scripts/loose-rules.mjs) reads the elements of the recorded page cases, and a case draws a part of the page only: a rule whose
// element no case draws would pass any change. So for each selector the oracle also reads the element this module builds for it: the
// subject with the classes, the attributes and the type its compound names, under the elements of the compounds above it, with the
// alternatives of :is() and :where() taken as the first that is one compound and the element of :has() below it. jsdom then matches
// the selector against what was built, with up to three elements without a class before and after the subject for a positional
// pseudo-class; a selector whose element cannot be built gives null, and the apply leaves its rule and names the selector. Each
// document is read again from its text before jsdom matches: the index of a child that jsdom caches for :nth-child() stays what it
// was before an insertion.
import { createRequire } from "node:module";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { selectorTable } from "./page-dom.mjs";
import { compoundsOf, partsOf, simpleOf, splitTop } from "./style-oracle.mjs";

const ROOT = fileURLToPath(new URL("../", import.meta.url));
/** The type of an element that stands where a sibling or a child of no class must: no selector of the page names it. */
export const FILLER = "x-filler";
const STATES = new Set(["hover", "active", "focus", "focus-within", "focus-visible"]);
const ATTRIBUTE = /^\[\s*([\w-]+)\s*(?:(=|\^=|\*=|\$=|~=|\|=)\s*(?:"([^"]*)"|'([^']*)'|([^\s\]]+))\s*([is])?\s*)?\]$/;

/** A document of jsdom with its html, head and body. */
export function newDocument() {
  const { JSDOM } = createRequire(join(ROOT, "packages/workbench/package.json"))("jsdom");
  return new JSDOM("<!doctype html><html><head></head><body></body></html>").window.document;
}

/**
 * The element of a compound in document, or null when the compound names what the builder cannot draw: its type, else the tag of the
 * part of its class in tags (a map of page classes to tags), else a div, with
 * the classes, the id and the attributes it names; html, body and head are those of the document.
 */
function elementOfCompound(compound, document, tags = new Map()) {
  const expanded = [];
  for (const each of simpleOf(compound)) {
    // :is() and :where() take their first argument that is one compound.
    if (each.kind === "pseudo" && ["is", "where"].includes(each.name)) {
      const source = splitTop(each.arg ?? "", ",").map((text) => text.trim()).find((text) => text !== "" && compoundsOf(text).length === 1);
      if (source === undefined) return null;
      expanded.push(...simpleOf(source).map((token) => ({ ...token, source })));
      continue;
    }
    expanded.push({ ...each, source: compound });
  }
  // A compound of no type whose class is a part of the spec takes the tag that the page draws for it (F1987-45.42).
  const type = expanded.find(({ kind }) => kind === "type")?.name.toLowerCase()
    ?? expanded.filter(({ kind }) => kind === "class").map(({ name }) => tags.get(name)).find((tag) => tag !== undefined);
  const root = type === "html" || expanded.some(({ kind, name }) => kind === "pseudo" && name === "root");
  const element = root ? document.documentElement : type === "body" ? document.body : type === "head" ? document.head : document.createElement(type ?? "div");
  for (const { kind, name, arg, source, start, end } of expanded) {
    if (kind === "id") element.id = name;
    else if (kind === "class") element.classList.add(name);
    else if (kind === "attr") {
      const [, property, operator = null, double = undefined, single = undefined, bare = undefined] = ATTRIBUTE.exec(source.slice(start, end)) ?? [];
      if (property === undefined) return null;
      element.setAttribute(property, operator === null ? "" : (double ?? single ?? bare));
    } else if (kind === "pseudo") {
      if (STATES.has(name)) continue;
      if (name === "disabled" || name === "checked") element.setAttribute(name, "");
      else if (name === "has") {
        // The first alternative, as a relative selector: a descendant or a child of the element.
        const relative = /^\s*([>+~])?\s*(.+)$/s.exec(splitTop(arg ?? "", ",").map((text) => text.trim()).find(Boolean) ?? "");
        // A sibling of the element cannot stand under it.
        if (relative === null || relative[1] === "+" || relative[1] === "~") return null;
        const inner = chainOf(partsOf(relative[2]), document);
        if (inner === null) return null;
        element.append(inner.top);
      }
      // The positional pseudo-classes and the rest: jsdom matches what was built, or the selector gives no element.
    }
  }
  return element;
}

/**
 * The chain of the parts: {top, subject}, the element of the last compound under those of the compounds above it, or null.
 */
function chainOf(parts, document, tags) {
  let node = elementOfCompound(parts.at(-1).compound, document, tags);
  if (node === null) return null;
  const subject = node;
  for (let at = parts.length - 2; at >= 0; at -= 1) {
    const upper = elementOfCompound(parts[at].compound, document, tags);
    if (upper === null) return null;
    const { combinator } = parts[at + 1];
    if (combinator === " " || combinator === ">") {
      (upper === document.documentElement ? document.body : upper).append(node);
      node = upper;
    } else {
      // Siblings stand under a holder of no class; before the subject of ~ an element stands between.
      const holder = document.createElement(FILLER);
      holder.append(upper);
      if (combinator === "~") holder.append(document.createElement(FILLER));
      holder.append(node);
      node = holder;
    }
  }
  return { top: node, subject };
}

/** The attribute that marks the subject while its document is read again: no selector of the page names it. */
const MARK = "data-soksak-subject";

/**
 * The element of a selector: {element, document}, its subject under the elements of the compounds above it, in a document of jsdom
 * in which the selector matches in the rest state or in the engaged state. Null when the builder cannot draw the element. A
 * positional pseudo-class names the place of the subject among its siblings: up to three elements of no class stand on each side
 * until jsdom matches. Each document is read again from its text before jsdom matches, because the index of a child that jsdom
 * caches for :nth-child() stays what it was before an insertion.
 */
export function elementOf(selector, tags = new Map()) {
  const scratch = newDocument();
  const chain = chainOf(partsOf(selector), scratch, tags);
  if (chain === null) return null;
  const { top, subject } = chain;
  if (![scratch.documentElement, scratch.head, scratch.body].includes(top)) scratch.body.append(top);
  subject.setAttribute(MARK, "");
  const { rest, on } = selectorTable([selector])[0];
  const { JSDOM } = createRequire(join(ROOT, "packages/workbench/package.json"))("jsdom");
  const parent = subject.parentElement;
  for (let before = 0; before <= 3; before += 1) {
    for (let after = 0; after <= 3; after += 1) {
      if (parent !== null) {
        for (const filler of [...parent.children].filter((child) => child.localName === FILLER)) filler.remove();
        for (let at = 0; at < before; at += 1) parent.insertBefore(scratch.createElement(FILLER), subject);
        for (let at = 0; at < after; at += 1) parent.insertBefore(scratch.createElement(FILLER), subject.nextSibling);
      }
      const document = new JSDOM(scratch.documentElement.outerHTML).window.document;
      const element = document.querySelector(`[${MARK}]`);
      element.removeAttribute(MARK);
      if ([rest, on].some((form) => {
        if (form === null) return false;
        try {
          return element.matches(form);
        } catch {
          return false;
        }
      })) return { element, document };
      if (parent === null) return null;
    }
  }
  return null;
}

/** The elements of selectors, each in a document of its own: [{selector, document, element}], element null for a selector that gives none. */
export function elementsOf(selectors, tags = new Map()) {
  return selectors.map((selector) => {
    const built = elementOf(selector, tags);
    return { selector, document: built?.document ?? null, element: built?.element ?? null };
  });
}
