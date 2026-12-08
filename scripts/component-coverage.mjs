#!/usr/bin/env node
// The coverage of the components spec (docs/spec/host-parity.md#components-from-one-spec): docs/spec/component-inventory.json lists every
// design part that the workbenches draw and where each workbench draws it. A part is written from the spec when it names a component of
// docs/spec/components/<family>.json and each of the three workbenches, and the plugin kit that copies the page controls, draws it only
// inside the generated block of that component; every other part is drawn by hand. The count of the parts drawn by hand is what remains
// of F1987.
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { blocksOf } from "./generate-components.mjs";

const ROOT = fileURLToPath(new URL("../", import.meta.url));
export const INVENTORY = "docs/spec/component-inventory.json";
export const HOSTS = Object.freeze(["page", "mygo", "gpuikit", "plugin"]);
// The workbenches whose places the inventory names. The plugin kit of @soksak/plugin-api has no places of its own: scripts/generate-view-ui.mjs
// copies components-form.js into ui-shapes.js and the kit rules of settings.css into ui-style.js, so the kit draws the parts that the page
// draws in those places, in the state of the page there.
const PLACED = HOSTS.slice(0, 3);
const KIT_SHAPES = "packages/workbench/components-form.js";
const KIT_RULES = "packages/workbench/settings.css";
const KIT_STYLE = "packages/plugin-api/ui-style.js";

const escape = (text) => text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");

/**
 * The line index where symbol is defined in text, by the kind of the file at path: a Go func or method, a Rust fn, struct or enum, a CSS
 * rule that starts with the selector, or a JS function or const. -1 when the text defines no such symbol.
 */
export function symbolLine(text, path, symbol) {
  const name = escape(symbol);
  const pattern = path.endsWith(".go")
    ? new RegExp(`^func (\\([^)]*\\) )?${name}[\\[(]`)
    : path.endsWith(".rs")
      ? new RegExp(`^\\s*(pub(\\([^)]*\\))? )?(fn|struct|enum) ${name}\\b`)
      : path.endsWith(".css")
        ? new RegExp(`^\\s*${name}\\s*[{,]`)
        : new RegExp(`^\\s*(export )?(async )?(function\\*? ${name}\\s*\\(|const ${name}\\s*=)`);
  return text.split("\n").findIndex((line) => pattern.test(line));
}

/**
 * The count of the lines of the definition that starts at line start: up to the line that closes it at the indent of its first line
 * (Go, Rust, JS) or to the line that closes the rule (CSS).
 */
export function symbolLength(text, path, start) {
  const lines = text.split("\n");
  if (path.endsWith(".css")) {
    for (let index = start; index < lines.length; index += 1) if (lines[index].includes("}")) return index - start + 1;
    return lines.length - start;
  }
  const indent = /^\s*/.exec(lines[start])[0];
  if (/[;}]\s*$/.test(lines[start]) && !lines[start].trimEnd().endsWith("{")) return 1;
  for (let index = start + 1; index < lines.length; index += 1) if (lines[index].startsWith(`${indent}}`)) return index - start + 1;
  return lines.length - start;
}

/**
 * The state of each part of inventory in each workbench: "spec" when every place of the workbench lies inside the generated block of the
 * component that the part names, "hand" when a place lies outside it, and "none" when the workbench does not draw the part. Refuses a place
 * whose file or symbol does not exist, so the inventory follows the code. read gives the text of a repository path.
 */
export function coverage(inventory, read) {
  const texts = new Map();
  const textOf = (path) => {
    if (!texts.has(path)) texts.set(path, read(path));
    return texts.get(path);
  };
  return inventory.parts.map((part) => {
    const hosts = {};
    const hand = [];
    for (const host of PLACED) {
      const places = part[host] ?? [];
      if (places.length === 0) {
        hosts[host] = "none";
        continue;
      }
      let state = "spec";
      for (const { file, symbol } of places) {
        const text = textOf(file);
        const line = symbolLine(text, file, symbol);
        if (line < 0) throw new Error(`${INVENTORY}: the part ${part.name} names ${symbol} in ${file}, which does not define it`);
        const block = part.spec === null ? undefined : blocksOf(text, file).get(part.spec);
        if (block === undefined || line < block.start || line > block.end) {
          state = "hand";
          hand.push({ file, symbol, lines: symbolLength(text, file, line) });
        }
      }
      hosts[host] = state;
    }
    const kitRule = (symbol) => new RegExp(`${escape(symbol)}(?![\\w-])`).test(textOf(KIT_STYLE));
    const kit = (part.page ?? []).filter(({ file, symbol }) => file === KIT_SHAPES || (file === KIT_RULES && kitRule(symbol)));
    hosts.plugin = kit.length === 0 ? "none" : kit.every(({ file, symbol }) => {
      const text = textOf(file);
      const line = symbolLine(text, file, symbol);
      const block = part.spec === null ? undefined : blocksOf(text, file).get(part.spec);
      return block !== undefined && line >= block.start && line <= block.end;
    }) ? "spec" : "hand";
    return { name: part.name, family: part.family, hosts, hand,
      fromSpec: PLACED.every((host) => hosts[host] === "spec") && hosts.plugin !== "hand" };
  });
}

/**
 * The parts, the hand-drawn parts and the hand-drawn lines of each family of a coverage, in the order of their first part. A definition
 * that draws several parts of a family counts its lines once in that family.
 */
export function families(states) {
  const out = new Map();
  for (const state of states) {
    const family = out.get(state.family) ?? { family: state.family, parts: 0, hand: 0, lines: 0, seen: new Set() };
    family.parts += 1;
    if (!state.fromSpec) family.hand += 1;
    for (const { file, symbol, lines } of state.hand) {
      if (family.seen.has(`${file} ${symbol}`)) continue;
      family.seen.add(`${file} ${symbol}`);
      family.lines += lines;
    }
    out.set(state.family, family);
  }
  return [...out.values()].map(({ seen, ...family }) => family);
}

export function repositoryCoverage(root = ROOT) {
  const read = (path) => readFileSync(join(root, path), "utf8");
  return coverage(JSON.parse(read(INVENTORY)), read);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const states = repositoryCoverage();
  for (const { family, parts, hand, lines } of families(states)) console.log(`${family}: ${hand} of ${parts} parts by hand, ${lines} lines`);
  const hand = states.filter((state) => !state.fromSpec).length;
  const kit = states.filter((state) => state.hosts.plugin !== "none");
  console.log(`plugin kit: ${kit.filter((state) => state.hosts.plugin === "hand").length} of ${kit.length} parts by hand`);
  console.log(`${hand} of ${states.length} parts are drawn by hand`);
  process.exitCode = hand === 0 ? 0 : 1;
}
