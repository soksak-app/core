// Imports the flexbox fixtures of taffy (https://github.com/DioxusLabs/taffy, MIT, LICENSE-taffy) as cases: each fixture whose styles a
// case can hold (style.mjs) gives its tree, and Chrome gives the rects again with scrollbars of no room and each text as a leaf of its
// widths. A fixture that a case cannot hold is counted under its reason.
//
//   node packages/layout/css/import-taffy.mjs <checkout of taffy>
import { execFileSync } from "node:child_process";
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { inChrome, measure } from "./chrome.mjs";
import { PROPERTIES, caseValue } from "./style.mjs";
import { writeCases } from "./cases.mjs";

/** The folders of fixtures of the layouts that the engine has. */
const FOLDERS = ["flex", "leaf"];
/** The properties that paint and place nothing. */
const PAINT = /^(color|background.*|border-(top|right|bottom|left)-(style|color)|border-image.*)$/;

/** The page side: the specified longhands, the text and the children of each element of the fixture. */
function readFixtures(texts) {
  const read = (element) => ({
    tag: element.tagName,
    // default: an element without a style attribute specifies none.
    written: element.getAttribute("style") ?? "",
    style: Object.fromEntries(Array.from(element.style, (property) => [property, element.style.getPropertyValue(property)])),
    text: element.childElementCount === 0 ? element.textContent : "",
    mixed: element.childElementCount > 0 && Array.from(element.childNodes).some((node) => node.nodeType === Node.TEXT_NODE && node.textContent.trim() !== ""),
    children: Array.from(element.children, read),
  });
  return texts.map((text) => {
    const page = new DOMParser().parseFromString(text, "text/html");
    const root = page.getElementById("test-root");
    const viewport = root.parentElement.classList.contains("viewport") ? read(root.parentElement).style : {};
    return { root: read(root), viewport };
  });
}

/** The size of a viewport of a fixture: px, or null for the content. */
function seatLength(text) {
  if (text === undefined || text === "max-content") return null;
  const value = caseValue("width", text);
  if (typeof value !== "number") throw new Error(`viewport ${text}`);
  return value;
}

/**
 * The measure of a text in the font Ahem of 10 px, whose every glyph is 10 px wide and high: the width of the text on one line, the height
 * of that line, and the width of its longest word, where a zero width space or a space ends a word.
 */
function textMeasure(text) {
  const line = text.trim().replace(/\s+/g, " ");
  const words = line.split(/[​ ]/);
  return [10 * line.replaceAll("​", "").length, 10, 10 * Math.max(...words.map((word) => word.length))];
}

/** The tree of a fixture with the box sizing as its test base stylesheet gives it; a reason that a case cannot hold it is thrown. */
function treeOf(element, boxSizing, measures, id = "0") {
  if (element.tag !== "DIV") throw new Error(`element ${element.tag.toLowerCase()}`);
  if (element.mixed) throw new Error("text beside elements");
  // Chrome drops a property that it does not know, so the text of the attribute tells it.
  if (/flex-line-count/.test(element.written)) throw new Error("property flex-line-count");
  const style = { display: "flex", "box-sizing": boxSizing, position: "relative" };
  for (const [property, text] of Object.entries(element.style)) {
    if (PAINT.test(property)) continue;
    if (PROPERTIES[property] === undefined) throw new Error(`property ${property}`);
    const value = caseValue(property, text);
    if (value === undefined) throw new Error(`value ${property}: ${text}`);
    style[property] = value;
  }
  if (element.text.trim() !== "") measures[id] = textMeasure(element.text);
  const children = element.children.map((child, index) => treeOf(child, boxSizing, measures, `${id}/${index}`));
  return { id, style, ...(children.length > 0 ? { children } : {}) };
}

/**
 * The differences between the rects of a case and the rects that taffy holds for the fixture (tests/xml), which its own generator read in
 * another Chrome: a check of this tool by a second one. taffy writes each rect relative to its holder and, unless the fixture says no,
 * rounded at its edges.
 */
