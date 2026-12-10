// The oracle of what a change of the stylesheets draws (F1987-27.95). jsdom computes no value that a page can trust: a shorthand that
// holds var() falls to its initial value in every longhand (border: var(--bw) solid var(--edge) and border: var(--bw) solid var(--fg)
// compute the same) and calc() is read in part (padding: 0 calc(4px + 1px) computes 0). So the oracle reads no computed value: for each
// element it takes the cascaded value of each property, the value of the declaration that wins as written, tokens intact. When two
// states of the stylesheets give every element the same cascaded values, the declarations that apply are the same, so every theme
// computes the same values from them, and an element that inherits takes what its parent computes.
// This module reads the text of the selectors (their parts, the keys an element must carry for one to match it and the specificity that
// ranks them), the declarations of a rule and the cascade; jsdom matches a selector against an element, which scripts/page-dom.mjs
// reads for every element of the recorded page cases, and scripts/loose-rules.mjs runs the cascade on what it recorded. splitTop,
// which splits a selector list and a rule body, scripts/generate-view-ui.mjs holds.
import { splitTop } from "./generate-view-ui.mjs";

export { splitTop };

const IDENT = /[\\_a-zA-Z\u0080-￿]/;
const identChar = (ch) => ch !== undefined && /[\\_a-zA-Z0-9-\u0080-￿]/.test(ch);

/** Where the identifier that starts at at in text ends, escapes read as one character. */
function identEnd(text, at) {
  let end = at;
  while (end < text.length) {
    if (text[end] === "\\") end += 2;
    else if (identChar(text[end])) end += 1;
    else break;
  }
  return end;
}

/** Where the bracket or the parenthesis that starts at at closes, outside quotes; -1 when it never does. */
function closeOf(text, at) {
  let depth = 0;
  let quote = null;
  for (let i = at; i < text.length; i++) {
    const ch = text[i];
    if (quote !== null) {
      if (ch === "\\") i++;
      else if (ch === quote) quote = null;
    } else if (ch === '"' || ch === "'") quote = ch;
    else if (ch === text[at]) depth += 1;
    else if (ch === (text[at] === "[" ? "]" : ")")) {
      depth -= 1;
      if (depth === 0) return i;
    }
  }
  return -1;
}

/** The pseudo elements of the old form, which one colon writes. */
const LEGACY = new Set(["before", "after", "first-line", "first-letter"]);

/**
 * The simple selectors of one compound as written, each with the place it holds in the compound: {kind, name, arg, start, end} of the
 * kinds universal, type, id, class, attr, pseudo and pseudoElement; arg is the text between the parentheses of a functional pseudo
 * class, or null. Throws for a compound it cannot read.
 */
export function simpleOf(compound) {
  const out = [];
  let at = 0;
  while (at < compound.length) {
    while (/\s/.test(compound[at] ?? "")) at += 1;
    const start = at;
    const ch = compound[at];
    if (ch === "*") {
      out.push({ kind: "universal", name: null, arg: null, start, end: at + 1 });
      at += 1;
    } else if (ch === "|") {
      // The namespace of a type selector, ns|tag or |tag, which this repository does not write: it names no simple selector.
      at = identEnd(compound, at + 1);
    } else if (ch === "#" || ch === ".") {
      const end = identEnd(compound, at + 1);
      out.push({ kind: ch === "#" ? "id" : "class", name: compound.slice(at + 1, end), arg: null, start, end });
      at = end;
    } else if (ch === "[") {
      const close = closeOf(compound, at);
      if (close < 0) throw new Error(`the attribute selector of ${compound} has no end`);
      out.push({ kind: "attr", name: /^[\w-]+/.exec(compound.slice(at + 1, close).trim())?.[0] ?? "", arg: null, start, end: close + 1 });
      at = close + 1;
    } else if (ch === ":") {
      const element = compound[at + 1] === ":" || LEGACY.has(compound.slice(at + 1, identEnd(compound, at + 1)));
      const from = at + (compound[at + 1] === ":" ? 2 : 1);
      const end = identEnd(compound, from);
      const name = compound.slice(from, end);
      let arg = null;
      at = end;
      if (compound[at] === "(") {
        const close = closeOf(compound, at);
        if (close < 0) throw new Error(`the parenthesis of :${name} in ${compound} has no end`);
        arg = compound.slice(at + 1, close);
        at = close + 1;
      }
      out.push({ kind: element ? "pseudoElement" : "pseudo", name, arg, start, end: at });
    } else if (IDENT.test(ch)) {
      const end = identEnd(compound, at);
      out.push({ kind: "type", name: compound.slice(at, end), arg: null, start, end });
      at = end;
    } else throw new Error(`cannot read the compound ${compound} at ${at}`);
  }
  return out;
}

