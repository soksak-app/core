// Compares the placement of the spec surfaces between the hosts, level by level, so that the first level that differs names the cause
// (docs/spec/spec-layout.md#the-recorded-placement, #F2183). Every request to an application goes through its sok:
//   node scripts/compare-spec-layout.mjs [--out <file.json>] [--reference <host>] [--window <name>] <host> <config dir> <app bundle>...
// It reads the status core.ui.layout of each host, names each surface by what it shows (the plugin of a tab, the id of a section), since
// the id of a tab differs between applications, and compares in this order: the input of the engine key by key (drawn, seat, lengths,
// measure, heights), then the answer, then on each host the drawn boxes against the answer of that host. Numbers are equal as f32, the
// numbers of the engine, with no tolerance; the box of a page host is the rect of the engine on the 1/64 grid of the web view, which takes
// a length down to it. It exits 1 when any difference exists or a host gives no status, 2 on wrong arguments.
import { execFile } from "node:child_process";
import { writeFileSync } from "node:fs";
import { applicationExecutables } from "./platform/platform.js";
import { isProgram } from "./program.mjs";

const HOSTS = new Set(["tauriv2", "wailsv3", "mygo", "gpuikit"]);
/** The levels of a comparison in the order of cause: the keys of the input, the answer, the drawn boxes. */
export const LEVELS = Object.freeze(["surfaces", "drawn", "seat", "lengths", "measure", "heights", "answer", "boxes"]);

/** The options of the command line: {out, reference, window, hosts: [{host, config, app}]}; a wrong command line throws. */
export function parseArguments(args) {
  const options = { out: null, reference: null, window: "main", hosts: [] };
  const rest = [];
  for (let i = 0; i < args.length; i += 1) {
    const flag = { "--out": "out", "--reference": "reference", "--window": "window" }[args[i]];
    if (flag) {
      if (args[i + 1] === undefined) throw new Error(`${args[i]} needs a value`);
      options[flag] = args[i + 1];
      i += 1;
    } else if (args[i].startsWith("--")) throw new Error(`unknown option ${args[i]}`);
    else rest.push(args[i]);
  }
  if (rest.length === 0 || rest.length % 3 !== 0) throw new Error("each host takes three arguments: <host> <config dir> <app bundle>");
  for (let i = 0; i < rest.length; i += 3) {
    const [host, config, app] = rest.slice(i, i + 3);
    if (!HOSTS.has(host)) throw new Error(`unknown host ${host}; the hosts are ${[...HOSTS].join(", ")}`);
    if (options.hosts.some((each) => each.host === host)) throw new Error(`host ${host} is given twice`);
    options.hosts.push({ host, config, app });
  }
  options.reference ??= options.hosts[0].host;
  if (!options.hosts.some((each) => each.host === options.reference)) throw new Error(`the reference host ${options.reference} is not compared`);
  return options;
}

/**
 * The name of each surface id from core.grid and core.sidebars: a tab by its plugin and its number among the tabs of it, a section by
 * its id. A surface of neither keeps its id.
 */
export function surfaceNames(grid, sidebars) {
  const names = new Map();
  const seen = new Map();
  for (const tab of grid.cards.flatMap((card) => card.tabs ?? [])) {
    const n = (seen.get(tab.plugin) ?? 0) + 1;
    seen.set(tab.plugin, n);
    names.set(tab.tab, `tab ${tab.plugin} #${n}`);
  }
  for (const bar of sidebars) {
    const owner = bar.surface === undefined ? "" : ` of ${names.get(bar.surface) ?? bar.surface}`;
    for (const section of bar.sections) names.set(section.surfaceId, `section ${section.id}${owner}`);
  }
  return names;
}

const plain = (value) => value !== null && typeof value === "object";

/** The differences of two values at path: [{path, want, got}]. Numbers are equal as f32; a key that one side lacks is a difference. */
export function differencesOf(want, got, path = "") {
  if (typeof want === "number" && typeof got === "number") return Math.fround(want) === Math.fround(got) ? [] : [{ path, want, got }];
  if (!plain(want) || !plain(got) || Array.isArray(want) !== Array.isArray(got)) return want === got ? [] : [{ path, want, got }];
  return [...new Set([...Object.keys(want), ...Object.keys(got)])].flatMap((key) => differencesOf(want[key], got[key], path === "" ? key : `${path} ${key}`));
}

/** The hosts that draw in a web view, whose layout keeps each length in units of 1/64 of a CSS pixel. */
const PAGE_HOSTS = new Set(["tauriv2", "wailsv3"]);
const onPageGrid = (length) => Math.floor(length * 64) / 64;

/**
 * The differences of the drawn boxes [x, y, w, h] of a surface on host from the rects of its answer: a placed path without a box is one
 * too.
 */
