// Measures one screen of the workbench on every host against the page host (#F2181). Every request to an application goes through its sok:
//   node scripts/measure-host-screens.mjs --out <folder> --screen <name> [--reference <host>] [--window <name>] [--again] <host>[@<window>] <config dir> <app bundle>...
// The hosts show the same screen when it runs. For each host it waits until host.window reports the window settled, writes a capture
// with `sok capture --covered`, reads the rect of every element of `sok exposures` at every index, on the window and on each surface
// that core.grid (tabs) and core.sidebars (sections) name, and the text lines that the text recognition of the system finds in the
// capture with the ink box of each line. screen-pixels.swift samples the fill, the color of each border
// side and the ink of each row and finds every region
// where the capture of a host differs from the capture of the reference host. It writes <folder>/<screen>/<host>.png, measure.json and
// measure.md: one table of rows (element or text) with one column per host, one table of differing regions and the count of marks of
// each cause class per host. A cell is marked when its box differs from the reference by more than 0.5 point in x, y, w or h, a color
// by more than 2 of 255 in a channel, or when it is missing on a host while another host has it; each mark names its cause class:
// position/size, font/metric, color/token, missing/extra or rendering. It exits 1 when any cell or region is marked or a host cannot be
// measured, 2 on wrong arguments. The application of a host that ends during the run is a failure of that host with the file of its crash
// report, and none of its rows count (measured-hosts.mjs).
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { measureHosts } from "./measured-hosts.mjs";
import { isProgram } from "./program.mjs";
import { applicationExecutables, systemCommand } from "./platform/platform.js";
import { PAGE_HOST, TOLERANCE_PT, rectBox, run, settled, sokOf, textKey } from "./measure-room-hosts.mjs";

export const COLOR_TOLERANCE = 2;
export const CAUSES = ["position/size", "font/metric", "color/token", "missing/extra", "rendering"];
const HOSTS = new Set(["tauriv2", "wailsv3", "mygo", "gpuikit"]);
const COLOR_SIDES = ["fill", "top", "right", "bottom", "left", "ink"];
const round = (value) => Math.round(value * 10) / 10;

/** The options of the command line: {out, screen, reference, window, hosts: [{host, config, app}]}; a wrong command line throws. */
export function parseArguments(args) {
  const options = { out: null, screen: null, reference: PAGE_HOST, window: "main", again: false, hosts: [] };
  const rest = [];
  for (let i = 0; i < args.length; i += 1) {
    const flag = { "--out": "out", "--screen": "screen", "--reference": "reference", "--window": "window" }[args[i]];
    if (flag) {
      if (args[i + 1] === undefined) throw new Error(`${args[i]} needs a value`);
      options[flag] = args[i + 1];
      i += 1;
    } else if (args[i] === "--again") options.again = true;
    else if (args[i].startsWith("--")) throw new Error(`unknown option ${args[i]}`);
    else rest.push(args[i]);
  }
  if (!options.out) throw new Error("--out <folder> is required");
  if (!options.screen) throw new Error("--screen <name> is required");
  if (rest.length === 0 || rest.length % 3 !== 0) throw new Error("each host takes three arguments: <host> <config dir> <app bundle>");
  for (let i = 0; i < rest.length; i += 3) {
    const [name, config, app] = rest.slice(i, i + 3);
    const [host, own] = name.split("@");
    if (own === "") throw new Error(`${name} names no window after @`);
    if (!HOSTS.has(host)) throw new Error(`unknown host ${host}; the hosts are ${[...HOSTS].join(", ")}`);
    if (options.hosts.some((h) => h.host === host)) throw new Error(`host ${host} is given twice`);
    options.hosts.push({ host, config, app, window: own });
  }
  for (const target of options.hosts) target.window ??= options.window;
  if (!options.hosts.some((h) => h.host === options.reference)) throw new Error(`the reference host ${options.reference} is not measured`);
  return options;
}

/** The largest channel difference of two [r, g, b] colors, or null when either is missing. */
export function colorDelta(a, b) {
  if (!a || !b) return null;
  return Math.max(...a.map((value, i) => Math.abs(value - b[i])));
}