/** The compounds of a selector: its parts between the combinators, outside parentheses, brackets and quotes. */
export function compoundsOf(selector) {
  const out = [];
  let depth = 0;
  let quote = null;
  let start = 0;
  for (let i = 0; i < selector.length; i++) {
    const ch = selector[i];
    if (quote !== null) {
      if (ch === "\\") i++;
      else if (ch === quote) quote = null;
    } else if (ch === '"' || ch === "'") quote = ch;
    else if (ch === "(" || ch === "[") depth += 1;
    else if (ch === ")" || ch === "]") depth -= 1;
    else if (depth === 0 && /[\s>+~]/.test(ch)) {
      const part = selector.slice(start, i).trim();
      if (part !== "") out.push(part);
      while (/[\s>+~]/.test(selector[i + 1] ?? "")) i += 1;
      start = i + 1;
    }
  }
  const last = selector.slice(start).trim();
  if (last !== "") out.push(last);
  return out;
}

/**
 * The compounds of a selector with the combinator that stands before each: [{compound, combinator}], the first with the combinator
 * null and " " for a descendant.
 */
export function partsOf(selector) {
  const out = [];
  let depth = 0;
  let quote = null;
  let start = 0;
  let combinator = null;
  for (let at = 0; at <= selector.length; at += 1) {
    const ch = selector[at] ?? " ";
    if (quote !== null) {
      if (ch === "\\") at += 1;
      else if (ch === quote) quote = null;
    } else if (ch === '"' || ch === "'") quote = ch;
    else if (ch === "(" || ch === "[") depth += 1;
    else if (ch === ")" || ch === "]") depth -= 1;
    else if (depth === 0 && /[\s>+~]/.test(ch)) {
      const compound = selector.slice(start, at).trim();
      if (compound !== "") out.push({ compound, combinator });
      const mark = /^[\s]*([>+~])?/.exec(selector.slice(at));
      combinator = mark[1] ?? " ";
      while (/[\s>+~]/.test(selector[at + 1] ?? "")) at += 1;
      start = at + 1;
    }
  }
  return out;
}

/** The state pseudo-classes that a document with no pointer and no focus matches on no element. */
export const STATES = Object.freeze(["hover", "active", "focus", "focus-within", "focus-visible"]);
const STATE = new RegExp(`:(${[...STATES].sort((a, b) => b.length - a.length).join("|")})(?![\\w-])`, "g");

/** Whether a selector names a state pseudo-class: the longest name wins, so :focus-visible is no :focus. */
export const hasState = (selector) => {
  STATE.lastIndex = 0;
  return STATE.test(selector.replace(/\[[^\]]*\]|"[^"]*"|'[^']*'/g, ""));
};

/** The selector with each state pseudo-class true for every element: the engaged state, where all are hovered, active and focused. */
export const engaged = (selector) => selector.replace(STATE, ":where(*)");

/** The selector with each state pseudo-class false for every element: the rest state, which a document with no pointer and no focus is. */
export const restful = (selector) => selector.replace(STATE, ":not(*)");

/**
 * The pseudo element of the subject of a selector (::after, :before), or null. One that stands before another simple selector of the
 * subject, the old form ::before .x, is read as no subject of its own.
 */
