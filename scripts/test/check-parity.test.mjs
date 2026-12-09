// Verifies the parity check (docs/spec/host-parity.md#parity-facts): the JavaScript reader of the parity facts, the assembly of the
// facts of a workbench, each kind against its table, the gap report and its determinism.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { cssRules, javascriptRawFacts } from "../parity/facts-js.mjs";
import { generatedBlocks, workbenchFacts, workbenchMentions } from "../parity/facts.mjs";
import {
  auditCaseFiles, auditCaseReads, auditContractCaseReads, contractCaseFiles, contractCaseReads, unnamedCaseFiles, workbenchCaseFiles, auditDrawing, auditEvents, auditListeners, auditMembers, auditMentions, auditRequests, drawingSitesText, drawingSummary,
  endpointMethods, gapReport, specManifestMembers, specWindowEvents, specWorkbenchRequests,
} from "../check-parity.mjs";
import { collectGaps, workbenchExemptions } from "../workbench-exemptions.mjs";

const ROOT = fileURLToPath(new URL("../../", import.meta.url));
const ROWS = [
  { name: "web", packages: ["packages/web"], language: "JavaScript", applications: ["web"] },
  { name: "bench", packages: ["packages/bench"], language: "Rust", applications: ["bench"] },
];
const listed = (text) => workbenchExemptions([{ file: "docs/features.md", text }], ROWS);
const raw = (text, options = {}) => javascriptRawFacts({ file: "a.js", text, ...options });
const factsOf = (sources) => workbenchFacts({ packages: ["packages/web"] }, sources, sources.map((source) => javascriptRawFacts(source)), ["a.json", "b.json"]);

test("the syntax tree of a JavaScript source gives its events, requests and manifest members, also through a constant or a loop", () => {
  const facts = raw([
    "const EVENT = \"theme\";",
    "const NAMES = [\"window-active\", \"setup-changed\"];",
    "host.on(\"view-call\", f); listen(\"log-policy\", g); host.on(EVENT, h);",
    "for (const name of NAMES) host.on(name, f);",
    "for (const name of [\"a-b\", \"c-d\"]) bridge.on(name, f);",
    "on(\"not-a-member\", f); host.on(variable, f);",
    "if (body?.event === \"program.state\") {} if (\"activity\" !== message.event) {}",
    "registry.method(\"surface.window\", f); this.registry.method(\"diagnostics.fixture\", f);",
    "if (method === \"exposure.list\") {} if (request?.method === \"status.get\") {} if (method === \"plain\") {}",
    "manifest.surface; manifest?.tabOverlays; manifest[\"exposes\"]; other.manifest.id;",
  ].join("\n"));
  assert.deepEqual(facts.hostEvents.sort(), ["a-b", "c-d", "log-policy", "setup-changed", "theme", "view-call", "window-active"]);
  assert.deepEqual(facts.sidecarEvents.sort(), ["activity", "program.state"]);
  assert.deepEqual(facts.requests.sort(), ["diagnostics.fixture", "exposure.list", "status.get", "surface.window"]);
  assert.deepEqual(facts.members.sort(), ["exposes", "surface", "tabOverlays"]);
  assert.equal(raw("function (").error !== undefined, true, "a source that acorn refuses gives its error");
});

test("the drawing sites of JavaScript, CSS and HTML are each call, rule, custom property and style, with the function that holds it", () => {
  const facts = raw([
    "function element(tag) { return document.createElement(tag); }",
    "function card() { const node = element(\"div\"); node.style.width = \"1px\"; node.style.setProperty(\"--x\", 1); node.setAttribute(\"style\", \"a\"); return node; }",
    "const sheet = () => `.a { color: red; } .b { --tone: blue; }`;",
  ].join("\n"));
  assert.deepEqual(facts.drawing.map(({ where, call }) => `${where} ${call}`), [
    "card element", "card style-assignment", "card style.setProperty", "card style-attribute", "sheet .a css-in-js", "sheet .b css-in-js", "sheet .b --tone css-property-in-js",
  ]);
  assert.deepEqual(cssRules("/* a */\n:root {\n  --tone: red;\n}\n@media (x) {\n  .a, .b { color: red; }\n}\n"), [
    { selector: ":root", line: 2 }, { selector: ":root --tone", line: 3, property: true }, { selector: "@media (x) .a, .b", line: 6 },
  ]);
  const html = javascriptRawFacts({ file: "a.html", text: "<html><head><style>\n.a { color: red; }\n</style></head><body><p style=\"x\"></p></body></html>" });
  assert.deepEqual(html.drawing.map(({ where, call, line }) => `${where} ${call} ${line}`), ["<style> .a css 2", "<p> style-attribute 3"]);
});