/** The cause class of a cell: null when it is not marked, else the first that applies of missing/extra, position/size or font/metric, color/token. */
export function causeOf(cell) {
  if (!cell.marked) return null;
  if (cell.missing || cell.unmatched) return "missing/extra";
  if (cell.delta) return (cell.kind === "text" || cell.kind === "ink") && !cell.withHolder ? "font/metric" : "position/size";
  if (cell.colorDelta) return "color/token";
  return "rendering";
}

const area = (b) => b.w * b.h;
const holds = (b, x, y) => x >= b.x && x <= b.x + b.w && y >= b.y && y <= b.y + b.h;
const overlaps = (a, b) => a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;
const sidesDelta = (box, base) => Object.fromEntries(["x", "y", "w", "h"].map((side) => [side, round(box[side] - base[side])]));
const beyond = (delta, tolerance) => Object.values(delta).some((value) => Math.abs(value) > tolerance);

const overlapShare = (a, b) => {
  const w = Math.min(a.x + a.w, b.x + b.w) - Math.max(a.x, b.x), h = Math.min(a.y + a.h, b.y + b.h) - Math.max(a.y, b.y);
  return w <= 0 || h <= 0 ? 0 : (w * h) / Math.min(area(a), area(b));
};

const lettersOf = (key) => key.slice("text: ".length).split(" #")[0];
export const PAIR_DISTANCE_PT = 48;

/** Whether two text keys are one text read with one letter changed, inserted or dropped, for keys of at least 3 letters. */
function oneLetterApart(a, b) {
  const x = [...a], y = [...b];
  if (Math.min(x.length, y.length) < 3 || Math.abs(x.length - y.length) > 1) return false;
  if (x.length === y.length) return x.filter((c, i) => c !== y[i]).length <= 1;
  const [long, short] = x.length > y.length ? [x, y] : [y, x];
  for (let i = 0; i < long.length; i += 1) if ([...long.slice(0, i), ...long.slice(i + 1)].join("") === short.join("")) return true;
  return false;
}
const centerGap = (a, b) => Math.hypot(a.x + a.w / 2 - (b.x + b.w / 2), a.y + a.h / 2 - (b.y + b.h / 2));

/**
 * The rows of a host with each text row keyed by the reference text that it is: the pairs of the same letters (or one letter
 * changed, inserted or dropped) within PAIR_DISTANCE_PT of each other are taken nearest first by the distance of their centers, so a misread occurrence does not shift the numbers of the
 * others; a host text left over takes the key of the reference text left over whose recognized box it overlaps by more than half of
 * the smaller box, so a label read with a mark or a neighbouring glyph stays one row. A host text paired with neither keeps its
 * letters with its own number after the reference keys.
 */
function placePairs(rows, referenceRows) {
  const texts = rows.filter((row) => row.kind === "text");
  const references = referenceRows.filter((row) => row.kind === "text");
  const placeOf = (row) => row.ocr ?? row.box;
  const pairs = [];
  for (const own of texts) {
    for (const base of references) {
      const a = lettersOf(own.key), b = lettersOf(base.key);
      const gap = centerGap(placeOf(own), placeOf(base));
      if (gap <= PAIR_DISTANCE_PT && (a === b || oneLetterApart(a, b))) pairs.push({ own, base, gap: gap + (a === b ? 0 : 0.01) });
    }
  }
  pairs.sort((x, y) => x.gap - y.gap);
  const keyOf = new Map(), used = new Set();
  for (const { own, base } of pairs) {
    if (keyOf.has(own) || used.has(base.key)) continue;
    keyOf.set(own, base.key); used.add(base.key);
  }
  for (const own of texts.filter((row) => !keyOf.has(row))) {
    let best = null, share = 0.5;
    for (const base of references.filter((row) => !used.has(row.key))) {
      const value = overlapShare(placeOf(own), placeOf(base));
      if (value > share) { best = base; share = value; }
    }
    if (best) { keyOf.set(own, best.key); used.add(best.key); }
  }
  const counts = new Map();
  const taken = new Set([...used, ...referenceRows.map((row) => row.key)]);
  return rows.map((row) => {
    if (row.kind !== "text") return row;
    if (keyOf.has(row)) return { ...row, key: keyOf.get(row) };
    const letters = lettersOf(row.key);
    let n = counts.get(letters) ?? 1, key;
    do { key = n === 1 ? `text: ${letters}` : `text: ${letters} #${n}`; n += 1; } while (taken.has(key));
    counts.set(letters, n); taken.add(key);
    return { ...row, key };
  });
}