export function pseudoOf(selector) {
  const simple = simpleOf(compoundsOf(selector).at(-1));
  const index = simple.findIndex(({ kind }) => kind === "pseudoElement");
  if (index < 0 || simple.slice(index + 1).some(({ kind }) => ["type", "class", "id", "attr"].includes(kind))) return null;
  return simple[index].name;
}

/** The selector without the pseudo element of its subject. */
export function withoutPseudo(selector) {
  const compounds = compoundsOf(selector);
  const last = compounds.at(-1);
  const pseudo = simpleOf(last).find(({ kind }) => kind === "pseudoElement");
  const subject = `${last.slice(0, pseudo.start)}${last.slice(pseudo.end)}`.trim();
  return [...compounds.slice(0, -1), subject === "" ? "*" : subject].join(" ");
}

/**
 * What an element must carry for a selector to match it: the classes of its subject, else its type, else the names of its attribute
 * selectors, else its id. A selector whose subject names none of them, as .card > *, matches on what it holds before, so every
 * element is its candidate.
 */
export function keysOf(selector) {
  const simple = simpleOf(compoundsOf(selector).at(-1));
  const names = (kind, mark) => simple.filter((each) => each.kind === kind).map(({ name }) => `${mark}${name}`);
  for (const [kind, mark] of [["class", "."], ["type", ""], ["attr", "["], ["id", "#"]]) {
    const found = names(kind, mark);
    if (found.length > 0) return found;
  }
  return [];
}

/** What an element carries that the keys of a selector name: its type, its classes, its attributes and its id. */
export function tokensOf(element) {
  const out = [element.localName];
  for (const name of element.classList) out.push(`.${name}`);
  for (const name of element.getAttributeNames()) out.push(`[${name}`);
  if (element.id !== "") out.push(`#${element.id}`);
  return out;
}

const compare = (a, b) => (a[0] !== b[0] ? a[0] - b[0] : a[1] !== b[1] ? a[1] - b[1] : a[2] - b[2]);

/**
 * The specificity of a selector, [ids, classes, types] (https://www.w3.org/TR/selectors-4/#specificity). :is(), :not() and :has()
 * take the specificity of their most specific argument and add none; :where() adds none; a selector of the "of S" form of
 * :nth-child() and :nth-last-child() takes the specificity of S beside its own.
 */
export function specificity(selector) {
  const out = [0, 0, 0];
  const add = (other) => other.forEach((count, index) => { out[index] += count; });
  for (const compound of compoundsOf(selector)) {
    const simple = simpleOf(compound);
    simple.forEach(({ kind, name, arg }, index) => {
      if (kind === "id") out[0] += 1;
      else if (kind === "class" || kind === "attr") out[1] += 1;
      else if (kind === "type" && index === 0) out[2] += 1;
      else if (kind === "pseudoElement") out[2] += 1;
      else if (kind === "pseudo") {
        if (name === "where") return;
        if (["is", "not", "has"].includes(name) && arg !== null) {
          const best = splitTop(arg, ",").map(specificity).sort(compare);
          if (best.length > 0) add(best.at(-1));
          return;
        }
        if (["nth-child", "nth-last-child"].includes(name) && arg !== null && /\bof\b/.test(arg)) add(specificity(arg.slice(arg.search(/\bof\b/) + 2).trim()));
        out[1] += 1;
      }
    });
  }
  return out;
}

/**
 * The declarations of the body of a rule or of a style attribute as written: [property, value, important] in the order of the text,
 * the property in lower case and the value with single spaces and without !important.
 */
export function declarationsOf(body) {
  return splitTop(body, ";").filter((declaration) => declaration.includes(":")).map((declaration) => {
    const colon = declaration.indexOf(":");
    return [declaration.slice(0, colon).trim().toLowerCase(), declaration.slice(colon + 1).replace(/!important\s*$/i, "").trim().replace(/\s+/g, " "), /!important\s*$/i.test(declaration)];
  });
}

