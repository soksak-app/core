// The inventory of who lays out each region of the workbench (F2190, docs/spec/spec-layout.md): docs/spec/workbench-regions.json names every
// region (the title bar, the sidebar, the accounts of the settings, ...), the generated components that it draws and each function of the page,
// mygo and gpuikit that still lays it out by hand, with the count of its layout calls. A layout call is hand when it stands outside a
// generated block, generated when it stands in the block of a component, and placed when the one engine (packages/layout) gives its rect.
// The check fails for a function with hand layout and a component of the spec that no region names, for a count above the recorded one, and
// for a recorded count that the code is already below, so the record only goes down.
//
//   node scripts/check-workbench-regions.mjs           checks the record and prints the counts
//   node scripts/check-workbench-regions.mjs --write   lowers the record to the code; it refuses to raise it
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { RENDERERS } from "./check-spec-layout.mjs";
import { isProgram } from "./program.mjs";
import { urlPath } from "./url-path.mjs";

const ROOT = urlPath(new URL("../", import.meta.url));
export const RECORD = "docs/spec/workbench-regions.json";
const COMPONENTS = "docs/spec/components";

/** The folder of the drawing code of each workbench and the files that it holds. */
export const WORKBENCHES = Object.freeze({
  page: { folder: "packages/workbench", files: /^[^/]+\.(?:js|css|html)$/ },
  mygo: { folder: "packages/workbench-mygo/src", files: /^(?!.*_test\.go$)[^/]+\.go$/ },
  gpuikit: { folder: "packages/workbench-gpuikit/src", files: /^[^/]+\.rs$/ },
});

const SIDE = "(?:top|right|bottom|left)";
/**
 * The layout calls of each language. A getter of the same name is none: the style methods of gpui that take a length are told from a getter
 * by their argument, and a read of a style in JavaScript by its missing assignment.
 */
export const LAYOUT = Object.freeze({
  js: new RegExp([
    `\\.style\\.(?:flex\\w*|width|height|(?:min|max)(?:Width|Height)|display|gap|rowGap|columnGap|padding\\w*|margin\\w*|align\\w*|justify\\w*|position|inset|grid\\w*|overflow\\w*|${SIDE})\\s*=(?!=)`,
    "setProperty\\(\\s*[\"'](?:flex|width|height|min-|max-|display|gap|padding|margin|align|justify|position|inset|grid|top|left|right|bottom)",
  ].join("|"), "g"),
  css: new RegExp(`(?<=[{;\\s])(?:display|flex(?:-\\w+)*|(?:min-|max-)?(?:width|height)|(?:row-|column-)?gap|(?:padding|margin)(?:-\\w+)*|(?:align|justify)-\\w+|position|inset|grid(?:-\\w+)*|overflow(?:-\\w+)?|${SIDE})\\s*:`, "g"),
  go: /\bui\.(?:Box|Row|Column|Scroll|Grid|Stack|Spacer)\(|\.(?:Grow|Shrink|Basis|Width|Height|Size|MinWidth|MinHeight|MaxWidth|MaxHeight|Gap|Padding|PaddingX|PaddingY|Margin|MarginEnd|AlignItems|AlignSelf|Justify|Left|Top|Right|Bottom)\((?!\))|\.(?:FillWidth|FillHeight|Absolute|Wrap)\(\)/g,
  rust: new RegExp([
    `\\.(?:flex|flex_col|flex_row|flex_1|flex_auto|flex_none|flex_shrink_0|flex_grow|flex_wrap|(?:min_|max_)?(?:size|w|h)_full|(?:min_|max_)?(?:size|w|h)_0|items_\\w+|justify_\\w+|content_(?:start|center|end|between|around|evenly|stretch)|relative|absolute|(?:inset|${SIDE}|gap|[mp][trblxy]?)_0|overflow_\\w+)\\(\\)`,
    // A card of the grid gives its size along an axis; an axis is no length.
    "\\.(?:flex_grow|flex_shrink|flex_basis|(?:min_|max_)?(?:size|w|h)|gap(?:_[xy])?|[mp][trblxy]?|inset|grid_cols|grid_rows)\\((?!\\s*\\)|\\s*axis)",
    // The layer calls .top(surface or order, name) of a screen order a part and place nothing.
    `\\.${SIDE}\\((?!\\s*\\)|[^()]*(?:\\([^()]*\\)[^()]*)*,)`,
  ].join("|"), "g"),
});

const languageOf = (file) => ({ js: "js", css: "css", html: "css", go: "go", rs: "rust" })[file.split(".").at(-1)];

const blank = (match) => match.replace(/[^\n]/g, " ");

/** The style sheets of an HTML document, all else blanked. */
const styleSheets = (text) => text.split(/(<style[^>]*>[\s\S]*?<\/style>)/).map((part) => (part.startsWith("<style") ? part : blank(part))).join("");

/** text with each comment blanked, its line breaks kept; a marker of a generated block is read before. */
export function withoutComments(text, language) {
  const strings = language === "css" ? /\/\*[\s\S]*?\*\/|<!--[\s\S]*?-->/g
    : language === "rust" ? /"(?:\\[\s\S]|[^"\\])*"|\/\*[\s\S]*?\*\/|\/\/[^\n]*/g
      : /"(?:\\.|[^"\\\n])*"|'(?:\\.|[^'\\\n])*'|`(?:\\[\s\S]|[^`\\])*`|\/\*[\s\S]*?\*\/|\/\/[^\n]*/g;
  return text.replace(strings, (match) => (match.startsWith("/") || match.startsWith("<!") ? blank(match) : match));
}