/** The reference texts that a host neither read nor read another text over: [{key, box}] with the recognized box of the reference, where the ink of the host is looked up. */
export function unreadBoxes(referenceRows, hostRows) {
  const keys = new Set(hostRows.map((row) => row.key));
  const texts = hostRows.filter((row) => row.kind === "text");
  return referenceRows.filter((row) => row.kind === "text" && !keys.has(row.key))
    .filter((row) => !texts.some((text) => overlapShare(text.ocr ?? text.box, row.ocr ?? row.box) > 0))
    .map((row) => ({ key: row.key, box: row.ocr ?? row.box }));
}

/** The key of the smallest element of `rows` whose box holds the center of `box`, or null. */
function holderOf(rows, box) {
  const cx = box.x + box.w / 2, cy = box.y + box.h / 2;
  const holding = rows.filter((row) => row.kind === "element" && holds(row.box, cx, cy));
  holding.sort((a, b) => area(a.box) - area(b.box));
  return holding[0]?.key ?? null;
}

/**
 * The comparison of the measured hosts: `measured` maps each host to {rows: [{key, kind, box, colors?, text?}], missing: {key:
 * reason}, failed?}. It returns {reference, hosts, tolerance, colorTolerance, rows: [{key, kind, holder, cells: {host: cell}}],
 * findings}: a row for every key of any host, each cell {box, missing, unmatched, delta, colorDelta, withHolder, marked, cause}. A text
 * row names the smallest element of the reference that holds its center; a text whose box moved as its holder moved (the difference
 * of the two within the tolerance) moved with it (position/size), else it moved within it (font/metric).
 */
export function compareScreens(measured, reference, tolerance = TOLERANCE_PT, colorTolerance = COLOR_TOLERANCE) {
  const hosts = Object.keys(measured);
  const order = [];
  const kinds = new Map();
  const paired = {};
  for (const host of [reference, ...hosts.filter((h) => h !== reference)]) {
    paired[host] = host === reference ? measured[host].rows : placePairs(measured[host].rows, paired[reference]);
    for (const row of paired[host]) if (!kinds.has(row.key)) { kinds.set(row.key, row.kind); order.push(row.key); }
  }
  const byKey = Object.fromEntries(hosts.map((host) => [host, new Map(paired[host].map((row) => [row.key, row]))]));
  const referenceRows = paired[reference];
  let findings = 0;
  const rows = order.map((key) => {
    const kind = kinds.get(key);
    const base = byKey[reference].get(key);
    const holder = kind === "ink" ? (base?.of ?? null) : kind === "text" && base ? holderOf(referenceRows, base.box) : null;
    const cells = {};
    for (const host of hosts) {
      const own = byKey[host].get(key);
      let cell;
      if (!own) {
        cell = { box: null, kind, missing: true, marked: true, reason: measured[host].failed ?? measured[host].missing?.[key] ?? "not drawn" };
      } else {
        cell = { box: own.box, kind, missing: false, unmatched: false, delta: null, colorDelta: null, marked: false };
        if (own.text !== undefined) cell.text = own.text;
        if (own.unread) cell.unread = true;
        if (own.colors) cell.colors = own.colors;
        if (host !== reference && !base) cell.unmatched = true;
        if (host !== reference && base) {
          const delta = sidesDelta(own.box, base.box);
          if (beyond(delta, tolerance)) {
            cell.delta = Object.fromEntries(Object.entries(delta).filter(([, value]) => value !== 0));
            const theirs = holder ? byKey[host].get(holder) : null;
            if (holder && theirs) {
              const moved = sidesDelta(theirs.box, byKey[reference].get(holder).box);
              const relative = Object.fromEntries(Object.keys(delta).map((side) => [side, side === "x" || side === "y" ? delta[side] - moved[side] : delta[side]]));
              cell.withHolder = !beyond(relative, tolerance);
            }
          }
          const colors = Object.fromEntries(COLOR_SIDES.map((side) => [side, colorDelta(own.colors?.[side], base.colors?.[side])])
            .filter(([, value]) => value !== null && value > colorTolerance));
          if (Object.keys(colors).length > 0) cell.colorDelta = colors;
          if (own.text !== undefined && base.text !== undefined && textKey(own.text) !== textKey(base.text)) cell.read = own.text;
        }
        cell.marked = cell.unmatched || cell.delta !== null || cell.colorDelta !== null;
      }
      if (holder) cell.holder = holder;
      cell.cause = causeOf(cell);
      if (cell.marked) findings += 1;
      cells[host] = cell;
    }
    return { key, kind, holder, cells };
  });
  return { reference, hosts, tolerance, colorTolerance, rows, findings };
}