/**
 * The cascaded value of each property that a declaration sets on one element: property → value. rules are {selectors: [[text,
 * specificity]], decls}; matched names the selector texts the element matches; inline holds the declarations of its style attribute, or
 * null. Of two declarations of one property the one of the higher priority wins, and of one priority the one of the more specific
 * selector, and of one specificity the later: a rule, a style attribute, a rule with !important, a style attribute with it. A property
 * that no declaration sets is absent: it is inherited or initial, which follows from the parent, read apart.
 */
export function cascadeOf(rules, matched, inline = null) {
  const winners = new Map();
  const set = (name, value, priority, rank, order) => {
    const held = winners.get(name);
    const wins = held === undefined || priority > held.priority
      || (priority === held.priority && (compare(rank, held.rank) > 0 || (compare(rank, held.rank) === 0 && order >= held.order)));
    if (wins) winners.set(name, { value, priority, rank, order });
  };
  // A shorthand of the sides of the box sets each side by its longhand, so the two forms cascade side by side (F1987-45.34).
  const setAll = (name, value, priority, rank, order) => {
    const sides = boxSidesOf(name, value);
    if (sides === null) set(name, value, priority, rank, order);
    else for (const [side, each] of sides) set(side, each, priority, rank, order);
  };
  for (const rule of rules) {
    const rank = rule.selectors.filter(([text]) => matched.has(text)).map(([, spec]) => spec).sort(compare).at(-1);
    if (rank === undefined) continue;
    rule.decls.forEach(([name, value, important], index) => {
      if (name !== "") setAll(name, value, important ? 2 : 0, rank, rule.order * 65536 + index);
    });
  }
  if (inline !== null) {
    inline.forEach(([name, value, important], index) => {
      if (name !== "") setAll(name, value, important ? 3 : 1, [0, 0, 0], index);
    });
  }

  return new Map([...winners].map(([name, { value }]) => [name, value]));
}

/** The longhands of the sides of the box. */
const SIDE_LONGHANDS = new Set(["margin-top", "margin-right", "margin-bottom", "margin-left", "padding-top", "padding-right", "padding-bottom", "padding-left"]);
/** The logical properties that may set the same side as a physical longhand of the box, in a writing mode of either direction. */
const logicalOf = (property) => {
  const [box, side] = property.split("-");
  const axis = side === "left" || side === "right" ? "inline" : "block";
  return [`${box}-${axis}-start`, `${box}-${axis}-end`, `${box}-${axis}`, `${box}-inline`, `${box}-block`];
};

/** The longhands of the shorthands of the sides of the box that the cascade reads side by side, in the order top, right, bottom, left. */
const BOX_SIDES = Object.freeze({ margin: ["margin-top", "margin-right", "margin-bottom", "margin-left"], padding: ["padding-top", "padding-right", "padding-bottom", "padding-left"] });

// The page writes no dir and no writing mode, so a logical side of the box is the physical side of a horizontal line left to right
// (F1987-46.2): the inline start is the left, the inline end the right, the block start the top and the block end the bottom.
const LOGICAL_SIDES = Object.freeze(Object.fromEntries(["margin", "padding"].flatMap((box) => [
  [`${box}-inline-start`, [`${box}-left`]], [`${box}-inline-end`, [`${box}-right`]], [`${box}-block-start`, [`${box}-top`]], [`${box}-block-end`, [`${box}-bottom`]],
  [`${box}-inline`, [`${box}-left`, `${box}-right`]], [`${box}-block`, [`${box}-top`, `${box}-bottom`]]])));

/** The longhand of each side of a shorthand of the box with its value, or null for another property or a value of no one to four sides. */
function boxSidesOf(name, value) {
  const logical = LOGICAL_SIDES[name];
  if (logical !== undefined) {
    // A logical pair names its start then its end, one value for both.
    const parts = splitTop(value, " ");
    if (parts.length === 0 || parts.length > logical.length) return null;
    return logical.map((side, at) => [side, parts[at] ?? parts[0]]);
  }
  const longhands = BOX_SIDES[name];
  if (longhands === undefined) return null;
  const parts = splitTop(value, " ");
  if (parts.length === 0 || parts.length > 4) return null;
  const [top, right = top, bottom = top, left = right] = parts;
  return [top, right, bottom, left].map((each, at) => [longhands[at], each]);
}

