// Reads the regions of the workbench (docs/spec/regions, docs/spec/cases/regions, F2190) in Chrome: the page draws the tree of each case
// with its generated components, each leaf gets the size that the case gives it, and Chrome places the elements by the generated
// stylesheets alone. The elements with their styles are a case (README.md), kept when Chrome gives the bare tree of styles the same
// rects as the page. The rects that the case of the region states by hand are compared with those of Chrome, and each difference printed.
//
//   node packages/layout/css/region-cases.mjs [--write] [--json <file>] <commit>...
//
// Without --write it writes no case. The files of each commit are read from git into build/layout-css, so a change that no commit holds
// gives no case.
import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, readdirSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { inChrome, measure } from "./chrome.mjs";
import { PROPERTIES, caseValue } from "./style.mjs";
import { writeCases } from "./cases.mjs";

const ROOT = fileURLToPath(new URL("../../../", import.meta.url));
const SHEETS = ["app.css", "home.css", "settings.css"];
/** The value that a property has when no rule sets it, as a case leaves it out. */
const INITIAL = Object.freeze({ "flex-direction": "row", "flex-wrap": "nowrap", "flex-grow": 0, "flex-shrink": 1, "align-items": "normal", "align-self": "auto",
  "align-content": "normal", "justify-content": "normal", "overflow-x": "visible", "overflow-y": "visible", "max-width": "none", "max-height": "none", "flex-basis": "auto",
  width: "auto", height: "auto", "min-width": "auto", "min-height": "auto", top: "auto", right: "auto", bottom: "auto", left: "auto" });