/**
 * The text rows of the recognized lines `lines` ({text, x, y, w, h} in pixels) with the sample of each line `samples` ({fill, ink,
 * inkBox} in pixels, one per line), in points of `scale` pixels per point, in reading order. The box of a row is the ink box of its
 * line, the box of the pixels that differ from the fill, and the recognized box when the line has no ink; `ocr` keeps the recognized
 * box. A line without a letter or digit is no row, and a text that occurs more than once gets ` #<n>`.
 */
export function inkRows(lines, samples, scale) {
  const scaled = (b) => ({ x: round(b.x / scale), y: round(b.y / scale), w: round(b.w / scale), h: round(b.h / scale) });
  const inside = lines.map((line, i) => ({ line, sample: samples[i] }))
    .filter(({ line }) => textKey(line.text) !== "")
    .map(({ line, sample }) => ({
      text: line.text.trim(), ocr: scaled(line), ink: Boolean(sample?.inkBox),
      box: sample?.inkBox ? scaled(sample.inkBox) : scaled(line),
      colors: { fill: sample?.fill ?? null, ink: sample?.ink ?? null },
    }))
    .sort((a, b) => (Math.abs(a.ocr.y - b.ocr.y) > 4 ? a.ocr.y - b.ocr.y : a.ocr.x - b.ocr.x));
  const seen = new Map();
  return inside.map((row) => {
    const key = textKey(row.text);
    const n = (seen.get(key) ?? 0) + 1;
    seen.set(key, n);
    return { key: n === 1 ? `text: ${key}` : `text: ${key} #${n}`, kind: "text", ...row };
  });
}

/**
 * The ink rows of the elements `rows` with their samples `samples` (pixels, one per row): for each element whose box holds ink, a row
 * `ink: <key>` with the ink box in points of `scale` pixels per point and the ink color, so the place of the text or icon of an
 * element is compared without the text recognition.
 */
export function elementInkRows(rows, samples, scale) {
  return rows.flatMap((row, i) => {
    const ink = samples[i]?.inkBox;
    if (!ink) return [];
    return [{ key: `ink: ${row.key}`, kind: "ink", of: row.key, box: { x: round(ink.x / scale), y: round(ink.y / scale), w: round(ink.w / scale), h: round(ink.h / scale) }, colors: { ink: samples[i].ink } }];
  });
}

/**
 * The rows of the regions where the capture of `host` differs from the capture of the reference ({x, y, w, h, max, pixels} in pixels):
 * each with its box in points, `within`, the smallest element of the reference that holds its center, and its cause: the cause of
 * the smallest marked row of the host that it overlaps, with that key, or rendering when no marked row explains it.
 */
