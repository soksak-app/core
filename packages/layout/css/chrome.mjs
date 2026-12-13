// Lays trees of CSS styles with leaves of fixed sizes out in headless Chrome and returns the rect of each node (README.md): the answer of
// Chrome is the answer that the layout engine must give. The method is that of the test generator of taffy (scripts/gentest of
// https://github.com/DioxusLabs/taffy, MIT): each tree stands at the start of a flex viewport of the size of its seat, and the rects are
// read unrounded by getBoundingClientRect.
import { execFile } from "node:child_process";
import { existsSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const BROWSER = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";
const WORK = fileURLToPath(new URL("../../../build/layout-css/", import.meta.url));

/** The properties of a style whose numbers are plain numbers; a number of every other property is a length in px. */
export const PLAIN = ["flex-grow", "flex-shrink", "aspect-ratio"];

/** The value of a property of a case as CSS writes it. */
export const cssValue = (property, value) => (typeof value === "number" && !PLAIN.includes(property) ? `${value}px` : String(value));

/** The page side of measure: it runs in Chrome and has no name of this module but PLAIN. */
function layCases(cases, PLAIN) {
  const value = (property, given) => (typeof given === "number" && !PLAIN.includes(property) ? `${given}px` : String(given));
  const set = (element, property, given) => {
    element.style.setProperty(property, value(property, given));
    if (element.style.getPropertyValue(property) === "") throw new Error(`Chrome takes no ${property}: ${value(property, given)}`);
  };
  const build = (node, measure, elements) => {
    if (elements.has(node.id)) throw new Error(`the id ${node.id} stands twice`);
    const element = document.createElement("div");
    elements.set(node.id, element);
    for (const [property, given] of Object.entries(node.style)) set(element, property, given);
    const size = measure[node.id];
    if (size !== undefined) {
      // The content of a leaf: a replaced box of its width and height. Its least width is the third number of the measure, the width of
      // its longest word, else its width. A replaced box of a max-width in percent adds only its min-width to the min-content width
      // (CSS Sizing 3, 5.2.2), so the leaf gives way to a narrower holder as a text does, at a height that the case keeps.
      const [width, height, least = width] = size;
      if (element.style.display !== "none") element.style.display = "block";
      const content = document.createElement("canvas");
      content.width = 1;
      content.height = 1;
      content.style.cssText = `display:block;width:${width}px;height:${height}px;min-width:${least}px;max-width:${least < width ? "100%" : "none"}`;
      element.append(content);
    }
    for (const child of node.children ?? []) element.append(build(child, measure, elements));
    return element;
  };
  return cases.map(({ name, seat, tree, measure = {} }) => {
    const viewport = document.createElement("section");
    viewport.style.width = seat.w === null ? "max-content" : `${seat.w}px`;
    viewport.style.height = seat.h === null ? "max-content" : `${seat.h}px`;
    const elements = new Map();
    try {
      viewport.append(build(tree, measure, elements));
    } catch (error) {
      return { name, error: error.message };
    }
    document.body.append(viewport);
    const origin = viewport.getBoundingClientRect();
    const rects = {};
    for (const [id, element] of elements) {
      // A node of display none, and a node under it, has no box.
      if (element.getClientRects().length === 0) {
        rects[id] = null;
        continue;
      }
      const box = element.getBoundingClientRect();
      rects[id] = { x: box.x - origin.x, y: box.y - origin.y, w: box.width, h: box.height };
      if (getComputedStyle(element).overflowY === "scroll") rects[id].content = element.scrollHeight;
    }
    viewport.remove();
    return { name, rects };
  });
}

const STYLE = `body { margin: 0; }
section { position: absolute; left: 0; top: 0; display: flex; align-items: start; justify-content: start; }
section div { border: 0 solid; scrollbar-width: none; }`;

/** The text that a script element holds without ending at a tag of its own. */
const scriptText = (value) => JSON.stringify(value).replaceAll("<", "\\u003c");

/**
 * Runs run(...args) in a page of head and returns its JSON value. run is sent as its source text, so it reads no name of its module. The
 * answer is the content of the element that the page writes last; an error of the page is an error here.
 */
export async function inChrome(run, args, head = "") {
  if (!existsSync(BROWSER)) throw new Error(`the layout is read in ${BROWSER}, which is not installed`);
  // A profile and a page of their own let two runs stand side by side.
  const folder = join(WORK, `${process.pid}-${(inChrome.runs = (inChrome.runs ?? 0) + 1)}`);
  mkdirSync(folder, { recursive: true });
  const page = join(folder, "page.html");
  writeFileSync(page, `<!doctype html><html><head><meta charset="utf-8">${head}</head><body><script>
let answer;
try { answer = { value: (${run})(...${scriptText(args)}) }; } catch (error) { answer = { error: String(error.stack ?? error) }; }
document.body.replaceChildren();
document.documentElement.dataset.answer = btoa(Array.from(new TextEncoder().encode(JSON.stringify(answer)), (byte) => String.fromCharCode(byte)).join(""));
</script></body></html>`);
  try {
    // Chrome can write the whole page and then end with an error, when its own watchdog stops a close that hangs. So the answer decides: the
    // quote that ends it tells that it is whole, and the error of Chrome counts for a page that wrote none.
    const { error: ended, text } = await new Promise((done) => execFile(BROWSER, ["--headless=new", "--disable-gpu", "--no-first-run", "--force-device-scale-factor=1",
      "--allow-file-access-from-files", `--user-data-dir=${join(folder, "profile")}`, "--dump-dom", pathToFileURL(page).href],
    { encoding: "utf8", maxBuffer: 1 << 28 }, (error, stdout) => done({ error, text: stdout })));
    const found = /data-answer="([^"]*)"/.exec(text);
    if (found === null) throw new Error("the page wrote no answer", { cause: ended });
    const answer = JSON.parse(Buffer.from(found[1], "base64").toString("utf8"));
    if (answer.error !== undefined) throw new Error(`the page: ${answer.error}`);
    return answer.value;
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}