/** The elements of the page for each case of the region of root: their markup with the path of each drawn node, or why the page has none. */
async function drawRegions(root) {
  const load = (path) => import(pathToFileURL(join(root, path)).href);
  const { JSDOM } = createRequire(join(ROOT, "packages/workbench/package.json"))("jsdom");
  const { SpecSurface, SpecDispatcher } = await load("packages/workbench/spec-surface.js");
  const { generatedSpecKinds } = await load("packages/workbench/spec-kinds.js");
  const { cardSpecSurfaceElement } = await load("packages/workbench/components-card.js");
  const { defaultTokens } = await load("packages/workbench/theme-tokens.js");
  const { installChromeMetrics } = await load("packages/workbench/chrome-metrics.js");
  // The custom properties that the page sets on its root when it starts, under the default theme.
  const page = new JSDOM("<!doctype html><html></html>").window.document.documentElement;
  installChromeMetrics(page);
  for (const [name, value] of Object.entries(defaultTokens())) page.style.setProperty(name, value);
  const tokens = page.style.cssText;
  const spec = (path) => JSON.parse(readFileSync(join(root, "docs/spec", path), "utf8"));
  const drawn = [];
  for (const file of readdirSync(join(root, "docs/spec/cases/regions")).sort()) {
    const { region, lengths, cases } = spec(`cases/regions/${file}`);
    for (const each of cases) {
      const entry = { name: `${region}: ${each.name}`, region, seat: each.seat, lengths, measure: each.measure, hand: each.rects };
      drawn.push(entry);
      try {
        const surface = new SpecSurface("core", region, spec(`regions/${region}.json`));
        const errors = [];
        surface.offer("ui.state", { surface: region, revision: 1, state: each.state, lists: {} }, (_reply, error) => { if (error) errors.push(error.message); });
        surface.frame();
        const tree = surface.tree();
        errors.push(...surface.problems());
        const { window } = new JSDOM("<!doctype html><body></body>");
        const dispatcher = new SpecDispatcher("the page", (text) => errors.push(text), generatedSpecKinds());
        const boxes = new Map();
        const nothing = () => null;
        const ctx = { report: (text) => errors.push(text), press: nothing, select: nothing, draft: nothing, key: () => false, commit: nothing, boxes, list: nothing };
        const element = cardSpecSurfaceElement(window.document);
        element.replaceChildren(...dispatcher.draw(window.document, region, tree, ctx));
        if (errors.length > 0) throw new Error([...new Set(errors)].join("; "));
        for (const [path, el] of boxes) el.dataset.node = path;
        entry.html = element.outerHTML;
      } catch (error) {
        entry.missing = error instanceof TypeError ? error.stack.split("\n").slice(0, 2).join(" ").replace(/\(file:.*\/packages/, "(packages") : error.message;
      }
    }
  }
  return { drawn, tokens };
}

/** The page side: the rects of the elements of each case, and the tree of their styles. */
function layRegions(entries, properties, tokens) {
  const read = (element, id, measure, sizes, notes) => {
    const styles = element.computedStyleMap();
    const style = Object.fromEntries(properties.map((property) => [property, styles.get(property).toString()]));
    // The computed width of a border of no style is its initial width, and the border takes no room.
    for (const side of ["top", "right", "bottom", "left"]) if (["none", "hidden"].includes(styles.get(`border-${side}-style`).toString())) style[`border-${side}-width`] = "0px";
    const leaf = element.dataset.leaf === "true";
    if (leaf) sizes[id] = measure[id];
    const children = leaf ? [] : Array.from(element.children);
    for (const pseudo of ["::before", "::after"]) if (!leaf && getComputedStyle(element, pseudo).content !== "none" && getComputedStyle(element, pseudo).position !== "absolute") notes.push(`${id}: a box ${pseudo}`);
    if (!leaf && Array.from(element.childNodes).some((node) => node.nodeType === Node.TEXT_NODE && node.textContent.trim() !== "")) notes.push(`${id || "the root"}: a text that the case gives no size`);
    let unnamed = 0;
    return { id, style, children: children.map((child) => read(child, child.dataset.node ?? `${id}#${unnamed++}`, measure, sizes, notes)) };
  };
  const rules = Array.from(document.styleSheets).flatMap((sheet) => Array.from(sheet.cssRules)).filter((rule) => rule instanceof CSSStyleRule && !/::/.test(rule.selectorText))
    .map((rule) => ({ selectorText: rule.selectorText, text: rule.cssText.slice(rule.cssText.indexOf("{")) }));
  return entries.map(({ html, seat, lengths, measure }) => {
    const viewport = document.createElement("section");
    viewport.style.cssText = `position:absolute;left:0;top:0;display:block;width:${seat.w}px;height:${seat.h === null ? "auto" : `${seat.h}px`}`;
    viewport.innerHTML = html;
    const root = viewport.firstElementChild;
    // The lengths of the case stand on the root of the page, where the stylesheets compute a length from others.
    document.documentElement.style.cssText = tokens;
    for (const [name, length] of Object.entries(lengths)) document.documentElement.style.setProperty(`--${name}`, `${length}px`);
    document.body.append(viewport);
    const notes = [];
    const spare = [];
    // A token of no value makes its declaration invalid. One that a place reads has to be a length of the case; a color gets one here, as
    // a border shorthand of a missing color has no width either.
    for (const rule of rules) {
      const matched = [root, ...root.querySelectorAll("*")].filter((element) => element.matches(rule.selectorText));
      if (matched.length === 0) continue;
      for (const [declared, value] of Array.from(rule.text.matchAll(/(?:^|;|\{)\s*([\w-]+):([^;}]*)/g), ([, name, held]) => [name, held])) {
        for (const [, name] of value.matchAll(/var\((--[\w-]+)/g)) {
          if (matched.every((element) => getComputedStyle(element).getPropertyValue(name) !== "")) continue;
          if (/^(border|background|color|box-shadow|outline|fill|stroke)/.test(declared)) root.style.setProperty(name, "transparent");
          else if (/^(width|height|min-|max-|padding|margin|gap|row-gap|column-gap|flex|top|right|bottom|left|inset)/.test(declared)) notes.push(`${declared} reads ${name}, which the case does not give`);
        }
      }
    }
    for (const [path, [width, height]] of Object.entries(measure)) {
      const element = root.querySelector(`[data-node="${CSS.escape(path)}"]`);
      if (element === null) {
        spare.push(path);
        continue;
      }
      // The measure of a leaf is its whole box, so its padding and border are in it. Its content gives way to a narrower holder
      // (docs/spec/spec-layout.md#leaves), as a leaf of chrome.mjs of the least width 0.
      const content = document.createElement("canvas");
      content.width = 1;
      content.height = 1;
      content.style.cssText = `all:initial;display:block;width:${width}px;height:${height}px;max-width:100%`;
      let box = element;
      if (["INPUT", "TEXTAREA", "SELECT", "svg", "IMG", "BUTTON"].includes(element.tagName)) {
        // A replaced or a form element has a size of its own, so a div of its computed styles stands in its place.
        const styles = element.computedStyleMap();
        box = document.createElement("div");
        box.dataset.node = path;
        for (const property of properties) box.style.setProperty(property, styles.get(property).toString());
        element.replaceWith(box);
      }
      box.dataset.leaf = "true";
      box.replaceChildren(content);
      for (const side of ["padding", "border-width"]) box.style.setProperty(side, "0", "important");
      if (getComputedStyle(box).display !== "none") box.style.setProperty("display", "block", "important");
    }
    const origin = root.getBoundingClientRect();
    const rects = {};
    const sizes = {};
    const tree = read(root, "", measure, sizes, notes);
    for (const element of [root, ...root.querySelectorAll("[data-node]")]) {
      const box = element.getBoundingClientRect();
      rects[element.dataset.node ?? ""] = element.getClientRects().length === 0 ? null : { x: box.x - origin.x, y: box.y - origin.y, w: box.width, h: box.height };
    }
    viewport.remove();
    return { rects, tree, sizes, notes, spare };
  });
}

/** The tree of a case for the styles that Chrome computed, or the reasons why a case cannot hold it. */
function caseTree(node, sizes, reasons) {
  const style = {};
  const leaf = sizes[node.id] !== undefined;
  for (const property of Object.keys(PROPERTIES)) {
    const text = node.style[property];
    // Chrome computes flex-start as flow-start.
    let value = caseValue(property, /gap$/.test(property) && text === "normal" ? "0px" : text.replace(/^flow-(start|end)$/, "flex-$1"));
    // A holder that lays its children out as a flex box is one inside a line or not, and the inside of a leaf places nothing.
    if (property === "display" && (text === "inline-flex" || (leaf && text !== "none") || (node.children.length === 0 && text !== "none"))) value = "flex";
    if (property === "position" && text === "static") value = "relative";
    // The case is kept only when the place in the window is the place in the holder too.
    if (property === "position" && text === "fixed") value = "absolute";
    if (/^overflow-/.test(property) && text === "auto") value = "scroll";
    if (/^overflow-/.test(property) && text === "clip") value = "visible";
    if (value === undefined) {
      if (property === "aspect-ratio" && text === "auto") continue;
      reasons.push(`${property}: ${text}`);
      continue;
    }
    // default: a length of no entry of INITIAL is 0 at first.
    if (["display", "box-sizing", "position"].includes(property) || value !== (INITIAL[property] ?? 0)) style[property] = value;
  }
  const children = node.children.map((child) => caseTree(child, sizes, reasons));
  return { id: node.id, style, ...(children.length > 0 ? { children } : {}) };
}

// A node that the tree does not draw and one that has no box are both without a place.
const same = (a, b) => (a == null || b == null ? a == b : ["x", "y", "w", "h"].every((key) => a[key] === b[key]));
const text = (rect) => (rect == null ? "no box" : `x ${rect.x} y ${rect.y} w ${rect.w} h ${rect.h}`);

/** Reads the regions of root: the cases that hold, and a report of each case of a region. */
async function regionsOf(root) {
  const { drawn, tokens } = await drawRegions(root);
  const ready = drawn.filter((entry) => entry.html !== undefined);
  const sheets = SHEETS.map((name) => `<style>${readFileSync(join(root, "packages/workbench", name), "utf8")}</style>`).join("");
  const laid = await inChrome(layRegions, [ready.map(({ html, seat, lengths, measure: sizes }) => ({ html, seat, lengths, measure: sizes })), Object.keys(PROPERTIES), tokens], sheets);
  for (const [index, entry] of ready.entries()) {
    const { rects, tree, sizes, notes, spare } = laid[index];
    entry.page = rects;
    entry.spare = spare;
    entry.differences = Object.entries(entry.hand).filter(([path, rect]) => !same(rect, rects[path])).map(([path, rect]) => ({ path, hand: rect, chrome: rects[path] }));
    const reasons = [...notes];
    const bare = caseTree(tree, sizes, reasons);
    if (reasons.length > 0) entry.reasons = [...new Set(reasons)];
    else entry.case = { name: entry.name, seat: entry.seat, tree: bare, measure: Object.fromEntries(Object.entries(sizes).map(([id, [w, h]]) => [id, [w, h, 0]])) };
  }
  const held = ready.filter((entry) => entry.case !== undefined);
  const answers = await measure(held.map((entry) => entry.case));
  for (const [index, entry] of held.entries()) {
    const { rects, error } = answers[index];
    const apart = error !== undefined ? [error] : Object.entries(entry.page).filter(([path, rect]) => !same(rect, rects[path])).map(([path, rect]) => `${path || "the root"}: ${text(rects[path])}, the page ${text(rect)}`);
    if (apart.length > 0) {
      entry.reasons = apart;
      delete entry.case;
    }
  }
  return drawn;
}

const argv = process.argv.slice(2);
const write = argv.includes("--write");
const json = argv.includes("--json") ? argv[argv.indexOf("--json") + 1] : null;
const names = argv.filter((each, index) => !each.startsWith("--") && argv[index - 1] !== "--json");
if (names.length === 0) throw new Error("usage: region-cases.mjs [--write] [--json <file>] <commit>...");
const report = [];
const cases = new Map();
const commits = [];
const git = (args, options) => execFileSync("git", ["-C", ROOT, ...args], { maxBuffer: 1 << 28, ...options });
for (const branch of names) {
  const commit = git(["rev-parse", "--verify", `${branch}^{commit}`], { encoding: "utf8" }).trim();
  const root = join(ROOT, "build/layout-css/regions", commit);
  rmSync(root, { recursive: true, force: true });
  mkdirSync(root, { recursive: true });
  // The workbench finds the other packages of its workspace at the same commit.
  const folders = git(["ls-tree", "-r", "--name-only", commit, "packages"], { encoding: "utf8" }).split("\n").filter((path) => /^packages\/(workbench|plugin-api|soksak)\/(.*\/)?package\.json$/.test(path)).map((path) => path.slice(0, -"/package.json".length));
  // An index of its own keeps the index of this checkout as it is.
  git(["--work-tree", root, "checkout", commit, "--", "packages/workbench", "packages/plugin-api", "packages/soksak", "docs/spec/regions", "docs/spec/cases/regions"], { env: { ...process.env, GIT_INDEX_FILE: join(root, "index") } });
  for (const folder of folders) {
    const { name } = JSON.parse(readFileSync(join(root, folder, "package.json"), "utf8"));
    if (typeof name !== "string") continue;
    const link = join(root, "node_modules", name);
    mkdirSync(dirname(link), { recursive: true });
    symlinkSync(join(root, folder), link);
  }
  commits.push({ branch, commit });
  for (const entry of await regionsOf(root)) {
    report.push({ branch, commit, ...entry, html: undefined });
    if (entry.case === undefined) continue;
    const held = cases.get(entry.name);
    // Two checkouts may hold one case of one region; a case that differs between them keeps the name of its branch.
    if (held === undefined) cases.set(entry.name, entry.case);
    else if (JSON.stringify(held) !== JSON.stringify(entry.case)) cases.set(`${entry.name} (${branch})`, { ...entry.case, name: `${entry.name} (${branch})` });
  }
}
for (const branch of new Set(report.map((entry) => entry.branch))) {
  const all = report.filter((entry) => entry.branch === branch);
  console.log(`== ${branch} ${all[0].commit.slice(0, 10)}`);
  for (const region of new Set(all.map((entry) => entry.region))) {
    const own = all.filter((entry) => entry.region === region);
    const drawn = own.filter((entry) => entry.page !== undefined);
    const rects = drawn.reduce((sum, entry) => sum + Object.keys(entry.hand).length, 0);
    const apart = drawn.reduce((sum, entry) => sum + entry.differences.length, 0);
    console.log(`${region}: ${own.length} cases, ${drawn.length} drawn, ${own.filter((entry) => entry.case !== undefined).length} held as cases, ${rects - apart} of ${rects} hand rects as Chrome`);
    for (const missing of new Set(own.filter((entry) => entry.missing !== undefined).map((entry) => entry.missing))) console.log(`  not drawn: ${missing}`);
    for (const entry of drawn) {
      for (const { path, hand, chrome } of entry.differences) console.log(`  ${entry.name} ${path}: by hand ${text(hand)}, Chrome ${text(chrome)}`);
      if (entry.spare.length > 0) console.log(`  ${entry.name}: the case measures ${entry.spare.join(", ")}, which the page does not draw`);
      if (entry.reasons !== undefined) console.log(`  ${entry.name} is no case: ${entry.reasons.slice(0, 4).join("; ")}${entry.reasons.length > 4 ? `; ${entry.reasons.length - 4} more` : ""}`);
    }
  }
}
if (json !== null) writeFileSync(json, `${JSON.stringify(report, null, 1)}\n`);
if (write) {
  await writeCases("regions.json", { summary: "The regions of the workbench as cases (region-cases.mjs): the elements that the page draws with the styles of its generated components, the leaves at the sizes of the region cases, the rects of Chrome.", source: commits }, [...cases.values()]);
  console.log(`wrote ${cases.size} cases`);
}
