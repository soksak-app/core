// Checks that each hand parent of the gpuikit workbench adds the siblings of a part of a LEVEL in the order of their LEVEL (F1987-14.16).
//
// The page and mygo order the placed siblings of a parent by their z-index (ZIndex in mygo, which orders the siblings inside their parent
// only). GPUI has no z-index: it paints the children of a div in the order they are added, so a later child stands over an earlier one.
// The generator gives each gpuikit part of a layer below the window levels the constant LEVEL, the number of its level (LAYERS of
// scripts/generate-components.mjs), and keeps it in its parent; a level of the window floats by deferred and needs no order. A generated
// row takes its children from its caller as elements, which carry no LEVEL, so the generator cannot order them, and the order is the
// duty of the hand code that adds them. This check reads the LEVEL of every generated part and flags each child of a chain of .child
// calls whose layer is below that of an earlier sibling. A child that is no generated part of a LEVEL, such as a div, a text or another
// component, is of the layer base, 0.
//
// It reads the sources as text without a build: comments and the content of string literals are blanked first, and the children of one
// parent are the .child calls of one chain at one depth of brackets, up to the end of its statement, an item of a list or the bracket
// that closes it. A child added through .children or inside a closure belongs to another chain, so it is not compared with the siblings
// of the parent.
//
//   node scripts/check-layer-order.mjs
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { urlPath } from "./url-path.mjs";

const ROOT = urlPath(new URL("../", import.meta.url));
// The sources of the gpuikit workbench: every Rust file under src.
const GPUIKIT_SRC = "packages/workbench-gpuikit/src";

/** The text with comments blanked and the content of string literals blanked, keeping the length and the lines. */
function blanked(text) {
  let out = "";
  for (let at = 0; at < text.length;) {
    const rest = text.slice(at);
    const raw = /^r(#*)"/.exec(rest);
    let end = -1;
    if (rest.startsWith("//")) end = text.indexOf("\n", at) === -1 ? text.length : text.indexOf("\n", at);
    else if (rest.startsWith("/*")) end = text.indexOf("*/", at + 2) === -1 ? text.length : text.indexOf("*/", at + 2) + 2;
    if (end !== -1) {
      out += text.slice(at, end).replace(/[^\n]/g, " ");
      at = end;
      continue;
    }
    if (raw !== null && !/\w/.test(text[at - 1] ?? "")) {
      const close = `"${raw[1]}`;
      const stop = text.indexOf(close, at + raw[0].length);
      end = stop === -1 ? text.length : stop + close.length;
      out += `"${text.slice(at + 1, end - 1).replace(/[^\n]/g, " ")}"`;
      at = end;
      continue;
    }
    if (text[at] === "\"") {
      let stop = at + 1;
      while (stop < text.length && text[stop] !== "\"") stop += text[stop] === "\\" ? 2 : 1;
      out += `"${text.slice(at + 1, stop).replace(/[^\n]/g, " ")}"`;
      at = stop + 1;
      continue;
    }
    // A char literal of a bracket or a quote would count as code; a lifetime has no closing quote and stays.
    const char = /^'(\\.|[^\\'\n])'/.exec(rest);
    if (char !== null) {
      out += " ".repeat(char[0].length);
      at += char[0].length;
      continue;
    }
    out += text[at];
    at += 1;
  }
  return out;
}

/** The LEVEL of each generated part of the texts: a map from the type of the part to the number of its level. */
export function layersOf(texts) {
  const layers = new Map();
  for (const text of texts) {
    let type = null;
    for (const line of text.split("\n")) {
      const impl = /^impl\s+([A-Z]\w*)\s*\{/.exec(line);
      if (impl !== null) type = impl[1];
      const layer = /^\s*pub const LEVEL: u8 = (\d+);/.exec(line);
      if (layer !== null && type !== null) layers.set(type, Number(layer[1]));
    }
  }
  return layers;
}

/** The findings of the text of the Rust source file: each child added after a sibling of a higher layer, at the line of the child. */
export function auditLayerOrder(file, text, layers) {
  const code = blanked(text);
  const findings = [];
  // The highest child so far of the chain open at each depth.
  const chains = new Map();
  const close = (depth) => {
    for (const key of [...chains.keys()]) if (key >= depth) chains.delete(key);
  };
  let depth = 0;
  let line = 1;
  for (let at = 0; at < code.length; at += 1) {
    const ch = code[at];
    if (ch === "\n") line += 1;
    else if (ch === "(" || ch === "[" || ch === "{") depth += 1;
    else if (ch === ")" || ch === "]" || ch === "}") close(depth), (depth -= 1);
    else if (ch === ";" || ch === ",") close(depth);
    else if (ch === "." && code.startsWith(".child(", at)) {
      const arg = code.slice(at + ".child(".length).trimStart();
      const type = /^([A-Z]\w*)\s*(::|\{|\()/.exec(arg)?.[1];
      const name = type ?? (arg.startsWith("\"") ? "a text" : /^[\w:]+/.exec(arg)?.[0] ?? "a child");
      const layer = layers.get(type) ?? 0;
      const high = chains.get(depth);
      if (high !== undefined && layer < high.layer) {
        findings.push({ file, line, what: `adds ${name} (level ${layer}) after ${high.name} (level ${high.layer}); GPUI paints the later child over the earlier, so the siblings go in the order of their LEVEL` });
      } else if (high === undefined || layer > high.layer) chains.set(depth, { name, layer });
    }
  }
  return findings;
}

/** The Rust sources under dir, relative to the root, in a stable order. */
function rustSources(dir) {
  return readdirSync(join(ROOT, dir), { withFileTypes: true, recursive: true })
    .filter((entry) => entry.isFile() && entry.name.endsWith(".rs"))
    .map((entry) => join(entry.parentPath ?? entry.path, entry.name).slice(ROOT.length).replace(/^\//, ""))
    .sort();
}

/** The findings of the gpuikit workbench. */
export function auditRepository() {
  const files = rustSources(GPUIKIT_SRC).map((file) => ({ file, text: readFileSync(join(ROOT, file), "utf8") }));
  const layers = layersOf(files.map(({ text }) => text));
  return files.flatMap(({ file, text }) => auditLayerOrder(file, text, layers));
}

if (import.meta.url === `file://${process.argv[1]}`) {
  const findings = auditRepository();
  for (const { file, line, what } of findings) console.error(`${file}:${line}: ${what}`);
  if (findings.length > 0) process.exit(1);
  console.log("Layer order checks passed: every hand parent of gpuikit adds its layered parts in the order of their LEVEL");
}
