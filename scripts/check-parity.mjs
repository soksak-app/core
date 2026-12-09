#!/usr/bin/env node
// The parity check of the workbenches (docs/spec/host-parity.md#parity-facts): one entry point that reads the parity facts of each
// workbench of the implementations table from the syntax trees of its sources, judges each contract kind against its table of the
// specification, and prints one sorted report of the gaps of every kind for every workbench. The rule 5 lists of the checklists must
// equal that report: an unlisted gap, a listed id that is no gap and a closed item with a gap fail, in both directions.
//
//   node scripts/check-parity.mjs                      judge every kind; exit 1 on a failure
//   node scripts/check-parity.mjs --report             also print the gaps of every kind, sorted, the drawing share and the case
//                                                      files of docs/spec/cases that no row of the workbench or runtime cases names
//   node scripts/check-parity.mjs --out <folder>       also write the facts of each workbench and the report to the folder
//   node scripts/check-parity.mjs --write-drawing      write docs/spec/drawing-sites.json from the facts
//   node scripts/check-parity.mjs --languages <list>   read only the workbenches of these languages (comma separated)
//   node scripts/check-parity.mjs --roots <folders>    also report the drawing of these repositories (comma separated), such
//                                                      as a plugin repository, each named by its folder; they are not judged
//
// The Go facts come from `go run scripts/parity-go.go` and the Rust facts from `cargo run -q --locked -p soksak-rust-syntax -- --parity`;
// a run with --languages JavaScript needs neither. The report holds no time and no absolute path, so two runs on one tree give the same
// bytes.
import { mkdirSync, readFileSync, readdirSync, writeFileSync, existsSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { tableCells } from "./markdown-table.mjs";
import { runtimeCaseRows } from "./check-parity-runtime.mjs";
import { routerOutputs } from "./generate-contract.mjs";
import { VIEW_CALLS_SPEC, auditWorkbenchViewCalls, hostParityFailures, repositoryViewRouter, specViewCalls } from "./check-hosts-same.mjs";
import { auditExemptions, collectGaps, repositoryExemptions } from "./workbench-exemptions.mjs";
import { repositoryWorkbenches } from "./workbench-implementations.mjs";
import { caseFiles, factsText, nativeRouter, rawFacts, workbenchFacts, workbenchMentions, workbenchSources } from "./parity/facts.mjs";
import { basename } from "node:path";

const ROOT = fileURLToPath(new URL("../", import.meta.url));
const compare = (left, right) => (left < right ? -1 : left > right ? 1 : 0);

/**
 * The rows of the table under heading of a specification, keyed by the name in one code span of the first cell, with the other
 * cells. A document without the heading or with another header, a first cell that is not one code span, a name of two rows and a
 * table without a row are errors that name the file.
 */
export function specTable(markdown, file, heading, header) {
  const lines = markdown.split("\n");
  const title = heading.replace(/^#+ /, "");
  const at = lines.indexOf(heading);
  if (at < 0) throw new Error(`${file} has no section ${title}`);
  const start = lines.findIndex((line, index) => index > at && line.startsWith("|"));
  if (start < 0 || lines[start] !== header) throw new Error(`${file}: the table of ${title} does not have the header ${header}`);
  const rows = new Map();
  for (const line of lines.slice(start + 2)) {
    if (!line.startsWith("|")) break;
    const cells = tableCells(line);
    const name = /^`([^`]+)`$/.exec(cells[0] ?? "")?.[1];
    if (!name) throw new Error(`${file}: the row ${line} of ${title} names no entry in one code span`);
    if (rows.has(name)) throw new Error(`${file}: the table of ${title} names ${name} twice`);
    rows.set(name, cells.slice(1));
  }
  if (rows.size === 0) throw new Error(`${file}: the table of ${title} has no row`);
  return rows;
}

// The document of the window event names table, which states each event that a host sends to a window and that a workbench reads.
export const EVENTS_SPEC = "docs/spec/hosts.md";

/**
 * The window events of the table, keyed `<kind> <name>`: the kind host (a host event that a window receives) or sidecar (the member
 * event of a sidecar-message body), and whether every workbench reads it (reads) or a workbench may leave it (may read).
 */
export function specWindowEvents(markdown, file = EVENTS_SPEC) {
  const events = new Map();
  for (const [name, [kind, workbench]] of specTable(markdown, file, "### Window event names", "| Event | Kind | Workbench | Stated in |")) {
    if (!["host", "sidecar"].includes(kind)) throw new Error(`${file}: the window event ${name} has the kind ${kind}, not host or sidecar`);
    if (!["reads", "may read"].includes(workbench)) throw new Error(`${file}: the window event ${name} has the workbench cell ${workbench}, not reads or may read`);
    events.set(`${kind} ${name}`, { required: workbench === "reads" });
  }
  return events;
}

// The document of the workbench requests table, which states each endpoint method that the host asks the workbench to answer.
export const REQUESTS_SPEC = "docs/spec/exposure.md";

/** The methods of the workbench requests table. */
export function specWorkbenchRequests(markdown, file = REQUESTS_SPEC) {
  return new Set(specTable(markdown, file, "### Workbench requests", "| Method | Stated in |").keys());
}

/** The endpoint methods of the method tables of the specifications: the first code span of a row, a dotted lowercase name. */
export function endpointMethods(...markdowns) {
  return new Set(markdowns.flatMap((markdown) => markdown.split("\n").map((line) => /^\| `([a-z]+(?:\.[a-z]+)+)` \|/.exec(line)?.[1]).filter(Boolean)));
}

// The document of the plugin.json table.
export const MANIFEST_SPEC = "docs/spec/plugins.md";

/** The members of the plugin.json table: the field of each row and the first segment of each dotted field. */
export function specManifestMembers(markdown, file = MANIFEST_SPEC) {
  const fields = [...specTable(markdown, file, "## plugin.json", "| Field | Required | Meaning |").keys()];
  return new Set([...fields, ...fields.map((field) => field.split(".")[0])].sort(compare));
}

// The packages of this repository that draw for plugins and are no workbench: the plugin kit, whose drawing is judged as a workbench's.
export const DRAWING_KITS = Object.freeze(["packages/plugin-api"]);

// The file of the drawing sites of each workbench outside a generated block, which --write-drawing writes from the facts.
export const DRAWING_SITES = "docs/spec/drawing-sites.json";

/** Judges the routes of the view-call router of each workbench against the view call names table (rule 5, View calls:). */
export function auditViewCalls(facts, calls, exemptions, plans = new Map()) {
  return auditWorkbenchViewCalls(facts.map(({ workbench, router, facts: own }) => ({
    workbench, file: router, routes: new Set(own.viewCalls.routed), block: new Set(plans.get(router)?.routed ?? own.viewCalls.routed),
  })), calls, exemptions);
}

/**
 * Judges the window events of each workbench (rule 5, Events:): an event that a workbench reads and the table lacks fails as a fact
 * that the contract does not state (rule 1), and a row that every workbench reads and a workbench does not read is a gap.
 */
export function auditEvents(facts, events, exemptions) {
  const failures = [];
  for (const { workbench, facts: own } of facts) {
    const read = new Set([...own.events.host.map((name) => `host ${name}`), ...own.events.sidecar.map((name) => `sidecar ${name}`)]);
    for (const key of [...read].sort(compare)) {
      if (!events.has(key)) failures.push(`${EVENTS_SPEC}: ${workbench} reads the ${key.replace(" ", " event ")}, which the window event names table does not state`);
    }
    const gaps = new Map([...events].filter(([key, { required }]) => required && !read.has(key)).map(([key]) => [key, EVENTS_SPEC]));
    failures.push(...auditExemptions({ workbench, key: "events", what: "the window event", gaps, exemptions }));
  }
  return failures;
}

/**
 * Judges the workbench requests of each workbench (rule 5, Requests:): an endpoint method that a workbench answers and the table lacks
 * fails, and a row that a workbench does not answer is a gap.
 */
export function auditRequests(facts, requests, methods, exemptions) {
  const failures = [];
  for (const { workbench, facts: own } of facts) {
    const answered = new Set(own.requests);
    for (const method of [...answered].sort(compare)) {
      if (methods.has(method) && !requests.has(method)) failures.push(`${REQUESTS_SPEC}: ${workbench} answers the request ${method}, which the workbench requests table does not state`);
    }
    const gaps = new Map([...requests].filter((method) => !answered.has(method)).map((method) => [method, REQUESTS_SPEC]));
    failures.push(...auditExemptions({ workbench, key: "requests", what: "the workbench request", gaps, exemptions }));
  }
  return failures;
}

/**
 * Judges the plugin.json members that each workbench reads: a member that the plugin.json table lacks fails (rule 1). A dotted member,
 * such as exposes.commands, is compared whole, so a read of exposes.command fails beside the stated exposes.commands.
 */
export function auditMembers(facts, members) {
  return facts.flatMap(({ workbench, facts: own }) => own.members.filter((member) => !members.has(member))
    .map((member) => `${MANIFEST_SPEC}: ${workbench} reads the plugin.json member ${member}, which the plugin.json table does not state`));
}

/** Judges the listeners of the component files (rule 5, Listeners:): each function with a listener outside a binder element is a gap. */
export function auditListeners(facts, exemptions) {
  return facts.flatMap(({ workbench, facts: own }) => auditExemptions({
    workbench, key: "listeners", what: "the listener of", gaps: new Map(own.listeners.map((id) => [id, workbench])), exemptions,
    lacks: (id) => `has a listener outside a binder element in ${id}`,
  }));
}

// The folder of the shared case files, which the facts name a case file relative to.
const CASES = "docs/spec/cases/";

/**
 * Judges the case reads (rule 5, Case reads:): a case file of docs/spec/cases that a test of a workbench names while that test declares
 * no row of the workbench cases table (// contract: <id>) whose Files cell names the file is a gap of the workbench, keyed by the case
 * file. rows maps each row to the case files of its Files cell.
 */
export function auditCaseReads(facts, rows, exemptions) {
  return facts.flatMap(({ workbench, facts: own }) => {
    const gaps = new Map();
    for (const { test, file, contracts } of own.caseReads) {
      if (!contracts.some((id) => (rows.get(id) ?? []).includes(`${CASES}${file}`)) && !gaps.has(file)) gaps.set(file, test);
    }
    return auditExemptions({ workbench, key: "caseReads", what: "the case file", gaps, exemptions,
      lacks: (id) => `reads the case file ${id} in a test that declares no row of the workbench cases table that names it in Files` });
  });
}

// The folders of the host and sok packages, whose tests replay the case files of the contract cases table.
const CONTRACT_TEST_FOLDERS = ["packages/host", "packages/sok"];
// The folders of build output and installed packages, which hold no source of a test.
const SKIPPED_FOLDERS = new Set(["target", "node_modules", "dist", "build", "frontend", ".git"]);

/** Whether the file at path is a test: a Go _test.go, a Rust _test.rs or a file of a tests folder, a JavaScript .test.mjs or .test.js. */
const isContractTest = (path) => /(_test\.go|_test\.rs|\.test\.m?js)$/.test(path) || /\/tests\/[^/]+\.rs$/.test(path);

/**
 * The case reads of the host and sok tests at root, each {test, file, contracts}: a test file of packages/host or packages/sok, a
 * case file directly in docs/spec/cases whose name a string of the test names, and the ids of each comment // contract: <id>, ... of
 * the file, sorted by test and file. A string is a text between double quotes on one line, read by its last path part.
 */
export function contractCaseReads(root) {
  const cases = new Set(caseFiles(root));
  const tests = [];
  const walk = (dir) => {
    if (!existsSync(join(root, dir))) return;
    for (const entry of readdirSync(join(root, dir), { withFileTypes: true })) {
      const path = `${dir}/${entry.name}`;
      if (entry.isDirectory()) {
        if (!SKIPPED_FOLDERS.has(entry.name)) walk(path);
      } else if (isContractTest(path)) {
        tests.push(path);
      }
    }
  };
  for (const dir of CONTRACT_TEST_FOLDERS) walk(dir);
  const reads = [];
  for (const test of tests.sort(compare)) {
    const text = readFileSync(join(root, test), "utf8");
    const files = [...new Set([...text.matchAll(/"([^"\n]*)"/g)].map((match) => basename(match[1])).filter((name) => cases.has(name)))].sort(compare);
    const contracts = [...text.matchAll(/\/\/ contract: ([^\n]+)/g)].flatMap((match) => match[1].split(",").map((id) => id.trim()).filter(Boolean));
    for (const file of files) reads.push({ test, file, contracts: [...new Set(contracts)].sort(compare) });
  }
  return reads;
}

/**
 * Judges the case reads of the host and sok tests: a test that names a case file and declares no row of the contract cases table whose
 * Files cell names it fails, as a test of a workbench does against the workbench cases table (auditCaseReads). rows maps each row of the
 * contract cases table to the case files of its Files cell.
 */
export function auditContractCaseReads(reads, rows) {
  return reads.filter(({ file, contracts }) => !contracts.some((id) => (rows.get(id) ?? []).includes(`${CASES}${file}`)))
    .map(({ test, file }) => `${test}: reads the case file ${file} in a test that declares no row of the contract cases table that names it in Files`);
}

/** The rows of the workbench cases table of the host contract, each with the case files of its Files cell. */
export function workbenchCaseFiles(markdown) {
  const text = `\n${markdown}`;
  const start = text.indexOf("\n## Workbench cases\n");
  if (start < 0) throw new Error("docs/spec/host-contract.md has no section Workbench cases");
  const next = text.indexOf("\n## ", start + 1);
  const rows = new Map();
  for (const line of text.slice(start, next < 0 ? undefined : next).split("\n")) {
    if (!line.startsWith("| `")) continue;
    const [first, files] = tableCells(line);
    const name = /^`([^`]+)`$/.exec(first)?.[1];
    if (name) rows.set(name, [...(files ?? "").matchAll(/`([^`]+)`/g)].map((match) => match[1]));
  }
  return rows;
}