test("a generated block holds the lines between its begin and its end", () => {
  const holds = generatedBlocks("a\n// generated:begin controlsLink by x\nb\n// generated:end controlsLink\nc\n");
  assert.deepEqual([1, 2, 3, 4, 5].map(holds), [null, null, "controlsLink", null, null]);
});

test("the facts of a workbench are sorted sets, number repeated sites, and name the case files that a test reads with its rows", () => {
  const facts = factsOf([
    { file: "packages/web/b.js", text: "host.on(\"z-z\", f); host.on(\"a-a\", f);\nfunction draw() { element(\"a\"); element(\"b\"); }\n", router: false, test: false },
    { file: "packages/web/answer.js", text: "function run(command) { switch (command) { case \"tab.title\": case \"page.done\": return 1; case \"runtime.x\": throw new Error(\"x\"); } }\n", router: true, test: false },
    { file: "packages/web/test/a.test.mjs", text: "// contract: row.one\nconst cases = load(\"../docs/spec/cases/a.json\");\nconst other = \"b\";\n", router: false, test: true },
  ]);
  assert.deepEqual(facts.events.host, ["a-a", "z-z"]);
  assert.deepEqual(facts.viewCalls, { routed: ["page.done", "tab.title"], refused: ["runtime.x"] });
  assert.deepEqual(facts.drawing.map(({ id }) => id), ["packages/web/b.js draw element", "packages/web/b.js draw element #2"]);
  assert.deepEqual(facts.caseReads, [{ test: "packages/web/test/a.test.mjs", file: "a.json", contracts: ["row.one"] }]);
  assert.deepEqual(Object.keys(facts.sources), ["packages/web/answer.js", "packages/web/b.js", "packages/web/test/a.test.mjs"]);
});

const EVENTS = "### Window event names\n\n| Event | Kind | Workbench | Stated in |\n| --- | --- | --- | --- |\n| `theme` | host | may read | x |\n| `view-call` | host | reads | x |\n| `activity` | sidecar | reads | x |\n\n";
const facts = (workbench, own) => ({ workbench, router: `packages/${workbench}/answer.js`, facts: {
  viewCalls: { routed: [], refused: [] }, events: { host: [], sidecar: [] }, requests: [], members: [], listeners: [], drawing: [], caseReads: [], ...own,
} });

test("the window events: an unstated event fails, and a row that every workbench reads is a gap until an open item lists it", () => {
  const events = specWindowEvents(EVENTS);
  assert.deepEqual([...events.keys()], ["host theme", "host view-call", "sidecar activity"]);
  assert.throws(() => specWindowEvents(EVENTS.replace("| sidecar |", "| body |")), /has the kind body/);
  assert.throws(() => specWindowEvents(EVENTS.replace("| reads | x |\n| `activity`", "| must | x |\n| `activity`")), /not reads or may read/);
  const read = [facts("web", { events: { host: ["view-call", "extra-event"], sidecar: ["activity"] } }), facts("bench", { events: { host: ["theme"], sidecar: [] } })];
  assert.deepEqual(auditEvents(read, events, []), [
    "docs/spec/hosts.md: web reads the host event extra-event, which the window event names table does not state",
    "docs/spec/hosts.md: bench is missing the window event host view-call, and no open item of bench lists it under Events:",
    "docs/spec/hosts.md: bench is missing the window event sidecar activity, and no open item of bench lists it under Events:",
  ]);
  const exemptions = listed("- [ ] F1 — `packages/bench` reads the events. Events: `host view-call`, `sidecar activity`.");
  assert.deepEqual(auditEvents(read.slice(1), events, exemptions), []);
});

test("the workbench requests: an unstated endpoint method fails, another name is no request, and a row not answered is a gap", () => {
  const requests = specWorkbenchRequests("### Workbench requests\n\n| Method | Stated in |\n| --- | --- |\n| `surface.window` | x |\n\n");
  const methods = endpointMethods("| `surface.window` | a |\n| `exposure.list` | b |\n");
  const read = [facts("web", { requests: ["surface.window", "exposure.list", "local.thing"] }), facts("bench", { requests: [] })];
  assert.deepEqual(auditRequests(read, requests, methods, []), [
    "docs/spec/exposure.md: web answers the request exposure.list, which the workbench requests table does not state",
    "docs/spec/exposure.md: bench is missing the workbench request surface.window, and no open item of bench lists it under Requests:",
  ]);
});