/** The shorthands that take the values of four sides (top, right, bottom, left) or of two axes, and how many. */
const SIDES = Object.freeze(Object.fromEntries(["margin", "padding", "inset", "border-width", "border-style", "border-color", "border-radius", "scroll-margin", "scroll-padding"].map((name) => [name, 4])));
const AXES = Object.freeze(Object.fromEntries(["gap", "overflow", "overscroll-behavior", "place-items", "place-content", "place-self"].map((name) => [name, 2])));

/**
 * Whether two written values of a property draw the same when they differ only in the form of a shorthand: one value of a shorthand
 * of four sides or of two axes names them all, two name top and bottom then left and right, three top, left and right, bottom.
 */
/**
 * The grow, the shrink and the basis that a value of flex names (CSS Flexbox 1, 7.1.1): none, auto and initial, one number n as n 1 0%,
 * two numbers as grow and shrink with the basis 0%, and three parts as written; a basis 0 is 0%. Null for another form.
 */
function flexOf(value) {
  const keyword = { none: "0 0 auto", auto: "1 1 auto", initial: "0 1 auto" }[value.trim()];
  const parts = splitTop(keyword ?? value, " ");
  const number = (text) => /^\d*\.?\d+$/.test(text);
  const basis = (text) => (text === "0" ? "0%" : text);
  if (parts.length === 1 && number(parts[0])) return `${parts[0]} 1 0%`;
  if (parts.length === 2 && number(parts[0]) && number(parts[1])) return `${parts[0]} ${parts[1]} 0%`;
  if (parts.length === 3 && number(parts[0]) && number(parts[1])) return `${parts[0]} ${parts[1]} ${basis(parts[2])}`;
  return null;
}

export function alike(property, a, b) {
  if (a === b) return true;
  if (property === "flex" && a !== null && b !== null) {
    const [x, y] = [flexOf(a), flexOf(b)];
    return x !== null && x === y;
  }
  const count = SIDES[property] ?? AXES[property];
  if (count === undefined || a === null || b === null) return false;
  const expand = (value) => {
    const parts = splitTop(value, " ");
    if (parts.length === 0 || parts.length > count) return null;
    const [top, right = top, bottom = top, left = right] = parts;
    return (count === 4 ? [top, right, bottom, left] : [top, right]).join(" ");
  };
  const [x, y] = [expand(a), expand(b)];
  return x !== null && x === y;
}

/**
 * What two states of the stylesheets draw apart: for each element, in each state and for each pseudo element, the properties whose
 * cascaded value differs. before and after map the name of an element to {state → Map(property → value)}; a state one side lacks
 * reads as empty. Two values of one property that differ only in the form of a shorthand draw the same. Returns
 * [{element, state, property, before, after}].
 */
export function differences(before, after) {
  const out = [];
  for (const element of new Set([...before.keys(), ...after.keys()])) {
    const states = new Set([...Object.keys(before.get(element) ?? {}), ...Object.keys(after.get(element) ?? {})]);
    for (const state of states) {
      const a = before.get(element)?.[state] ?? new Map();
      const b = after.get(element)?.[state] ?? new Map();
      for (const property of new Set([...a.keys(), ...b.keys()])) {
        const [x, y] = [a.get(property) ?? null, b.get(property) ?? null];
        // A side of a margin or a padding at 0 draws what no declaration of it draws, its initial value, while the element has no
        // declaration of the side in another form, as margin-inline-start (F1987-45.34).
        const initial = (value, other) => value === "0" && other === null && SIDE_LONGHANDS.has(property) && !logicalOf(property).some((name) => a.has(name) || b.has(name));
        if (initial(x, y) || initial(y, x)) continue;
        if (!alike(property, x, y)) out.push({ element, state, property, before: x, after: y });
      }
    }
  }
  return out;
}