/**
 * The rows of the contract cases table of the host contract, each with the case files of its Files cell, the fourth cell after Case,
 * Behavior and Scope: the case files that the host and sok tests of the row replay.
 */
export function contractCaseFiles(markdown) {
  const text = `\n${markdown}`;
  const start = text.indexOf("\n## Contract cases\n");
  if (start < 0) throw new Error("docs/spec/host-contract.md has no section Contract cases");
  const next = text.indexOf("\n## ", start + 1);
  const rows = new Map();
  for (const line of text.slice(start, next < 0 ? undefined : next).split("\n")) {
    if (!line.startsWith("| `")) continue;
    const cells = tableCells(line);
    const name = /^`([^`]+)`$/.exec(cells[0])?.[1];
    if (name) rows.set(name, [...(cells[3] ?? "").matchAll(/`([^`]+)`/g)].map((match) => match[1]));
  }
  return rows;
}

/**
 * The case files directly in docs/spec/cases that no Files cell of the contract cases, the workbench cases or the runtime cases table
 * names, sorted: the files whose behavior is not yet a row, which --report lists as `unnamed <file>`.
 */
export function unnamedCaseFiles(root, markdown) {
  const named = new Set([...contractCaseFiles(markdown).values(), ...workbenchCaseFiles(markdown).values(), ...runtimeCaseRows(markdown).values()].flat());
  return readdirSync(join(root, CASES)).filter((name) => name.endsWith(".json")).map((name) => `${CASES}${name}`)
    .filter((file) => !named.has(file)).sort(compare);
}