const OPENS = Object.freeze({
  js: /^(?:export\s+)?(?:default\s+)?(?:async\s+)?function\*?\s+(\w+)|^\s{0,4}(?:export\s+)?const\s+(\w+)\s*=\s*(?:async\s*)?(?:\([^)]*\)|\w+)\s*=>|^\s{2,4}(?:async\s+)?function\s+(\w+)/,
  go: /^func\s+(?:\([^)]*\)\s*)?(\w+)/,
  rust: /^\s*(?:pub(?:\([^)]*\))?\s+)?(?:const\s+)?(?:unsafe\s+)?fn\s+(\w+)/,
});
const IMPL = /^impl(?:<[^>]*>)?\s+(?:[\w:<>', ]+\s+for\s+)?(\w+)/;

/**
 * The layout calls of the source text of file: hand holds the count of each function outside a generated block, as "<function>" or, in a
 * Rust impl, "<Type>::<function>" or, in CSS, "stylesheet"; generated holds the count of each component by the name of its block.
 */
export function layoutCalls(file, text) {
  const language = languageOf(file);
  const hand = {};
  const generated = {};
  const lines = text.split("\n");
  const code = withoutComments(file.endsWith(".html") ? styleSheets(text) : text, language);
  const whole = /^\/\/ Code generated by /.test(text);
  let block = null;
  let current = "module";
  let type = null;
  const starts = [0];
  const owners = lines.map((line, index) => {
    starts.push(starts[index] + line.length + 1);
    const begins = /generated:begin (\w+)/.exec(line);
    if (begins !== null) block = begins[1];
    if (language === "rust") {
      const impl = IMPL.exec(line);
      if (impl !== null) type = impl[1];
      else if (line.startsWith("}")) type = null;
    }
    const opened = OPENS[language]?.exec(line);
    if (opened) {
      const name = opened.slice(1).find((part) => part !== undefined);
      current = type === null ? name : `${type}::${name}`;
    }
    const owner = { block: whole ? "file" : block, name: language === "css" ? "stylesheet" : current };
    if (line.includes("generated:end ")) block = null;
    return owner;
  });
  let line = 0;
  for (const { index } of code.matchAll(LAYOUT[language])) {
    while (starts[line + 1] <= index) line += 1;
    const owner = owners[line];
    const counts = owner.block === null ? hand : generated;
    const name = owner.block ?? owner.name;
    counts[name] = (counts[name] ?? 0) + 1;
  }
  return { hand, generated };
}

/** The layout calls of the repository at root: hand maps each "<file> <function>" of each workbench to its count, generated each component. */
export function readLayout(root = ROOT) {
  const found = {};
  for (const [host, { folder, files }] of Object.entries(WORKBENCHES)) {
    found[host] = { hand: {}, generated: {} };
    for (const file of readdirSync(join(root, folder)).filter((name) => files.test(name)).sort()) {
      // The renderers of a spec surface are placed by the engine, and scripts/check-spec-layout.mjs refuses a layout call in them.
      if (RENDERERS.includes(`${folder}/${file}`)) continue;
      const { hand, generated } = layoutCalls(file, readFileSync(join(root, folder, file), "utf8"));
      for (const [name, count] of Object.entries(hand)) found[host].hand[`${file} ${name}`] = count;
      for (const [name, count] of Object.entries(generated)) if (name !== "file") found[host].generated[name] = (found[host].generated[name] ?? 0) + count;
    }
  }
  return found;
}

/** The names of the components of the spec of the repository at root. */
export function readComponents(root = ROOT) {
  return readdirSync(join(root, COMPONENTS)).filter((name) => name.endsWith(".json"))
    .flatMap((name) => JSON.parse(readFileSync(join(root, COMPONENTS, name), "utf8")).components.map((component) => component.name));
}

/** The findings of record against the layout calls and the components of the code. */
export function auditRegions(record, layout, components) {
  const findings = [];
  const owners = new Map();
  for (const region of record.regions) {
    for (const name of region.components) {
      if (owners.has(name)) findings.push(`the component ${name} stands in the regions ${owners.get(name)} and ${region.name}`);
      owners.set(name, region.name);
      if (!components.includes(name)) findings.push(`${region.name}: the component ${name} is not in ${COMPONENTS}`);
    }
  }
  for (const name of components) if (!owners.has(name)) findings.push(`the component ${name} of ${COMPONENTS} stands in no region`);
  for (const host of Object.keys(WORKBENCHES)) {
    const recorded = new Map();
    for (const region of record.regions) {
      for (const [site, count] of Object.entries(region.hand[host])) {
        if (recorded.has(site)) findings.push(`${host}: ${site} stands in the regions ${recorded.get(site).region} and ${region.name}`);
        recorded.set(site, { region: region.name, count });
      }
    }
    for (const [site, count] of Object.entries(layout[host].hand)) {
      const entry = recorded.get(site);
      if (entry === undefined) findings.push(`${host}: ${site} lays out by hand (${count} calls) and stands in no region: draw it from its generated components and the engine`);
      else if (count > entry.count) findings.push(`${entry.region}: ${host}: ${site} lays out by hand with ${count} calls, above the recorded ${entry.count}`);
    }
    for (const [site, { region, count }] of recorded) {
      const now = layout[host].hand[site] ?? 0;
      if (now < count) findings.push(`${region}: ${host}: ${site} has ${now} calls, below the recorded ${count}: run node scripts/check-workbench-regions.mjs --write`);
    }
  }
  return findings;
}

/** record with each count lowered to the code and each function without hand layout left out; no count rises and no function is added. */
export function lowered(record, layout) {
  return { ...record, regions: record.regions.map((region) => ({
    ...region,
    hand: Object.fromEntries(Object.keys(WORKBENCHES).map((host) => [host, Object.fromEntries(Object.entries(region.hand[host])
      .map(([site, count]) => [site, Math.min(count, layout[host].hand[site] ?? 0)]).filter(([, count]) => count > 0))])),
  })) };
}

/** The counts of each region on each workbench: its hand layout calls and the layout calls of its generated components. */
export function regionCounts(record, layout) {
  const sum = (values) => values.reduce((total, value) => total + value, 0);
  return record.regions.map((region) => ({
    name: region.name,
    engine: region.engine,
    hosts: Object.fromEntries(Object.keys(WORKBENCHES).map((host) => [host, {
      hand: sum(Object.values(region.hand[host])),
      generated: sum(region.components.map((name) => layout[host].generated[name] ?? 0)),
    }])),
  }));
}

function main() {
  const layout = readLayout();
  let record = JSON.parse(readFileSync(join(ROOT, RECORD), "utf8"));
  if (process.argv.includes("--write")) {
    record = lowered(record, layout);
    writeFileSync(join(ROOT, RECORD), `${JSON.stringify(record, null, 2)}\n`);
  }
  const findings = auditRegions(record, layout, readComponents());
  const counts = regionCounts(record, layout);
  const hosts = Object.keys(WORKBENCHES);
  console.log(`region | engine | ${hosts.map((host) => `${host} hand/generated`).join(" | ")}`);
  for (const region of counts) console.log(`${region.name} | ${region.engine ? "yes" : "no"} | ${hosts.map((host) => `${region.hosts[host].hand}/${region.hosts[host].generated}`).join(" | ")}`);
  console.log(`total | ${counts.filter(({ engine }) => engine).length}/${counts.length} | ${hosts.map((host) => ["hand", "generated"].map((key) => counts.reduce((total, region) => total + region.hosts[host][key], 0)).join("/")).join(" | ")}`);
  for (const finding of findings) console.error(finding);
  if (findings.length > 0) {
    console.error(`Workbench region checks failed: ${findings.length} finding(s).`);
    process.exitCode = 1;
  } else console.log("Workbench region checks passed.");
}

if (isProgram(import.meta.url)) main();