/** The rects of each case {name, seat, tree, measure} as Chrome lays it out, in the order of cases: {name, rects} or {name, error}. */
export const measure = (cases) => inChrome(layCases, [cases, PLAIN], `<style>${STYLE}</style>`);

/** The times that measureFine lays a case out larger than it is: the steps of the grid of Chrome in one px. */
const FINE = 64;

/**
 * The rects of each case as measure gives them, without the grid of Chrome: Chrome cuts each length to 1/64 px, a border to a whole px and
 * the height of a content to a whole px. Each length is laid out 64 times as long and its rects are divided by 64, so a cut is at most
 * 1/4096 px, and 1/64 px for the two others.
 */
export async function measureFine(cases) {
  const longer = (length) => (length === null ? null : length * FINE);
  const node = ({ id, style, children }) => ({
    id,
    style: Object.fromEntries(Object.entries(style).map(([property, value]) => [property, typeof value === "number" && !PLAIN.includes(property) ? value * FINE : value])),
    ...(children === undefined ? {} : { children: children.map(node) }),
  });
  const answers = await measure(cases.map(({ name, seat, tree, measure: sizes = {} }) => ({ name, seat: { w: longer(seat.w), h: longer(seat.h) }, tree: node(tree),
    measure: Object.fromEntries(Object.entries(sizes).map(([id, size]) => [id, size.map(longer)])) })));
  return answers.map(({ name, rects, error }) => (error !== undefined ? { name, error } : { name, rects: Object.fromEntries(Object.entries(rects)
    .map(([id, rect]) => [id, rect === null ? null : Object.fromEntries(Object.entries(rect).map(([key, value]) => [key, value / FINE]))])) }));
}

/** The version of the Chrome that measures. */
export async function chromeVersion() {
  return new Promise((done, fail) => execFile(BROWSER, ["--version"], { encoding: "utf8" }, (error, stdout) => (error ? fail(error) : done(stdout.trim()))));
}