test("a plugin.json member that the table lacks fails, and a dotted field names itself and its first member", () => {
  const members = specManifestMembers("## plugin.json\n\n| Field | Required | Meaning |\n| --- | --- | --- |\n| `id` | yes | x |\n| `surface.unload` | no | x |\n\n");
  assert.deepEqual([...members], ["id", "surface", "surface.unload"]);
  assert.deepEqual(auditMembers([facts("web", { members: ["surface.unload", "surface.unloads"] })], members), [
    "docs/spec/plugins.md: web reads the plugin.json member surface.unloads, which the plugin.json table does not state",
  ]);
  assert.deepEqual(auditMembers([facts("web", { members: ["id", "surface", "settings"] })], members), [
    "docs/spec/plugins.md: web reads the plugin.json member settings, which the plugin.json table does not state",
  ]);
});

test("a listener outside a binder element, a case read without a row naming its file and a mention of another workbench are gaps of their lists", () => {
  assert.deepEqual(auditListeners([facts("bench", { listeners: ["components.rs Card::render"] })], []), [
    "bench: bench has a listener outside a binder element in components.rs Card::render, and no open item of bench lists it under Listeners:",
  ]);
  const reads = [facts("web", { caseReads: [{ test: "t.test.mjs", file: "a.json", contracts: [] }, { test: "u.test.mjs", file: "b.json", contracts: ["row.one"] },
    { test: "u.test.mjs", file: "c.json", contracts: ["row.one"] }] })];
  const rows = new Map([["row.one", ["docs/spec/cases/b.json"]]]);
  assert.deepEqual(auditCaseReads(reads, rows, []), [
    "t.test.mjs: web reads the case file a.json in a test that declares no row of the workbench cases table that names it in Files, and no open item of web lists it under Case reads:",
    "u.test.mjs: web reads the case file c.json in a test that declares no row of the workbench cases table that names it in Files, and no open item of web lists it under Case reads:",
  ]);
  assert.deepEqual(auditCaseReads(reads, rows, listed("- [ ] F1 — `packages/web`. Case reads: `a.json`, `c.json`.")), []);
  assert.deepEqual([...workbenchCaseFiles("## Workbench cases\n\n| Case | Files | Behavior |\n| --- | --- | --- |\n| `r` | `docs/spec/cases/b.json` | x |\n| `s` |  | y |\n\n## Next\n")],
    [["r", ["docs/spec/cases/b.json"]], ["s", []]]);
  const contract = "## Contract cases\n\n| Case | Behavior | Scope | Files |\n| --- | --- | --- | --- |\n| `c.one` | x | all | `docs/spec/cases/a.json` |\n| `c.two` | y | all |  |\n\n## Workbench cases\n\n| Case | Files | Behavior |\n| --- | --- | --- |\n| `r` | `docs/spec/cases/b.json` | x |\n\n## Runtime cases\n\n| Case | Files | Behavior |\n| --- | --- | --- |\n";
  assert.deepEqual([...contractCaseFiles(contract)], [["c.one", ["docs/spec/cases/a.json"]], ["c.two", []]]);
  const cases = mkdtempSync(join(tmpdir(), "parity-unnamed-"));
  try {
    mkdirSync(join(cases, "docs/spec/cases"), { recursive: true });
    for (const name of ["a.json", "b.json", "c.json"]) writeFileSync(join(cases, "docs/spec/cases", name), "{}\n");
    assert.deepEqual(unnamedCaseFiles(cases, contract), ["docs/spec/cases/c.json"]);
    assert.deepEqual(auditCaseFiles(cases, new Map([["c.one", ["docs/spec/cases/d.json"]]]), "contract"),
      ["docs/spec/host-contract.md: the contract case c.one names the case file docs/spec/cases/d.json, which does not exist"]);
  } finally {
    rmSync(cases, { recursive: true, force: true });
  }
  const tests = mkdtempSync(join(tmpdir(), "parity-contract-reads-"));
  try {
    const write = (path, text) => { mkdirSync(dirname(join(tests, path)), { recursive: true }); writeFileSync(join(tests, path), text); };
    for (const name of ["a.json", "b.json"]) write(`docs/spec/cases/${name}`, "{}\n");
    write("packages/host/go/tests/a_test.go", "// contract: c.one\nfunc TestA(t *testing.T) { os.ReadFile(filepath.Join(\"docs\", \"spec\", \"cases\", \"a.json\")) }\n");
    write("packages/host/rust/tests/b.rs", "// contract: c.one, c.two\nfn b() { read(\"/../../docs/spec/cases/b.json\"); read(\"other.json\"); }\n");
    write("packages/sok/rust/src/c_test.rs", "fn c() { read(\"../docs/spec/cases/a.json\"); }\n");
    write("packages/sok/go/src/d.go", "var file = \"a.json\"\n");
    write("packages/host/rust/target/debug/e_test.rs", "fn e() { read(\"a.json\"); }\n");
    const reads = contractCaseReads(tests);
    assert.deepEqual(reads, [
      { test: "packages/host/go/tests/a_test.go", file: "a.json", contracts: ["c.one"] },
      { test: "packages/host/rust/tests/b.rs", file: "b.json", contracts: ["c.one", "c.two"] },
      { test: "packages/sok/rust/src/c_test.rs", file: "a.json", contracts: [] },
    ]);
    assert.deepEqual(auditContractCaseReads(reads, contractCaseFiles(contract)), [
      "packages/host/rust/tests/b.rs: reads the case file b.json in a test that declares no row of the contract cases table that names it in Files",
      "packages/sok/rust/src/c_test.rs: reads the case file a.json in a test that declares no row of the contract cases table that names it in Files",
    ]);
  } finally {
    rmSync(tests, { recursive: true, force: true });
  }
  const root = mkdtempSync(join(tmpdir(), "parity-mentions-"));
  try {
    const write = (path, text) => { mkdirSync(dirname(join(root, path)), { recursive: true }); writeFileSync(join(root, path), text); };
    write("packages/web/a.js", "// as the bench workbench does\n");
    write("packages/web/b.js", "// packages/bench/src/a.rs\n");
    write("packages/bench/src/a.rs", "// the web of packages/web-other is no row\n");
    write("packages/bench/src/b.rs", "// see packages/web/a.js\n");
    const mentions = workbenchMentions(root, ROWS);
    assert.deepEqual(mentions.map(({ workbench, id }) => `${workbench} ${id}`), ["web packages/web/a.js bench", "web packages/web/b.js bench", "bench packages/bench/src/b.rs web"]);
    assert.deepEqual(auditMentions(mentions, ROWS, listed("- [ ] F1 — `packages/web` names no other workbench. Mentions: `packages/web/a.js bench`, `packages/web/b.js bench`.")), [
      "packages/bench/src/b.rs: bench names another workbench in packages/bench/src/b.rs web, and no open item of bench lists it under Mentions:",
    ]);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});

test("the drawing sites outside a generated block equal the stored file in both directions, with the share of generated sites", () => {
  const read = [facts("web", { drawing: [{ id: "a.css .a css", generated: null }, { id: "a.css .b css", generated: "controlsLink" }] })];
  const { sites, lines } = drawingSummary(read);
  assert.deepEqual(sites, { web: ["a.css .a css"] });
  assert.deepEqual(lines, ["web\t1/2\t50.0%", "total\t1/2\t50.0%"]);
  assert.deepEqual(auditDrawing(sites, { web: ["a.css .a css"] }), []);
  assert.deepEqual(auditDrawing(sites, { web: ["a.css .z css"] }), [
    "docs/spec/drawing-sites.json: web draws a.css .a css outside a generated block, and the file does not list it",
    "docs/spec/drawing-sites.json: web lists a.css .z css, which is no drawing site outside a generated block",
  ]);
  assert.equal(drawingSitesText({ web: ["b", "a"] }, { other: ["x"] }), "{\n  \"other\": [\n    \"x\"\n  ],\n  \"web\": [\n    \"a\",\n    \"b\"\n  ]\n}\n");
});

test("the gap report holds every gap that the audits of a run judge, sorted and once", async () => {
  const gaps = await collectGaps(() => {
    auditListeners([facts("bench", { listeners: ["b.rs B::f", "a.rs A::f"] })], []);
    auditListeners([facts("bench", { listeners: ["a.rs A::f"] })], []);
  });
  assert.deepEqual(gapReport(gaps), ["Listeners\tbench\ta.rs A::f", "Listeners\tbench\tb.rs B::f"]);
});

test("two reports of the JavaScript workbenches of one tree are byte-identical", { timeout: 120000 }, () => {
  const folder = mkdtempSync(join(tmpdir(), "parity-report-"));
  try {
    const run = (out) => {
      try {
        execFileSync(process.execPath, ["scripts/check-parity.mjs", "--languages", "JavaScript", "--out", join(folder, out)], { cwd: ROOT, stdio: "pipe" });
      } catch {
        // A failure of the check still writes its report, which is what this test compares.
      }
      return ["gaps.tsv", "drawing.tsv", "facts/page.json"].map((file) => readFileSync(join(folder, out, file), "utf8"));
    };
    assert.deepEqual(run("one"), run("two"));
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
});
