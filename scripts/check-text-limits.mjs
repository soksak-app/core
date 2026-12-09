// Checks the text limits of the specification (docs/spec/text-limits.md). The inventory check finds each sentence of docs/spec/*.md that
// states a number of characters, Unicode scalar values, UTF-16 code units or code points, and requires an entry of
// docs/spec/text-limits.json for it: the file, a text of the line that names the place of the limit, and the number. An entry whose
// text or number the specification no longer holds fails too, so the list and the specification change together. An entry of the
// class platform names the unit of its platform, which its line states, and an entry of the class text is stated in characters, the
// one word of docs/spec/text-limits.md#unit for Unicode scalar values. An entry with `of` restates another limit: it has the number of
// that limit and its clause links the file of that limit (sourceProblems). The coverage check (--coverage) requires for each entry of the
// class text a case of docs/spec/cases/text-lengths.json, a limit by its name or a list of cuts by its key, and a replay of that case in each host that the
// entry names: the test file of the host in `replays` holds the name of the case as a quoted text.
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { isProgram } from "./program.mjs";

// A number followed by a unit of text length.
const LIMIT = /(\d[\d,]*) (characters|Unicode scalar values|UTF-16 code units|code points)\b/g;
const CLASSES = new Set(["observed", "ascii", "platform", "text", "plugin"]);

/** limitsOf returns each limit sentence of the English specification files of root: {spec, line, number, unit, text}. */
export function limitsOf(root) {
  const directory = join(root, "docs/spec");
  const found = [];
  for (const spec of readdirSync(directory).filter((name) => name.endsWith(".md") && !name.endsWith(".ko.md")).sort()) {
    readFileSync(join(directory, spec), "utf8").split("\n").forEach((text, index) => {
      for (const match of text.matchAll(LIMIT)) found.push({ spec, line: index + 1, number: Number(match[1].replaceAll(",", "")), unit: match[2], text });
    });
  }
  return found;
}

/** inventoryProblems returns the problems of the list of root against its specification. */
export function inventoryProblems(root) {
  const list = JSON.parse(readFileSync(join(root, "docs/spec/text-limits.json"), "utf8"));
  const problems = [];
  const entries = list.limits ?? [];
  entries.forEach((entry, index) => {
    if (!CLASSES.has(entry.class)) problems.push(`entry ${index} (${entry.spec}: ${entry.where}) has the class ${entry.class}, not one of ${[...CLASSES].join(", ")}`);
    if (entry.class === "platform" && typeof entry.unit !== "string") problems.push(`entry ${index} (${entry.spec}: ${entry.where}) of the class platform names no unit`);
    // A limit that a plugin holds names the repository of the plugin, whose tests replay it (docs/spec/text-limits.md).
    if (entry.class === "plugin" && typeof entry.repository !== "string") problems.push(`entry ${index} (${entry.spec}: ${entry.where}) of the class plugin names no repository`);
  });
  const used = new Set();
  for (const limit of limitsOf(root)) {
    const at = entries.findIndex((entry, index) => !used.has(index) && entry.spec === limit.spec && entry.number === limit.number && limit.text.includes(entry.where));
    if (at < 0) {
      problems.push(`${limit.spec}:${limit.line} states ${limit.number} without an entry of docs/spec/text-limits.json`);
      continue;
    }
    used.add(at);
    const entry = entries[at];
    if (entry.class === "platform" && !limit.text.includes(entry.unit)) problems.push(`${limit.spec}:${limit.line} states the platform limit ${limit.number} without its unit ${entry.unit}`);
    // A text limit is stated in characters, which docs/spec/text-limits.md#unit defines as Unicode scalar values.
    if ((entry.class === "text" || entry.class === "plugin") && limit.unit !== "characters") problems.push(`${limit.spec}:${limit.line} states the text limit ${limit.number} in ${limit.unit}, not in characters`);
  }
  entries.forEach((entry, index) => {
    if (!used.has(index)) problems.push(`entry ${index} (${entry.spec}: ${entry.where}, ${entry.number}) names no limit of the specification`);
  });
  problems.push(...sourceProblems(root));
  return problems;
}