export function regionRows(host, regions, scale, comparison) {
  const referenceRows = comparison.rows.filter((row) => row.cells[comparison.reference]?.box)
    .map((row) => ({ key: row.key, kind: row.kind, box: row.cells[comparison.reference].box }));
  const marked = comparison.rows.filter((row) => row.cells[host]?.marked)
    .map((row) => ({ key: row.key, cause: row.cells[host].cause, boxes: [row.cells[host].box, row.cells[comparison.reference]?.box].filter(Boolean) }));
  return regions.map((region) => {
    const box = { x: round(region.x / scale), y: round(region.y / scale), w: round(region.w / scale), h: round(region.h / scale) };
    const explained = marked.filter((row) => row.boxes.some((b) => overlaps(b, box)))
      .sort((a, b) => Math.min(...a.boxes.map(area)) - Math.min(...b.boxes.map(area)))[0];
    return { box, max: region.max, pixels: region.pixels, within: holderOf(referenceRows, box), cause: explained ? `${explained.cause} (${explained.key})` : "rendering" };
  });
}

const hex = (c) => `#${c.map((v) => v.toString(16).padStart(2, "0")).join("")}`;
const escape = (text) => String(text).replaceAll("|", "/");
const boxText = (b) => `${b.x} ${b.y} ${b.w} ${b.h}`;

function cellText(cell) {
  if (cell.missing) return `! missing (${escape(cell.reason)}) ${cell.cause}`;
  const read = cell.read ? ` read "${escape(cell.read)}"` : cell.unread ? " ink only" : "";
  if (!cell.marked) return `${boxText(cell.box)}${read}`;
  const parts = [];
  if (cell.delta) parts.push(Object.entries(cell.delta).map(([side, value]) => `${side}${value > 0 ? "+" : ""}${value}`).join(" "));
  if (cell.colorDelta) parts.push(...Object.entries(cell.colorDelta).map(([side, value]) => `${side} ${hex(cell.colors[side])} Δ${value}`));
  if (cell.unmatched) parts.push("no reference");
  return `! ${boxText(cell.box)}${read} (${parts.join("; ")}) ${cell.cause}`;
}

/** The counts of marks of each cause class of `host`: the marked cells and the regions that no marked row explains (rendering). */
export function causeCounts(comparison, regions, host) {
  const counts = Object.fromEntries(CAUSES.map((cause) => [cause, 0]));
  for (const row of comparison.rows) if (row.cells[host]?.marked) counts[row.cells[host].cause] += 1;
  for (const region of regions[host] ?? []) if (region.cause === "rendering") counts.rendering += 1;
  return counts;
}

/** The markdown report of one screen: the rows table, the regions table and the counts of each cause class per host. */
export function markdownReport(screen, comparison, regions = {}, errors = {}) {
  const hosts = [comparison.reference, ...comparison.hosts.filter((h) => h !== comparison.reference)];
  const lines = [
    `# ${screen}`,
    "",
    `Reference ${comparison.reference}; a cell marked ! differs by more than ${comparison.tolerance} pt in x y w h or ${comparison.colorTolerance} of 255 in a color channel, or is missing, with its cause class.`,
    "",
    "## Marks per host",
    "",
    `| host | ${CAUSES.join(" | ")} | total |`,
    `|---|${CAUSES.map(() => "---").join("|")}|---|`,
    ...hosts.filter((host) => host !== comparison.reference).map((host) => {
      const counts = causeCounts(comparison, regions, host);
      return `| ${host} | ${CAUSES.map((cause) => counts[cause]).join(" | ")} | ${Object.values(counts).reduce((a, b) => a + b, 0)} |`;
    }),
    "",
    "## Rows",
    "",
    `| row | kind | ${hosts.join(" | ")} |`,
    `|---|---|${hosts.map(() => "---").join("|")}|`,
    ...comparison.rows.map((row) => `| ${escape(row.key)} | ${row.kind} | ${hosts.map((host) => cellText(row.cells[host])).join(" | ")} |`),
    "",
    "## Differing regions",
    "",
    "| host | x y w h | max | pixels | within | cause |",
    "|---|---|---|---|---|---|",
    ...hosts.flatMap((host) => (regions[host] ?? []).map((r) => `| ${host} | ${boxText(r.box)} | ${r.max} | ${r.pixels} | ${escape(r.within ?? "-")} | ${escape(r.cause)} |`)),
  ];
  const failed = Object.entries(errors);
  if (failed.length > 0) lines.push("", "Hosts that could not be measured:", "", ...failed.map(([host, text]) => `- ${host}: ${text}`));
  return `${lines.join("\n")}\n`;
}

