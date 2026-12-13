// The form of a style of a case (README.md): the properties of CSS that a case may name, by their CSS names without shorthands, and the
// values of each. The tools of this folder write no other property and no other value, and a test holds every case to it.
import { PLAIN } from "./chrome.mjs";

const LENGTH = { number: true, percent: true };
const SIZE = { ...LENGTH, words: ["auto"] };
const LIMIT = { ...LENGTH, words: ["none"] };
const COUNT = { number: true };
const ITEMS = ["normal", "stretch", "flex-start", "flex-end", "start", "end", "center", "baseline"];
const CONTENT = ["normal", "stretch", "flex-start", "flex-end", "start", "end", "center", "space-between", "space-around", "space-evenly"];
const SIDES = ["top", "right", "bottom", "left"];
const sides = (name, form) => Object.fromEntries(SIDES.map((side) => [name(side), form]));

/** The values of each property: numbers (px, or plain for flex-grow, flex-shrink and aspect-ratio), percentages "50%" and keywords. */
export const PROPERTIES = Object.freeze({
  display: { words: ["flex", "none"] },
  "box-sizing": { words: ["border-box", "content-box"] },
  position: { words: ["relative", "absolute"] },
  ...sides((side) => side, SIZE),
  "overflow-x": { words: ["visible", "hidden", "scroll"] },
  "overflow-y": { words: ["visible", "hidden", "scroll"] },
  "flex-direction": { words: ["row", "column", "row-reverse", "column-reverse"] },
  "flex-wrap": { words: ["nowrap", "wrap", "wrap-reverse"] },
  "flex-grow": COUNT,
  "flex-shrink": COUNT,
  "flex-basis": SIZE,
  width: SIZE,
  height: SIZE,
  "min-width": SIZE,
  "min-height": SIZE,
  "max-width": LIMIT,
  "max-height": LIMIT,
  "aspect-ratio": COUNT,
  ...sides((side) => `margin-${side}`, SIZE),
  ...sides((side) => `padding-${side}`, LENGTH),
  ...sides((side) => `border-${side}-width`, COUNT),
  "row-gap": LENGTH,
  "column-gap": LENGTH,
  "align-items": { words: ITEMS },
  "align-self": { words: ["auto", ...ITEMS] },
  "align-content": { words: CONTENT },
  "justify-content": { words: CONTENT },
});

/** The properties that every node states: their CSS initial values (inline, content-box, static) lay out no flex box. */
export const STATED = Object.freeze(["display", "box-sizing", "position"]);

/** The value of a case for the text that CSS writes for property, or undefined when a case cannot hold it. */
export function caseValue(property, text) {
  const form = PROPERTIES[property];
  if (form === undefined) return undefined;
  const number = /^(-?(?:\d+\.?\d*|\.\d+)(?:e[+-]?\d+)?)(px|%)?$/.exec(text);
  if (number !== null) {
    if (number[2] === "%") return form.percent ? `${Number(number[1])}%` : undefined;
    if (!form.number) return undefined;
    const plain = PLAIN.includes(property);
    if (plain === (number[2] === "px")) return undefined;
    return Number(number[1]);
  }
  const ratio = property === "aspect-ratio" ? /^([\d.]+) \/ ([\d.]+)$/.exec(text) : null;
  if (ratio !== null) return Number(ratio[1]) / Number(ratio[2]);
  return form.words?.includes(text) ? text : undefined;
}

/** What a node of a case states against the form, one text per finding. */
export function styleFindings(node) {
  const findings = STATED.filter((property) => node.style[property] === undefined).map((property) => `${node.id}: no ${property}`);
  for (const [property, value] of Object.entries(node.style)) {
    const text = typeof value === "number" && !PLAIN.includes(property) ? `${value}px` : String(value);
    if (caseValue(property, text) !== value) findings.push(`${node.id}: ${property} ${JSON.stringify(value)} is no value of a case`);
  }
  return findings;
}