/** A case file that a Files cell of the table of kind (workbench or contract) names and that does not exist fails. */
export function auditCaseFiles(root, rows, kind = "workbench") {
  return [...rows].flatMap(([row, files]) => files.filter((file) => !existsSync(join(root, file)))
    .map((file) => `docs/spec/host-contract.md: the ${kind} case ${row} names the case file ${file}, which does not exist`));
}

/** Judges rule 2 (Mentions:): each file of a workbench that names another workbench is a gap of the workbench, keyed `<file> <other>`. */
export function auditMentions(mentions, workbenches, exemptions) {
  return workbenches.flatMap(({ name }) => auditExemptions({
    workbench: name, key: "mentions", what: "the mention", exemptions, lacks: (id) => `names another workbench in ${id}`,
    gaps: new Map(mentions.filter(({ workbench }) => workbench === name).map(({ id }) => [id, id.split(" ")[0]])),
  }));
}

/**
 * The drawing facts of a plugin repository or another folder of pages at root, named by its folder: its JavaScript, CSS and HTML
 * sources outside node_modules and the test folders, read as the sources of a JavaScript workbench.
 */
export function rootFacts(root, name = basename(root)) {
  const row = { name, packages: [""], language: "JavaScript" };
  const sources = workbenchSources(root, row, null);
  return { workbench: row.name, router: null, facts: workbenchFacts(row, sources, rawFacts("JavaScript", sources), []) };
}