/** Runs screen-pixels.swift with `values` and returns its JSON lines. */
async function pixels(...values) {
  const [program, args] = systemCommand("screenPixels", values);
  const answer = await run(program, args);
  if (answer.status !== 0) throw new Error(`screen-pixels ${values[0]} failed: ${answer.stderr.trim()}`);
  return answer.stdout.split("\n").filter(Boolean).map((line) => JSON.parse(line));
}

/** The rects of every index of the element `name` on the window and then on each of `surfaces` until one has it: [{index, box}]. */
async function elementBoxes(s, name, window, surfaces) {
  let reason = null;
  for (const surface of [null, ...surfaces]) {
    const boxes = [];
    for (let index = 0; ; index += 1) {
      const answer = await s.call("element", "rect", name, "--window", window, ...(surface ? ["--surface", surface] : []), ...(index > 0 ? ["--index", String(index)] : []));
      if (answer.status !== 0) {
        if (index === 0) reason ??= answer.stderr.trim().replace(/^sok: /, "").replace(/ \(\d+\)$/, "");
        break;
      }
      const box = rectBox(JSON.parse(answer.stdout));
      if (box.w > 0 && box.h > 0) boxes.push({ index, box });
    }
    if (boxes.length > 0) return { boxes };
  }
  return { boxes: [], reason: reason ?? "no surface" };
}

/** The surfaces whose elements a screen shows: the active tab of each card and each layer of core.grid (null on the project home) and each mounted section of core.sidebars. */
export function surfacesOf(grid, sidebars) {
  return [...new Set([
    ...(grid?.cards ?? []).flatMap((card) => (card.tabs ?? []).filter((tab) => tab.active).map((tab) => tab.tab)),
    ...(grid?.layers ?? []).map((layer) => layer.tab).filter(Boolean),
    ...(sidebars ?? []).flatMap((bar) => bar.sections.filter((section) => section.mounted).map((section) => section.surfaceId)),
  ])];
}

/** Measures the screen of one host: its capture, every element row and every text row, each with its colors. */
export async function measureScreen({ host, config, app, window }, { folder }) {
  const { sok } = await applicationExecutables(app, host);
  const s = sokOf(sok, config);
  const state = await settled(sok, config, window);
  if (state?.settled === null) await s.json("host.window.presented", "--window", window);
  const { scale } = await s.json("status", "host.window", "--window", window);
  const grid = await s.json("status", "core.grid", "--window", window);
  const sidebars = await s.json("status", "core.sidebars", "--window", window);
  const surfaces = surfacesOf(grid, sidebars);
  const exposures = await s.json("exposures", "--window", window);
  const names = [...new Set(exposures.element.map((e) => e.name))].sort();
  const rows = [];
  const missing = {};
  for (const name of names) {
    const found = await elementBoxes(s, name, window, surfaces);
    if (found.boxes.length === 0) missing[name] = found.reason;
    for (const { index, box } of found.boxes) rows.push({ key: index === 0 ? name : `${name} #${index}`, kind: "element", box });
  }
  const capture = await s.json("capture", "--window", window, "--covered");
  const png = join(folder, `${host}.png`);
  copyFileSync(capture.path, png);
  const [program, args] = systemCommand("textBoxes", [png]);
  const ocr = await run(program, args);
  if (ocr.status !== 0) throw new Error(`the text recognition of ${png} failed: ${ocr.stderr.trim()}`);
  const lines = ocr.stdout.split("\n").filter(Boolean).map((line) => JSON.parse(line));
  // The recognized box of a line can cut the ink of its first and last glyph, so the ink is read in the box grown by 2 pixels.
  const boxes = [...rows.map((row) => ({ x: row.box.x * scale, y: row.box.y * scale, w: row.box.w * scale, h: row.box.h * scale })),
    ...lines.map((line) => ({ x: line.x - 2, y: line.y - 2, w: line.w + 4, h: line.h + 4 }))];
  const boxesFile = join(folder, `${host}-boxes.json`);
  writeFileSync(boxesFile, JSON.stringify(boxes));
  const samples = await pixels("sample", png, boxesFile);
  const elements = rows.length;
  rows.forEach((row, i) => { const { fill, top, right, bottom, left } = samples[i]; row.colors = { fill, top, right, bottom, left }; });
  rows.push(...elementInkRows(rows.slice(0, elements), samples, scale));
  rows.push(...inkRows(lines, samples.slice(elements), scale));
  return { scale, png, rows, missing };
}

