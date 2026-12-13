// Measures the tab of one plugin, such as the room tab of the clubhouse plugin, on every host and reports each difference from the page
// host (#F2181). Every request to an application goes through its sok:
//   node scripts/measure-room-hosts.mjs --out <folder> --plugin <id> [--reference <host>] [--window <name>] <host> <config dir> <app bundle>...
// For each host it waits until host.window reports the window settled (an event of `sok status --watch`, as stack tools/capture.mjs
// does), writes a capture with `sok capture --covered`, reads the rect of every element that the plugin exposes on the tab surface and on
// the surfaces of the card sidebar sections that follow the tab (core.sidebars), every index of an element with many, and the text lines
// that the text recognition of the system finds inside the card of the tab. It writes <folder>/<host>.png, <folder>/measure.json and
// <folder>/measure.md: one row per element or text, one column per host with x y w h in points of the window. A cell that differs from
// the reference host (tauriv2, the page host) by more than 0.5 point in any of x y w h, and a cell missing on a host while another host
// has it, are findings. It exits 1 when any finding exists or a host cannot be measured, 2 on wrong arguments. The application of a host
// that ends during the run is a failure of that host with the file of its crash report, and none of its rows count (measured-hosts.mjs).
import { execFile, spawn } from "node:child_process";
import { copyFileSync, mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { measureHosts } from "./measured-hosts.mjs";
import { isProgram } from "./program.mjs";
import { applicationExecutables, systemCommand } from "./platform/platform.js";

export const TOLERANCE_PT = 0.5;
export const PAGE_HOST = "tauriv2";
const HOSTS = new Set(["tauriv2", "wailsv3", "mygo", "gpuikit"]);

/** The options of the command line: {out, plugin, reference, window, hosts: [{host, config, app}]}; a wrong command line throws. */
export function parseArguments(args) {
  const options = { out: null, plugin: null, reference: PAGE_HOST, window: "main", hosts: [] };
  const rest = [];
  for (let i = 0; i < args.length; i += 1) {
    const flag = { "--out": "out", "--plugin": "plugin", "--reference": "reference", "--window": "window" }[args[i]];
    if (flag) {
      if (args[i + 1] === undefined) throw new Error(`${args[i]} needs a value`);
      options[flag] = args[i + 1];
      i += 1;
    } else if (args[i].startsWith("--")) throw new Error(`unknown option ${args[i]}`);
    else rest.push(args[i]);
  }
  if (!options.out) throw new Error("--out <folder> is required");
  if (!options.plugin) throw new Error("--plugin <id> is required");
  if (rest.length === 0 || rest.length % 3 !== 0) throw new Error("each host takes three arguments: <host> <config dir> <app bundle>");
  for (let i = 0; i < rest.length; i += 3) {
    const [host, config, app] = rest.slice(i, i + 3);
    if (!HOSTS.has(host)) throw new Error(`unknown host ${host}; the hosts are ${[...HOSTS].join(", ")}`);
    if (options.hosts.some((h) => h.host === host)) throw new Error(`host ${host} is given twice`);
    options.hosts.push({ host, config, app });
  }
  if (!options.hosts.some((h) => h.host === options.reference)) throw new Error(`the reference host ${options.reference} is not measured`);
  return options;
}

const round = (value) => Math.round(value * 10) / 10;

/** The box {x, y, w, h} in points of the window of a rect that `sok element rect` printed: its place in its document plus the place of the document. */
export function rectBox(rect) {
  const { x, y } = rect.document ?? { x: 0, y: 0 };
  return { x: round(x + rect.x), y: round(y + rect.y), w: round(rect.width), h: round(rect.height) };
}

/** The key of a recognized text: its letters and digits alone, so a space or a mark that the recognition reads differently is one text. */
export function textKey(text) {
  return text.normalize("NFC").replace(/[^\p{L}\p{N}]/gu, "");
}

/**
 * The text rows of the text lines `lines` ({text, x, y, w, h} in pixels) whose center lies inside the box `region` (points), in points
 * of a window of `scale` pixels per point, in reading order (top to bottom, then left to right). The key of a row is `text: ` and the
 * textKey of the line; a line without a letter or digit, such as an icon that the recognition reads as a mark, is no row, and a text
 * that occurs more than once gets ` #<n>`, so each occurrence has its own row.
 */
export function textRows(lines, region, scale) {
  const inside = lines
    .map((line) => ({ text: line.text.trim(), x: line.x / scale, y: line.y / scale, w: line.w / scale, h: line.h / scale }))
    .filter((line) => textKey(line.text) !== "")
    .filter((line) => {
      const cx = line.x + line.w / 2, cy = line.y + line.h / 2;
      return cx >= region.x && cx <= region.x + region.w && cy >= region.y && cy <= region.y + region.h;
    })
    .sort((a, b) => (Math.abs(a.y - b.y) > 4 ? a.y - b.y : a.x - b.x));
  const seen = new Map();
  return inside.map((line) => {
    const key = textKey(line.text);
    const n = (seen.get(key) ?? 0) + 1;
    seen.set(key, n);
    return { key: n === 1 ? `text: ${key}` : `text: ${key} #${n}`, kind: "text", text: line.text, box: { x: round(line.x), y: round(line.y), w: round(line.w), h: round(line.h) } };
  });
}

/**
 * Whether two text keys are one text that the recognition read with one different character: the same length of at least 4 and one
 * position that differs. A key of another length, such as a label and the same label with a count appended, is another text.
 */
export function sameText(a, b) {
  const x = [...a], y = [...b];
  if (x.length !== y.length || x.length < 4) return false;
  return x.filter((c, i) => c !== y[i]).length <= 1;
}

/**
 * The rows of a host with each text key that is sameText of a key of `known` and not one of them renamed to that key, so a misread
 * character does not split one text into two rows; the row keeps the text that the host showed.
 */
export function pairTexts(rows, known) {
  const own = new Set(rows.map((row) => row.key));
  return rows.map((row) => {
    if (row.kind !== "text" || known.has(row.key)) return row;
    const [base, number] = row.key.slice("text: ".length).split(" #");
    const match = [...known].find((key) => key.startsWith("text: ") && !own.has(key) && sameText(key.slice("text: ".length).split(" #")[0], base)
      && (key.split(" #")[1] ?? null) === (number ?? null));
    return match ? { ...row, key: match } : row;
  });
}

/**
 * The comparison of the measured hosts: `measured` maps each host to {rows: [{key, kind, box}], missing: {key: reason}}. It returns
 * {rows: [{key, kind, cells: {host: {box, differs, missing, reason}}}], findings} with one row for every key of any host; a cell
 * differs when its box and the box of the reference differ by more than `tolerance` points in x, y, w or h, and a cell is missing
 * when its host has no box for the key, with the reason of its host: `failed` of a host that could not be measured, else its
 * `missing` reason of the key. A row whose reference cell is missing marks every host that has the key.
 */
export function compareHosts(measured, reference, tolerance = TOLERANCE_PT) {
  const hosts = Object.keys(measured);
  const order = [];
  const kinds = new Map();
  const paired = {};
  for (const host of [reference, ...hosts.filter((h) => h !== reference)]) {
    paired[host] = { ...measured[host], rows: pairTexts(measured[host].rows, new Set(order)) };
    for (const row of paired[host].rows) {
      if (!kinds.has(row.key)) { kinds.set(row.key, row.kind); order.push(row.key); }
    }
  }
  const boxes = Object.fromEntries(hosts.map((host) => [host, new Map(paired[host].rows.map((row) => [row.key, row.box]))]));
  const texts = Object.fromEntries(hosts.map((host) => [host, new Map(paired[host].rows.filter((row) => row.text !== undefined).map((row) => [row.key, row.text]))]));
  let findings = 0;
  const rows = order.map((key) => {
    const base = boxes[reference].get(key);
    const cells = {};
    for (const host of hosts) {
      const box = boxes[host].get(key);
      if (!box) {
        findings += 1;
        cells[host] = { box: null, differs: false, missing: true, reason: measured[host].failed ?? measured[host].missing?.[key] ?? "not drawn" };
        continue;
      }
      const differs = host !== reference && base !== undefined && ["x", "y", "w", "h"].some((side) => Math.abs(box[side] - base[side]) > tolerance);
      const unmatched = host !== reference && base === undefined;
      if (differs || unmatched) findings += 1;
      cells[host] = { box, differs: differs || unmatched, missing: false, delta: base && differs ? deltaOf(box, base) : null };
      if (texts[host].has(key)) cells[host].text = texts[host].get(key);
      if (host !== reference && texts[host].has(key) && texts[reference].has(key) && textKey(texts[host].get(key)) !== textKey(texts[reference].get(key))) {
        cells[host].read = texts[host].get(key);
      }
    }
    return { key, kind: kinds.get(key), cells };
  });
  return { reference, hosts, tolerance, rows, findings };
}

function deltaOf(box, base) {
  return Object.fromEntries(["x", "y", "w", "h"].map((side) => [side, round(box[side] - base[side])]).filter(([, value]) => value !== 0));
}

/** The markdown table of a comparison: one row per key, one column per host, the reference first; findings are marked with `!`. */
export function markdownTable(comparison, errors = {}) {
  const hosts = [comparison.reference, ...comparison.hosts.filter((h) => h !== comparison.reference)];
  const cell = ({ box, differs, missing, reason, delta, read }) => {
    if (missing) return `! missing (${reason.replaceAll("|", "/")})`;
    const text = `${box.x} ${box.y} ${box.w} ${box.h}${read ? ` read "${read.replaceAll("|", "/")}"` : ""}`;
    if (!differs) return text;
    const d = delta ? Object.entries(delta).map(([side, value]) => `${side}${value > 0 ? "+" : ""}${value}`).join(" ") : "no reference";
    return `! ${text} (${d})`;
  };
  const lines = [
    `Reference ${comparison.reference}; a cell marked ! differs by more than ${comparison.tolerance} pt or is missing. Findings: ${comparison.findings}.`,
    "",
    `| row | kind | ${hosts.join(" | ")} |`,
    `|---|---|${hosts.map(() => "---").join("|")}|`,
    ...comparison.rows.map((row) => `| ${row.key.replaceAll("|", "/")} | ${row.kind} | ${hosts.map((host) => cell(row.cells[host])).join(" | ")} |`),
  ];
  const failed = Object.entries(errors);
  if (failed.length > 0) lines.push("", "Hosts that could not be measured:", "", ...failed.map(([host, text]) => `- ${host}: ${text}`));
  return `${lines.join("\n")}\n`;
}

/** The answer of one sok command: {status, stdout, stderr}. */
export function run(command, args) {
  return new Promise((resolve) => {
    execFile(command, args, { encoding: "utf8", maxBuffer: 64 * 1024 * 1024 }, (error, stdout, stderr) => {
      resolve({ status: error ? (typeof error.code === "number" ? error.code : 1) : 0, stdout, stderr: stderr || (error && typeof error.code !== "number" ? error.message : "") });
    });
  });
}

export function sokOf(sok, config) {
  const call = async (...args) => run(sok, [...args, "--config-dir", config]);
  const json = async (...args) => {
    const answer = await call(...args);
    if (answer.status !== 0) throw new Error(`sok ${args.join(" ")}: ${answer.stderr.trim()}`);
    return JSON.parse(answer.stdout);
  };
  return { call, json };
}

/** Waits until host.window reports the window settled, by watching its status (no timer), then for host.window.presented on a host that counts no frames. */
export function settled(sok, config, window) {
  return new Promise((done, fail) => {
    const child = spawn(sok, ["status", "host.window", "--window", window, "--watch", "--config-dir", config], { stdio: ["ignore", "pipe", "pipe"] });
    let buffer = "", stderr = "", finished = false;
    child.stderr.on("data", (chunk) => { stderr += chunk; });
    child.stdout.on("data", (chunk) => {
      buffer += chunk;
      for (let i; (i = buffer.indexOf("\n")) >= 0;) {
        const line = buffer.slice(0, i).trim();
        buffer = buffer.slice(i + 1);
        const value = line ? JSON.parse(line) : null;
        if (!finished && (value?.settled === true || value?.settled === null)) { finished = true; child.kill("SIGTERM"); done(value); }
      }
    });
    child.on("exit", (code) => { if (!finished) fail(new Error(`sok status host.window --watch ended (${code}) before the window settled: ${stderr.trim()}`)); });
  });
}

/** The rects of every index of the element `name` on the first of `surfaces` that has it: [{index, box}] or a reason. */
async function elementBoxes(s, name, surfaces) {
  let reason = null;
  for (const surface of surfaces) {
    const boxes = [];
    for (let index = 0; ; index += 1) {
      const answer = await s.call("element", "rect", name, "--surface", surface, ...(index > 0 ? ["--index", String(index)] : []));
      if (answer.status !== 0) {
        if (index === 0) reason ??= answer.stderr.trim().replace(/^sok: /, "").replace(/ \(\d+\)$/, "");
        break;
      }
      const rect = JSON.parse(answer.stdout);
      boxes.push({ index, box: rectBox(rect) });
    }
    if (boxes.length > 0) return { boxes, surface };
  }
  return { boxes: [], reason: reason ?? "no surface" };
}

/** Measures one host: its capture, the element rows and the text rows of the card of the tab of `plugin`. */
export async function measureHost({ host, config, app }, { out, plugin, window }) {
  const { sok } = await applicationExecutables(app, host);
  const s = sokOf(sok, config);
  const state = await settled(sok, config, window);
  if (state?.settled === null) await s.json("host.window.presented", "--window", window);
  const status = await s.json("status", "host.window", "--window", window);
  const scale = status.scale;
  const grid = await s.json("status", "core.grid", "--window", window);
  const card = grid.cards.find((c) => c.tabs?.some((t) => t.plugin === plugin && t.active));
  if (!card) throw new Error(`no card shows an active tab of ${plugin}`);
  const tab = card.tabs.find((t) => t.plugin === plugin && t.active).tab;
  const region = { x: grid.plane.x + card.x, y: grid.plane.y + card.y, w: card.w, h: card.h };
  const sidebars = await s.json("status", "core.sidebars", "--window", window);
  const bars = sidebars.filter((bar) => bar.surface === tab);
  const sections = bars.flatMap((bar) => bar.sections.map((section) => ({ ...section, sidebar: bar.sidebar })));
  const rows = [{ key: "card", kind: "card", box: region }];
  const missing = {};
  // core.sidebars gives the rect of each card sidebar that follows the tab and the mount state of each of its sections; a section has
  // no rect of its own there, so a mounted section is a row with the rect of its sidebar and an unmounted one is missing.
  for (const bar of bars) {
    rows.push({ key: `sidebar ${bar.sidebar}`, kind: "sidebar", box: bar.rect });
    for (const section of bar.sections) {
      if (section.mounted) rows.push({ key: `section ${section.id}`, kind: "section", box: bar.rect });
      else missing[`section ${section.id}`] = `section not mounted (phase ${section.phase})`;
    }
  }
  const exposures = await s.json("exposures", "--window", window);
  const names = [...new Set(exposures.element.map((e) => e.name).filter((name) => name.startsWith(`${plugin}.`)))].sort();
  const surfaces = [tab, ...sections.filter((section) => section.mounted).map((section) => section.surfaceId)];
  for (const name of names) {
    const found = await elementBoxes(s, name, surfaces);
    const short = name.slice(plugin.length + 1);
    if (found.boxes.length === 0) missing[short] = found.reason;
    for (const { index, box } of found.boxes) rows.push({ key: index === 0 ? short : `${short} #${index}`, kind: "element", box });
  }
  const capture = await s.json("capture", "--window", window, "--covered");
  const png = join(out, `${host}.png`);
  copyFileSync(capture.path, png);
  const [program, args] = systemCommand("textBoxes", [png]);
  const ocr = await run(program, args);
  if (ocr.status !== 0) throw new Error(`the text recognition of ${png} failed: ${ocr.stderr.trim()}`);
  const lines = ocr.stdout.split("\n").filter(Boolean).map((line) => JSON.parse(line));
  rows.push(...textRows(lines, region, scale));
  return { tab, scale, rows, missing };
}

async function main(argv) {
  let options;
  try { options = parseArguments(argv); } catch (error) {
    process.stderr.write(`measure-room-hosts: ${error.message}\n`);
    return 2;
  }
  mkdirSync(options.out, { recursive: true });
  const { measured, errors } = await measureHosts(options.hosts, (target) => measureHost(target, options));
  if (errors[options.reference]) {
    process.stderr.write(`measure-room-hosts: the reference host ${options.reference} could not be measured: ${errors[options.reference]}\n`);
  }
  for (const [host, text] of Object.entries(errors)) process.stderr.write(`measure-room-hosts: ${host}: ${text}\n`);
  const comparison = compareHosts(measured, options.reference);
  writeFileSync(join(options.out, "measure.json"), `${JSON.stringify({ plugin: options.plugin, hosts: options.hosts.map(({ host, app }) => ({ host, app, tab: measured[host].tab ?? null, scale: measured[host].scale ?? null })), errors, ...comparison }, null, 2)}\n`);
  writeFileSync(join(options.out, "measure.md"), markdownTable(comparison, errors));
  process.stdout.write(`measure-room-hosts: ${comparison.rows.length} rows, ${comparison.findings} findings, ${Object.keys(errors).length} hosts not measured: ${join(options.out, "measure.md")}\n`);
  return comparison.findings > 0 || Object.keys(errors).length > 0 ? 1 : 0;
}

if (isProgram(import.meta.url)) process.exitCode = await main(process.argv.slice(2));