/** The drawing sites of each workbench outside a generated block, and the share inside, per workbench and in total. */
export function drawingSummary(facts) {
  const sites = {};
  const shares = [];
  let inside = 0;
  let all = 0;
  for (const { workbench, facts: own } of facts) {
    sites[workbench] = own.drawing.filter(({ generated }) => generated === null).map(({ id }) => id);
    const generated = own.drawing.length - sites[workbench].length;
    shares.push({ workbench, generated, all: own.drawing.length });
    inside += generated;
    all += own.drawing.length;
  }
  const percent = (part, whole) => (whole === 0 ? "0.0" : ((part * 100) / whole).toFixed(1));
  const lines = shares.map(({ workbench, generated, all: count }) => `${workbench}\t${generated}/${count}\t${percent(generated, count)}%`);
  lines.push(`total\t${inside}/${all}\t${percent(inside, all)}%`);
  return { sites, lines };
}

/** Judges the drawing sites against docs/spec/drawing-sites.json (both directions), for the workbenches that the run read. */
export function auditDrawing(sites, stored) {
  const failures = [];
  for (const [workbench, ids] of Object.entries(sites)) {
    const listed = new Set(stored[workbench] ?? []);
    const found = new Set(ids);
    for (const id of ids) if (!listed.has(id)) failures.push(`${DRAWING_SITES}: ${workbench} draws ${id} outside a generated block, and the file does not list it`);
    for (const id of listed) if (!found.has(id)) failures.push(`${DRAWING_SITES}: ${workbench} lists ${id}, which is no drawing site outside a generated block`);
  }
  return failures;
}