/** The text rows of the unread reference texts `unread` whose place holds ink in the capture of the host, with the ink box of the host. */
async function unreadInk(own, unread, folder, host) {
  if (unread.length === 0) return [];
  const { scale } = own;
  const file = join(folder, `${host}-unread.json`);
  writeFileSync(file, JSON.stringify(unread.map(({ box }) => ({ x: (box.x - 2) * scale, y: (box.y - 2) * scale, w: (box.w + 4) * scale, h: (box.h + 4) * scale }))));
  const samples = await pixels("sample", own.png, file);
  return unread.flatMap(({ key, box }, i) => samples[i].inkBox ? [{
    key, kind: "text", unread: true, ocr: box,
    box: { x: round(samples[i].inkBox.x / scale), y: round(samples[i].inkBox.y / scale), w: round(samples[i].inkBox.w / scale), h: round(samples[i].inkBox.h / scale) },
    colors: { fill: samples[i].fill, ink: samples[i].ink },
  }] : []);
}

async function main(argv) {
  let options;
  try { options = parseArguments(argv); } catch (error) {
    process.stderr.write(`measure-host-screens: ${error.message}\n`);
    return 2;
  }
  const folder = join(options.out, options.screen);
  mkdirSync(folder, { recursive: true });
  let measured = {};
  let errors = {};
  if (options.again) {
    // --again compares the rows that the last measurement of the screen stored again, without asking the hosts.
    ({ measured } = JSON.parse(readFileSync(join(folder, "measure.json"), "utf8")));
  } else {
    ({ measured, errors } = await measureHosts(options.hosts, (target) => measureScreen(target, { folder })));
  }
  const base0 = measured[options.reference];
  for (const host of Object.keys(measured).filter((h) => h !== options.reference && measured[h].png && base0.png)) {
    measured[host].rows = measured[host].rows.filter((row) => !row.unread);
    try { measured[host].rows.push(...await unreadInk(measured[host], unreadBoxes(base0.rows, measured[host].rows), folder, host)); } catch (error) { errors[host] = error.message; }
  }
  for (const [host, text] of Object.entries(errors)) process.stderr.write(`measure-host-screens: ${host}: ${text}\n`);
  const comparison = compareScreens(measured, options.reference);
  const regions = {};
  const base = measured[options.reference];
  for (const host of comparison.hosts.filter((h) => h !== options.reference && measured[h].png && base.png)) {
    try {
      regions[host] = regionRows(host, await pixels("diff", base.png, measured[host].png, String(COLOR_TOLERANCE)), base.scale, comparison);
    } catch (error) {
      errors[host] = error.message;
    }
  }
  const counts = Object.fromEntries(comparison.hosts.filter((h) => h !== options.reference).map((host) => [host, causeCounts(comparison, regions, host)]));
  writeFileSync(join(folder, "measure.json"), `${JSON.stringify({ screen: options.screen, hosts: options.hosts.map(({ host, app, window }) => ({ host, app, window, scale: measured[host].scale ?? null })), errors, counts, ...comparison, regions, measured }, null, 2)}\n`);
  writeFileSync(join(folder, "measure.md"), markdownReport(options.screen, comparison, regions, errors));
  const regionCount = Object.values(regions).reduce((sum, list) => sum + list.length, 0);
  process.stdout.write(`measure-host-screens: ${options.screen}: ${comparison.rows.length} rows, ${comparison.findings} marked cells, ${regionCount} regions, ${Object.keys(errors).length} hosts not measured: ${join(folder, "measure.md")}\n`);
  return comparison.findings > 0 || regionCount > 0 || Object.keys(errors).length > 0 ? 1 : 0;
}

if (isProgram(import.meta.url)) process.exitCode = await main(process.argv.slice(2));