function taffyDifferences(checkout, name, rects) {
  const text = readFileSync(join(checkout, "tests/xml", `${name}__border_box_ltr.xml`), "utf8");
  const rounded = /use-rounding="true"/.test(text);
  const edge = (value) => (rounded ? Math.round(value) : value);
  const differences = [];
  const open = [];
  const counts = [0];
  for (const [, close, attributes, ends] of text.slice(text.indexOf("<expectations>")).matchAll(/<(\/?)node([^>]*?)(\/?)>/g)) {
    if (close === "/") {
      open.pop();
      counts.pop();
      continue;
    }
    const index = counts[counts.length - 1]++;
    const id = open.length === 0 ? "0" : `${open[open.length - 1]}/${index}`;
    const want = Object.fromEntries(Array.from(attributes.matchAll(/([\w-]+)="([^"]*)"/g), ([, key, value]) => [key, Number(value)]));
    const rect = rects[id];
    const holder = open.length === 0 ? { x: 0, y: 0 } : rects[open[open.length - 1]];
    if (rect === undefined) differences.push(`${id} is not in the case`);
    else if (rect !== null && holder !== null) {
      const got = { x: edge(rect.x) - edge(holder.x), y: edge(rect.y) - edge(holder.y), width: edge(rect.x + rect.w) - edge(rect.x), height: edge(rect.y + rect.h) - edge(rect.y) };
      for (const key of ["x", "y", "width", "height"]) if (Math.abs(got[key] - want[key]) > 1 / 64) differences.push(`${id} ${key} ${got[key]}, taffy ${want[key]}`);
    }
    if (ends === "") {
      open.push(id);
      counts.push(0);
    }
  }
  return differences;
}

const checkout = process.argv[2];
if (checkout === undefined) throw new Error("usage: import-taffy.mjs <checkout of taffy>");
const fixtures = FOLDERS.flatMap((folder) => readdirSync(join(checkout, "test_fixtures", folder)).filter((name) => name.endsWith(".html") && !name.startsWith("x")).sort()
  .map((name) => ({ name: `${folder}/${name.slice(0, -".html".length)}`, text: readFileSync(join(checkout, "test_fixtures", folder, name), "utf8") })));
const read = await inChrome(readFixtures, [fixtures.map((each) => each.text)]);
const left = new Map();
const pairs = [];
for (const [index, { name }] of fixtures.entries()) {
  try {
    pairs.push(["border-box", "content-box"].map((boxSizing) => {
      const measures = {};
      const tree = treeOf(read[index].root, boxSizing, measures);
      const { width, height } = read[index].viewport;
      return { name: `${name} ${boxSizing}`, seat: { w: seatLength(width), h: seatLength(height) }, tree, measure: measures };
    }));
  } catch (error) {
    left.set(error.message, [...(left.get(error.message) ?? []), name]);
  }
}
// The content-box form of a fixture says the same as its border-box form unless Chrome gives it other rects.
const content = await measure(pairs.map(([, each]) => each));
const border = await measure(pairs.map(([each]) => each));
const cases = pairs.flatMap(([first, second], index) => (JSON.stringify(border[index].rects) === JSON.stringify(content[index].rects) ? [first] : [first, second]));
const commit = execFileSync("git", ["-C", checkout, "rev-parse", "HEAD"], { encoding: "utf8" }).trim();
await writeCases("taffy.json", {
  summary: "The flexbox fixtures of taffy as cases (import-taffy.mjs): the trees of its fixtures, the rects of Chrome.",
  source: { repository: "https://github.com/DioxusLabs/taffy", commit, license: "MIT, LICENSE-taffy", folders: FOLDERS.map((folder) => `test_fixtures/${folder}`) },
}, cases);
console.log(`${fixtures.length} fixtures, ${pairs.length} imported as ${cases.length} cases`);
for (const [reason, names] of [...left].sort((a, b) => b[1].length - a[1].length)) console.log(`  left out, ${reason}: ${names.length}`);
const apart = pairs.map(([{ name }], index) => [name, taffyDifferences(checkout, name.slice(0, -" border-box".length), border[index].rects)]).filter(([, differences]) => differences.length > 0);
console.log(`${pairs.length - apart.length} of ${pairs.length} border-box cases have the rects of tests/xml`);
for (const [name, differences] of apart) console.log(`  ${name}: ${differences.slice(0, 3).join("; ")}`);