/** clauseOf returns the clause of text around index: the text between the ". " or "; " before it and the one after it. */
function clauseOf(text, index) {
  const start = Math.max(text.lastIndexOf(". ", index), text.lastIndexOf("; ", index)) + 1;
  const ends = [text.indexOf(". ", index), text.indexOf("; ", index)].filter((end) => end >= 0);
  return text.slice(start, ends.length > 0 ? Math.min(...ends) + 1 : text.length);
}

/**
 * sourceProblems returns the problems of the entries of root that take their number from another limit: an entry with `of`, {spec,
 * case}, states the limit of the entry of that file and case, so its number is the number of that entry and the clause of its sentence
 * links that file, so a reader finds the limit that the number restates and the two do not change apart.
 */
export function sourceProblems(root) {
  const list = JSON.parse(readFileSync(join(root, "docs/spec/text-limits.json"), "utf8"));
  const entries = list.limits ?? [];
  const problems = [];
  // The entries of one file, text and number take the places of that text in the file in order, as the inventory pairs them.
  const taken = new Map();
  for (const entry of entries.filter((item) => item.of !== undefined)) {
    const name = `${entry.spec}: ${entry.where}, ${entry.number}`;
    const source = entries.find((item) => item.spec === entry.of.spec && item.case === entry.of.case);
    if (source === undefined) problems.push(`${name} takes its number from ${entry.of.spec} ${entry.of.case}, which the list does not hold`);
    else if (source.number !== entry.number) problems.push(`${name} restates ${entry.of.spec} ${entry.of.case}, which is ${source.number}`);
    const stated = `${entry.where} ${entry.number}`;
    const lines = readFileSync(join(root, "docs/spec", entry.spec), "utf8").split("\n");
    const places = lines.flatMap((text, line) => [...text.matchAll(new RegExp(stated.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"), "g"))].map((match) => ({ line, at: match.index })));
    const key = `${entry.spec}\0${stated}`;
    const nth = taken.get(key) ?? 0;
    taken.set(key, nth + 1);
    // An entry whose sentence the specification no longer holds is a problem of the inventory.
    if (nth >= places.length) continue;
    const { line, at } = places[nth];
    const clause = clauseOf(lines[line], at + entry.where.length);
    const links = [`](${entry.of.spec}#`, `](${entry.of.spec})`, ...(entry.of.spec === entry.spec ? ["](#"] : [])];
    if (!links.some((link) => clause.includes(link))) problems.push(`${entry.spec}:${line + 1} restates ${entry.number} of ${entry.of.spec} ${entry.of.case} without a link to ${entry.of.spec} in its clause`);
  }
  return problems;
}

// The sources that count the length of a text against a limit: the plugin SDK, the page, mygo and gpuikit workbenches and the two
// sok implementations, without their tests and without the folders of an operating system (platform/), whose calls take the units of
// that system (docs/spec/text-limits.md#unit).
const UNIT_SOURCES = [
  /^packages\/plugin-api\/[^/]+\.js$/,
  /^packages\/workbench\/[^/]+\.js$/,
  /^packages\/workbench-mygo\/src\/.+\.go$/,
  /^packages\/workbench-gpuikit\/src\/.+\.rs$/,
  /^packages\/sok\/go\/src\/.+\.go$/,
  /^packages\/sok\/rust\/src\/.+\.rs$/,
];
// A count of UTF-16 code units, and the maxLength of a text field, which a browser counts in UTF-16 code units.
const OTHER_UNITS = /encode_utf16\b|utf16\.Encode\(|\butf16Length\(|\butf16_length\(|\.maxLength\s*=(?!=)/;
// The mark of a use whose unit a platform or another program sets, which a comment on the line or on one of the three lines above
// states with the unit and its reason, such as the selection offsets of an input method or the hash of a design.
const PLATFORM_UNIT = /platform unit:/;
// The length of a JavaScript string, in UTF-16 code units, compared with a limit: a name that ends in LIMIT or MAX, a maxLength or a
// number of two digits or more, on either side. The length of spread characters, [...text].length, counts characters and is left out.
const JS_LENGTH = /(?<!\])\.length\s*(?:[<>]=?|===?)\s*(?:[\w$.]*(?:LIMIT|MAX|[Mm]axLength)\b|\d{2,})|(?:[\w$.]*(?:LIMIT|MAX|[Mm]axLength)\b|\d{2,})\s*(?:[<>]=?|===?)\s*[\w$.]*(?<!\])\.length\b/;
// The mark of a JavaScript length that counts the items of a list, such as the arguments of a program or characters spread from a
// text, on the line or on one of the three lines above.
const ITEM_COUNT = /counts items:/;

/**
 * unitProblems returns the lines of the sources of root, the tracked files that UNIT_SOURCES names without tests, that count UTF-16
 * code units or set the maxLength of a text field without the mark of a platform unit: a text limit counts characters
 * (docs/spec/text-limits.md#unit), and the cases of each limit replay a character outside the basic plane.
 */
export function unitProblems(root, files) {
  const problems = [];
  for (const file of files.filter((path) => UNIT_SOURCES.some((source) => source.test(path)) && !/(_test\.(go|rs)|\/tests?\/|\/platform\/)/.test(path))) {
    const lines = readFileSync(join(root, file), "utf8").split("\n");
    lines.forEach((line, index) => {
      const above = lines.slice(Math.max(0, index - 3), index + 1);
      const length = file.endsWith(".js") && JS_LENGTH.test(line) && !above.some((text) => ITEM_COUNT.test(text));
      if (!OTHER_UNITS.test(line) && !length) return;
      if (above.some((text) => PLATFORM_UNIT.test(text))) return;
      problems.push(`${file}:${index + 1} counts UTF-16 code units, not characters: ${line.trim()}`);
    });
  }
  return problems;
}

/** trackedFiles returns the files that git tracks in root. */
export function trackedFiles(root) {
  return execFileSync("git", ["ls-files"], { cwd: root, encoding: "utf8" }).split("\n").filter(Boolean);
}

/** The manifest cases, which the manifest readers replay whole. */
const MANIFEST_CASES = "docs/spec/cases/manifest-validation.json";

/**
 * manifestProblems returns the problems of the manifest cases of a limit that a manifest reader checks: for each of its
 * cases, `<case>-wide-<number>` is accepted and `<case>-wide-<number + 1>` is refused, both with a character outside the basic
 * multilingual plane, and the replay of each host of the entry runs the manifest cases.
 */
function manifestProblems(name, entry, manifestCases, replayOf) {
  const problems = [];
  for (const [id, accepted] of entry.manifest.cases.flatMap((name) => [[`${name}-wide-${entry.number}`, true], [`${name}-wide-${entry.number + 1}`, false]])) {
    const found = manifestCases.get(id);
    if (found === undefined) problems.push(`${name} has no case ${id} of ${MANIFEST_CASES}`);
    else if ((found.accepted === true) !== accepted) problems.push(`${name}: the case ${id} of ${MANIFEST_CASES} is ${accepted ? "not accepted" : "not refused"}`);
    else if (!JSON.stringify(found.manifest).includes(WIDE)) problems.push(`${name}: the case ${id} of ${MANIFEST_CASES} has no character outside the basic multilingual plane`);
  }
  // default: an entry without hosts names no replay.
  for (const host of entry.manifest.hosts ?? []) {
    const { problem, file, text } = replayOf(name, host);
    if (problem !== undefined) problems.push(problem);
    else if (!text.includes("manifest-validation.json")) problems.push(`${name}: the replay of ${host} (${file}) does not run ${MANIFEST_CASES}`);
  }
  return problems;
}

/** The character outside the basic multilingual plane of the cases, two UTF-16 code units and one character. */
const WIDE = "\u{1F600}";

/**
 * coverageProblems returns the entries of the class text of root without a case or without the replay of a host that they
 * name; an entry of a limit that the manifest readers check names its manifest cases and their hosts (`manifest`).
 */
export function coverageProblems(root) {
  const list = JSON.parse(readFileSync(join(root, "docs/spec/text-limits.json"), "utf8"));
  const casesPath = join(root, "docs/spec/cases/text-lengths.json");
  // default: a repository without the case file has no case.
  const file = existsSync(casesPath) ? JSON.parse(readFileSync(casesPath, "utf8")) : {};
  // A case is a limit of `limits` by its name, or a list of cuts by its key, such as errorLines.
  const cases = new Set([
    // default: a case file without limits has no limit.
    ...(file.limits ?? []).map((item) => item.name),
    ...Object.keys(file).filter((key) => key !== "limits" && Array.isArray(file[key])),
  ]);
  const replays = list.replays ?? {};
  const problems = [];
  const manifestPath = join(root, MANIFEST_CASES);
  // default: a repository without the manifest case file has no manifest case.
  const manifestCases = new Map((existsSync(manifestPath) ? JSON.parse(readFileSync(manifestPath, "utf8")).cases : []).map((item) => [item.id, item]));
  // replayOf returns the text of the replay of host, the text of each of its files when it has several, or a problem of the entry.
  const replayOf = (name, host) => {
    if (replays[host] === undefined) return { problem: `${name} names the host ${host}, which has no replay in docs/spec/text-limits.json` };
    const files = [replays[host]].flat();
    const text = files.map((file) => join(root, file)).map((path) => (existsSync(path) ? readFileSync(path, "utf8") : "")).join("\n");
    return { file: files.join(", "), text };
  };
  for (const entry of (list.limits ?? []).filter((item) => item.class === "text")) {
    const name = `${entry.spec}: ${entry.where}, ${entry.number}`;
    if (entry.manifest !== undefined) problems.push(...manifestProblems(name, entry, manifestCases, replayOf));
    if (entry.case === undefined && entry.manifest !== undefined) continue;
    if (!cases.has(entry.case)) {
      problems.push(`${name} has no case of docs/spec/cases/text-lengths.json`);
      continue;
    }
    for (const host of entry.hosts ?? []) {
      const { problem, file, text } = replayOf(name, host);
      if (problem !== undefined) problems.push(problem);
      else if (!text.includes(`"${entry.case}"`)) problems.push(`${name}: the replay of ${host} (${file}) does not run the case ${entry.case}`);
    }
  }
  return problems;
}


// The script runs when it is the program, also when its path is a symbolic link to it.
if (isProgram(import.meta.url)) {
  const args = process.argv.slice(2);
  const coverage = args.includes("--coverage");
  // --units adds to the inventory the sources of the files that git tracks in the repository, which count no text in UTF-16 code
  // units without the mark of a platform unit; the pre-commit hook runs it.
  const units = args.includes("--units");
  // The argument that is no option names the repository to check; the default is this repository.
  const root = args.find((arg) => !arg.startsWith("--")) ?? fileURLToPath(new URL("..", import.meta.url));
  const problems = coverage ? coverageProblems(root) : [...inventoryProblems(root), ...(units ? unitProblems(root, trackedFiles(root)) : [])];
  const what = coverage ? "Text limit coverage" : "Text limit inventory";
  if (problems.length > 0) {
    console.error(`${what} checks failed: ${problems.length} problems:\n${problems.map((problem) => `  ${problem}`).join("\n")}`);
    process.exit(1);
  }
  console.log(`${what} checks passed.`);
}
