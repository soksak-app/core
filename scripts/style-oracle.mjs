// The selectors of the stylesheets of the page (F1987-27.93): their parts, the keys an element must carry for one to match it, and
// the specificity that ranks them. jsdom matches a selector against an element (scripts/page-dom.mjs reads every element of the
// recorded page cases); this module reads the text of the selectors, which the cascade of scripts/style-oracle.mjs ranks.
/** Splits text at each separator outside parentheses, brackets and quotes. */
export function splitTop(text, separator) {
  const parts = [];
  let depth = 0;
  let quote = null;
  let start = 0;
  for (let i = 0; i < text.length; i++) {
    const ch = text[i];
    if (quote !== null) {
      if (ch === "\\") i++;
      else if (ch === quote) quote = null;
    } else if (ch === '"' || ch === "'") quote = ch;
    else if (ch === "(" || ch === "[") depth++;
    else if (ch === ")" || ch === "]") depth--;
    else if (ch === separator && depth === 0) {
      parts.push(text.slice(start, i));
      start = i + 1;
    }
  }
  parts.push(text.slice(start));
  return parts.map((part) => part.trim()).filter((part) => part !== "");
}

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
