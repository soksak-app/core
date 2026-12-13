// Checks that the spec surface renderers lay out no node by hand (F2183, docs/spec/spec-renderer.md#dispatcher): a node of a spec surface
// is placed by the generated component of its kind and the generated root cardSpecSurface, whose layout comes from one table of
// scripts/generate-components.mjs (LAYOUT), so the page, mygo and gpuikit place it alike. A layout call (direction, flex, grow, shrink,
// basis, fill, size, gap, padding, alignment, position, a style write of one of them, or a ui box of mygo) in a renderer file outside a
// generated block is a finding, unless it stands in an adapter that ADAPTERS names with its reason. Comments are no code.
//
//   node scripts/check-spec-layout.mjs
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { urlPath } from "./url-path.mjs";
import { isProgram } from "./program.mjs";

const ROOT = urlPath(new URL("../", import.meta.url));

/** The hand-written renderer files of a spec surface on each host. The generated drawer tables (spec-kinds.js, spec_kinds.go,
 * components_spec_kinds.rs) are written by the generator whole, so they are no hand code. */
export const RENDERERS = Object.freeze([
  "packages/workbench/spec-surface.js",
  "packages/workbench/spec-host.js",
  "packages/workbench/spec-place.js",
  "packages/workbench-mygo/src/spec_surface.go",
  "packages/workbench-mygo/src/spec_host.go",
  "packages/workbench-mygo/src/spec_place.go",
  "packages/workbench-gpuikit/src/spec_surface.rs",
  "packages/workbench-gpuikit/src/components_spec.rs",
  "packages/workbench-gpuikit/src/components_spec_place.rs",
]);

/** The layout calls of each language. */
export const LAYOUT_CALLS = Object.freeze({
  js: /\.style\.(?:flex\w*|width|height|min(?:Width|Height)|max(?:Width|Height)|display|gap|padding\w*|margin\w*|align\w*|justify\w*|position|inset|top|left|right|bottom)\b|setProperty\(\s*["'](?:flex|width|height|min-|max-|display|gap|padding|margin|align|justify|position)/,
  go: /\bui\.(?:Box|Row|Column|Scroll|Grid|Stack)\(|\.(?:Grow|Shrink|Basis|FillWidth|FillHeight|Width|Height|Size|MinWidth|MinHeight|MaxWidth|MaxHeight|Gap|Padding|PaddingX|PaddingY|Margin|AlignItems|AlignSelf|Justify|Absolute|Left|Top|Wrap)\(/,
  rust: /\.(?:flex|flex_col|flex_row|flex_1|flex_auto|flex_none|flex_grow|flex_shrink|flex_shrink_0|flex_basis|flex_wrap|size_full|w_full|h_full|w|h|size|min_w|min_h|min_w_0|min_h_0|max_w|max_h|gap|p|pt|pr|pb|pl|px|py|items_start|items_center|items_end|justify_\w+|relative|absolute|top|left|right|bottom|grid|grid_cols)\(/,
});

/**
 * The adapters of a renderer that may lay out, by file and the name of their function, each with its reason. An adapter gives a node
 * no place of its own: it holds a native part of its host that no component spec can describe.
 */
export const ADAPTERS = Object.freeze({
  "packages/workbench-mygo/src/spec_place.go": Object.freeze({
    specPlaceRoot: "gives the root of a region the height of the content that the engine placed, as specPlace of the page does",
    specPlaceAt: "puts the element that each drawn node built in the absolute box of its rect of the engine, the only geometry a spec node gets on mygo; it lays out no flex",
    specPlaceContent: "gives the space of the content of a scroll the content height of the engine, so the scroll reaches its last box, which is absolute and gives it no height; the boxes keep their rects",
  }),
  "packages/workbench/spec-place.js": Object.freeze({
    clearWritten: "clears the size of the rect that the last placement wrote on a box, so a leaf is measured at the box of its component",
    measureLeaves: "frees each leaf of the engine from its holder in a box of its own content width, or of the width of its rect, to read the box that its component draws (docs/spec/spec-layout.md#leaves)",
    specPlace: "puts each drawn node in the absolute box of its rect of the engine and the content of a scroll in a space of its height; it lays out no flex",
  }),
  "packages/workbench-gpuikit/src/components_spec.rs": Object.freeze({
    spec_suggest_field: "holds the field and its suggestion list in one relative box of the width of the field, so the list stands at the caret that the box measures; the field inside keeps its generated layout",
    spec_list: "measures each row of a windowed list in a box of the column of its row, which reports the bounds of the row to the list (docs/spec/spec-renderer.md#windowed-lists); the rows keep the generated genericListRow inside",
  }),
});

const languageOf = (file) => (file.endsWith(".js") ? "js" : file.endsWith(".go") ? "go" : "rust");

/** The code of a line without its comment: a line comment, or a line inside a block comment or a doc comment, is no code. */
function codeOf(line, language, state) {
  let text = line;
  if (state.block) {
    const end = text.indexOf("*/");
    if (end < 0) return "";
    state.block = false;
    text = text.slice(end + 2);
  }
  const start = text.indexOf("/*");
  if (start >= 0 && text.indexOf("*/", start) < 0) {
    state.block = true;
    text = text.slice(0, start);
  }
  const comment = text.indexOf("//");
  return comment >= 0 ? text.slice(0, comment) : text;
}

/** The function that a line opens in language, or null: a JavaScript function, a Go func or a Rust fn. */
function functionOf(line, language) {
  const pattern = { js: /^(?:export\s+)?(?:async\s+)?function\s+(\w+)/, go: /^func\s+(?:\([^)]*\)\s*)?(\w+)/, rust: /^\s*(?:pub(?:\([^)]*\))?\s+)?fn\s+(\w+)/ }[language];
  return pattern.exec(line)?.[1] ?? null;
}

/** The findings of the renderer file of text: each layout call outside a generated block and outside a named adapter. */
export function auditRenderer(file, text) {
  const language = languageOf(file);
  const adapters = ADAPTERS[file] ?? {};
  const findings = [];
  const state = { block: false };
  let generated = false;
  let current = null;
  text.split("\n").forEach((line, index) => {
    if (line.includes("generated:begin ")) generated = true;
    if (line.includes("generated:end ")) {
      generated = false;
      return;
    }
    const opened = functionOf(line, language);
    if (opened !== null) current = opened;
    const code = codeOf(line, language, state);
    if (generated || code.trim() === "") return;
    const call = LAYOUT_CALLS[language].exec(code);
    if (call === null || Object.hasOwn(adapters, current)) return;
    findings.push({ file, line: index + 1, what: `lays out by hand (${call[0].trim()}) in ${current ?? "the module"}: place a spec node with its generated component, or name the adapter in ADAPTERS of scripts/check-spec-layout.mjs with its reason` });
  });
  return findings;
}

/** The findings of the renderers of the repository at root. */
export function auditSpecLayout(root = ROOT) {
  return RENDERERS.flatMap((file) => auditRenderer(file, readFileSync(join(root, file), "utf8")));
}

function main() {
  const findings = auditSpecLayout();
  for (const { file, line, what } of findings) console.error(`${file}:${line}: ${what}`);
  if (findings.length > 0) {
    console.error(`Spec layout checks failed: ${findings.length} finding(s).`);
    process.exitCode = 1;
    return;
  }
  console.log("Spec layout checks passed.");
}

if (isProgram(import.meta.url)) main();