/** The rows of the gap report: each gap as `<list>\t<workbench>\t<id>`, sorted, without repeats. */
export function gapReport(gaps) {
  return [...new Set(gaps.map(({ list, workbench, id }) => `${list}\t${workbench}\t${id}`))].sort(compare);
}

/** The facts of each workbench of the repository whose language is in languages, with the file of its view-call router. */
export function repositoryFacts(root, languages, run) {
  const cases = caseFiles(root);
  return repositoryWorkbenches(root).filter(({ language }) => languages.includes(language)).map((row) => {
    const routers = [...new Set(row.packages.map((dir) => (row.language === "JavaScript" ? repositoryViewRouter(root, dir, row.language) : nativeRouter(root, dir, row.language))).filter(Boolean))];
    if (routers.length !== 1) throw new Error(`the workbench ${row.name} has ${routers.length} view-call routers in ${row.packages.join(", ")}, not one`);
    const sources = workbenchSources(root, row, routers[0]);
    return { workbench: row.name, router: routers[0], facts: workbenchFacts(row, sources, rawFacts(row.language, sources, run), cases) };
  });
}

/** The rows of the workbench cases table of the host contract. */
export function workbenchCaseRows(markdown) {
  const text = `\n${markdown}`;
  const start = text.indexOf("\n## Workbench cases\n");
  if (start < 0) throw new Error("docs/spec/host-contract.md has no section Workbench cases");
  const next = text.indexOf("\n## ", start + 1);
  return new Set([...text.slice(start, next < 0 ? undefined : next).matchAll(/^\| `([^`]+)` \|/gm)].map((match) => match[1]));
}

/** Judges every kind of the parity facts of the repository. Returns the failures and the drawing summary. */
export function parityFailures(root, facts, extra = []) {
  const read = (path) => readFileSync(join(root, path), "utf8");
  const exemptions = repositoryExemptions(root, repositoryWorkbenches(root));
  const failures = [
    ...auditViewCalls(facts, specViewCalls(read(VIEW_CALLS_SPEC)), exemptions, new Map(routerOutputs(root).map(({ file, plan }) => [file, plan]))),
    ...auditEvents(facts, specWindowEvents(read(EVENTS_SPEC)), exemptions),
    ...auditRequests(facts, specWorkbenchRequests(read(REQUESTS_SPEC)), endpointMethods(read("docs/spec/endpoint.md"), read(REQUESTS_SPEC)), exemptions),
    ...auditMembers(facts, specManifestMembers(read(MANIFEST_SPEC))),
    ...auditListeners(facts, exemptions),
    ...auditCaseReads(facts, workbenchCaseFiles(read("docs/spec/host-contract.md")), exemptions),
    ...auditCaseFiles(root, workbenchCaseFiles(read("docs/spec/host-contract.md"))),
    ...auditCaseFiles(root, contractCaseFiles(read("docs/spec/host-contract.md")), "contract"),
    ...auditContractCaseReads(contractCaseReads(root), contractCaseFiles(read("docs/spec/host-contract.md"))),
    ...auditMentions(workbenchMentions(root, repositoryWorkbenches(root)), repositoryWorkbenches(root), exemptions),
  ];
  const drawing = drawingSummary([...facts, ...extra]);
  const stored = existsSync(join(root, DRAWING_SITES)) ? JSON.parse(read(DRAWING_SITES)) : {};
  failures.push(...auditDrawing(drawing.sites, stored));
  return { failures, drawing };
}

/** The text of the drawing sites file for sites, keeping the workbenches that the run did not read from stored. */
export function drawingSitesText(sites, stored = {}) {
  const merged = { ...stored, ...sites };
  return `${JSON.stringify(Object.fromEntries(Object.keys(merged).sort(compare).map((name) => [name, [...merged[name]].sort(compare)])), null, 2)}\n`;
}

if (process.argv[1]?.endsWith("check-parity.mjs")) {
  const args = process.argv.slice(2);
  const option = (name) => (args.includes(name) ? args[args.indexOf(name) + 1] : undefined);
  const languages = (option("--languages") ?? "JavaScript,Go,Rust").split(",");
  const out = option("--out");
  let summary;
  let facts;
  let failures = [];
  const gaps = await collectGaps(async () => {
    facts = repositoryFacts(ROOT, languages);
    // The plugin kit is core's own drawing and joins the gate; a plugin repository may bring pages with their own CSS, so
    // --roots only reports its drawing.
    const extra = DRAWING_KITS.map((dir) => rootFacts(join(ROOT, dir), dir));
    const roots = (option("--roots") ?? "").split(",").filter(Boolean).map((root) => rootFacts(root));
    if (args.includes("--write-drawing")) {
      const stored = existsSync(join(ROOT, DRAWING_SITES)) ? JSON.parse(readFileSync(join(ROOT, DRAWING_SITES), "utf8")) : {};
      writeFileSync(join(ROOT, DRAWING_SITES), drawingSitesText(drawingSummary([...facts, ...extra]).sites, stored));
    }
    const judged = parityFailures(ROOT, facts, extra);
    facts.push(...extra, ...roots);
    summary = roots.length === 0 ? judged.drawing : drawingSummary(facts);
    failures.push(...judged.failures);
    if (languages.length === 3) {
      // The kinds that the other checks judge join the report: the host calls, the declared names and the workbench cases.
      failures.push(...await hostParityFailures());
      failures.push(...(await import("./check-exposure.mjs")).repositoryWorkbenchExposure());
      failures.push(...(await import("./check-tests.mjs")).repositoryWorkbenchCases());
    }
  });
  const report = gapReport(gaps);
  const reportText = `${["list\tworkbench\tid", ...report].join("\n")}\n`;
  const drawingText = `${["workbench\tgenerated/all\tshare", ...summary.lines].join("\n")}\n`;
  const unnamed = unnamedCaseFiles(ROOT, readFileSync(join(ROOT, "docs/spec/host-contract.md"), "utf8"));
  const unnamedText = `${["unnamed case file", ...unnamed].join("\n")}\n`;
  if (out) {
    mkdirSync(join(out, "facts"), { recursive: true });
    for (const { workbench, facts: own } of facts) writeFileSync(join(out, "facts", `${workbench.replaceAll("/", "-")}.json`), factsText(own));
    writeFileSync(join(out, "gaps.tsv"), reportText);
    writeFileSync(join(out, "drawing.tsv"), drawingText);
    writeFileSync(join(out, "unnamed-cases.tsv"), unnamedText);
  }
  if (args.includes("--report")) process.stdout.write(`${reportText}\n${drawingText}\n${unnamedText}`);
  failures = [...new Set(failures)];
  for (const failure of failures) console.error(`FAIL: ${failure}`);
  if (failures.length > 0) {
    console.error(`parity: ${failures.length} failure(s)`);
    process.exit(1);
  }
  console.error(`Parity passed for ${facts.map(({ workbench }) => workbench).join(", ")}: every gap of every kind is listed by an open item, and every fact is stated by the specification`);
}