export function boxDifferences({ answer, drawn }, host) {
  const grid = PAGE_HOSTS.has(host) ? onPageGrid : (length) => length;
  return Object.entries(answer.rects ?? {}).filter(([path]) => path !== "").flatMap(([path, { x, y, w, h }]) => differencesOf([x, y, w, h].map(grid), drawn[path], path));
}

/**
 * The comparison of hosts: {<host>: {<surface name>: {input, answer, drawn}}}. It returns the differences [{level, surface, host, path,
 * want, got}] in the order of LEVELS, want of the reference host, or of the answer of the host itself at the level boxes.
 */
export function comparePlacements(hosts, reference) {
  const found = [];
  const names = [...new Set(Object.values(hosts).flatMap((surfaces) => Object.keys(surfaces)))].sort();
  for (const surface of names) {
    const base = hosts[reference][surface];
    for (const [host, surfaces] of Object.entries(hosts)) {
      const own = surfaces[surface];
      if (own === undefined || base === undefined) {
        if (host !== reference && own !== base || own === undefined && host === reference) found.push({ level: "surfaces", surface, host, path: "", want: "placed", got: own === undefined ? "not placed" : "placed on this host alone" });
        if (own === undefined) continue;
      } else if (host !== reference) {
        for (const level of ["drawn", "seat", "lengths", "measure", "heights"]) {
          found.push(...differencesOf(base.input[level], own.input[level]).map((each) => ({ level, surface, host, ...each })));
        }
        found.push(...differencesOf(base.answer, own.answer).map((each) => ({ level: "answer", surface, host, ...each })));
      }
      if (own.answer.error !== undefined) found.push({ level: "answer", surface, host, path: "error", want: undefined, got: own.answer.error });
      found.push(...boxDifferences(own, host).map((each) => ({ level: "boxes", surface, host, ...each })));
    }
  }
  return found.sort((a, b) => LEVELS.indexOf(a.level) - LEVELS.indexOf(b.level));
}

/** The report of a comparison: for each host and surface the first level that differs, which is the cause, with its differences. */
export function reportOf(differences) {
  const first = new Map();
  for (const each of differences) {
    const key = `${each.host} ${each.surface}`;
    if (!first.has(key)) first.set(key, { level: each.level, rows: [] });
    if (first.get(key).level === each.level) first.get(key).rows.push(each);
  }
  return [...first].map(([key, { level, rows }]) => [`${key}: ${level} differs (${rows.length})`,
    ...rows.map(({ path, want, got }) => `  ${path}: want ${JSON.stringify(want)}, got ${JSON.stringify(got)}`)].join("\n")).join("\n");
}

/** The placements of one host by the name of the surface, read through its sok. */
async function placementsOf({ host, config, app }, window) {
  const { sok } = await applicationExecutables(app, host);
  const status = (name) => new Promise((resolve, reject) => {
    execFile(sok, ["status", name, "--window", window, "--config-dir", config], { encoding: "utf8", maxBuffer: 256 * 1024 * 1024 }, (error, stdout, stderr) => {
      if (error) reject(new Error(`sok status ${name}: ${stderr.trim() || error.message}`));
      else resolve(JSON.parse(stdout));
    });
  });
  const [{ surfaces }, grid, sidebars] = [await status("core.ui.layout"), await status("core.grid"), await status("core.sidebars")];
  const names = surfaceNames(grid, sidebars);
  return Object.fromEntries(surfaces.map(({ surface, ...placement }) => [names.get(surface) ?? surface, placement]));
}

async function main(argv) {
  let options;
  try { options = parseArguments(argv); } catch (error) {
    process.stderr.write(`compare-spec-layout: ${error.message}\n`);
    return 2;
  }
  const hosts = {};
  for (const target of options.hosts) {
    try { hosts[target.host] = await placementsOf(target, options.window); } catch (error) {
      process.stderr.write(`compare-spec-layout: ${target.host}: ${error.message}\n`);
      return 1;
    }
  }
  const differences = comparePlacements(hosts, options.reference);
  if (options.out) writeFileSync(options.out, `${JSON.stringify({ reference: options.reference, hosts, differences }, null, 2)}\n`);
  const placed = Object.values(hosts).map((surfaces) => Object.keys(surfaces).length);
  if (differences.length > 0) process.stdout.write(`${reportOf(differences)}\n`);
  process.stdout.write(`compare-spec-layout: ${placed.join("/")} surfaces on ${Object.keys(hosts).join("/")}, ${differences.length} differences\n`);
  // A comparison of no surface proves nothing.
  return differences.length > 0 || placed.every((count) => count === 0) ? 1 : 0;
}

if (isProgram(import.meta.url)) process.exitCode = await main(process.argv.slice(2));
