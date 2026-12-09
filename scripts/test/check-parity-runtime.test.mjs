// The judgements of the runtime parity runner (docs/spec/host-parity.md#parity-facts, item 4) on case files and recorded answers; the
// conversation with a running application goes through the sok of a stack and is not run here.
import assert from "node:assert/strict";
import test from "node:test";
import { caseSteps, declaredCommands, matches, resolveNames, runtimeCaseRows, runtimeFindings, shapeOf, staticFindings, stepFailure }
  from "../check-parity-runtime.mjs";

const FILE = "docs/spec/cases/runtime/probe.json";

test("a case is its steps in order, and a case with command and params is the one step run", () => {
  const cases = caseSteps(FILE, { cases: [
    { name: "single", command: "core.a", params: { x: 1 }, error: "invalid params for core.a" },
    { name: "steps", steps: [{ fixture: {} }, { run: "core.card.add-tab", params: { card: "main", plugin: "p" }, as: "added" },
      { get: "core.grid", value: { cards: [] } }, { view: "tab.footer", params: { text: "x" }, error: "too long" },
      { until: "core.toasts", value: [] }] },
  ] });
  assert.deepEqual(cases.map(({ name }) => name), ["single", "steps"]);
  assert.deepEqual(cases[0].steps, [{ kind: "run", name: "core.a", params: { x: 1 }, surface: null, as: null, error: "invalid params for core.a", code: null, expect: undefined }]);
  assert.deepEqual(cases[1].steps.map(({ kind, name }) => `${kind} ${name}`), ["fixture null", "run core.card.add-tab", "get core.grid", "view tab.footer", "until core.toasts"]);
  assert.deepEqual(cases[1].steps[2].expect, { cards: [] });
  assert.throws(() => caseSteps(FILE, { cases: [{ name: "two kinds", steps: [{ run: "core.a", get: "core.b" }] }] }), /step 1 of two kinds has 2 kinds, not one/);
  assert.throws(() => caseSteps(FILE, { cases: [{ name: "late", steps: [{ run: "core.a", params: { tab: "$added.tab" } }] }] }),
    /step 1 of late names the answer added, which no step before it names/);
});

test("an expected value matches an answer by its members, items and values, with $absent, $any and $some", () => {
  assert.ok(matches({ a: 1, b: "$absent" }, { a: 1, c: 2 }));
  assert.ok(!matches({ a: 1, b: "$absent" }, { a: 1, b: null }));
  assert.ok(matches({ b: "$any" }, { b: null }));
  assert.ok(!matches({ b: "$any" }, {}));
  assert.ok(matches([{ id: 1 }], [{ id: 1, more: true }]));
  assert.ok(!matches([{ id: 1 }], [{ id: 1 }, { id: 2 }]));
  assert.ok(!matches({ a: 1 }, [1]));
  assert.ok(matches(["$some", { id: 2 }], [{ id: 1 }, { id: 2, more: true }]));
  assert.ok(!matches(["$some", { id: 3 }], [{ id: 1 }, { id: 2 }]));
  assert.ok(matches(null, null) && !matches(null, 0));
});

test("a text $<name>.<path> stands for the value at that path of a named answer", () => {
  const names = new Map([["added", { tab: "t1", deep: { list: ["a", "b"] } }]]);
  assert.deepEqual(resolveNames({ tab: "$added.tab", item: "$added.deep.list.1", plain: "$5", whole: "$added" }, names),
    { tab: "t1", item: "b", plain: "$5", whole: { tab: "t1", deep: { list: ["a", "b"] } } });
});

test("a step fails when its answer is not the refusal, the success or the value that it states", () => {
  const run = { kind: "run", name: "core.a", error: null, code: null, expect: undefined };
  assert.equal(stepFailure(run, { result: null }), null);
  assert.equal(stepFailure(run, { error: { code: -32602, message: "no" } }), "states a result, answered error -32602 no");
  const refused = { ...run, error: "no", code: -32602 };
  assert.equal(stepFailure(refused, { error: { code: -32602, message: "no" } }), null);
  assert.equal(stepFailure(refused, { error: { code: -32000, message: "no" } }), "states error -32602 no, answered error -32000 no");
  assert.equal(stepFailure({ ...run, expect: { a: 1 } }, { result: { a: 2 } }), "states result {\"a\":1}, answered result {\"a\":2}");
  const view = { kind: "view", name: "tab.footer", error: "too long", code: null, expect: undefined };
  assert.equal(stepFailure(view, { result: { answer: null, refused: "too long" } }), null);
  assert.equal(stepFailure(view, { result: { answer: null, refused: null } }), "states error too long, answered result null");
  const routes = { kind: "view", name: "tab.title", routes: true, error: null, code: null, expect: undefined };
  assert.equal(stepFailure(routes, { result: { answer: null, refused: "tab.title takes a text" } }), null);
  assert.equal(stepFailure(routes, { result: { answer: null, refused: "view call tab.title is not routed" } }),
    "states routed, answered error view call tab.title is not routed");
});

test("the contract generator writes one routing case per row of the view call names table and the unrouted case", async () => {
  const { viewCallCasesText } = await import("../generate-contract.mjs");
  const markdown = "### View call names\n\n| View call | Stated in |\n| --- | --- |\n| `tab.title` | x |\n| `page.done` | x |\n\n";
  const cases = caseSteps("generated.json", JSON.parse(viewCallCasesText(markdown)));
  assert.deepEqual(cases.map(({ name }) => name), ["view-call.routes.page.done", "view-call.routes.tab.title", "view-call.unrouted.refused-with-one-text"]);
  assert.deepEqual(cases[1].steps[1], { kind: "view", name: "tab.title", params: null, surface: null, as: null, error: null, code: null, expect: undefined, routes: true });
  assert.equal(cases[2].steps[1].error, "view call probe.unrouted is not routed");
});

test("the runtime cases table names each case with the case files of its Files cell", () => {
  const markdown = "## Runtime cases\n\nText.\n\n| Case | Files | Behavior |\n| --- | --- | --- |\n"
    + "| `a` | `docs/spec/cases/runtime/probe.json` | x |\n| `b` | `docs/spec/cases/runtime/probe.json`, `docs/spec/cases/other.json` | y |\n\n## Next\n";
  assert.deepEqual([...runtimeCaseRows(markdown)], [["a", [FILE]], ["b", [FILE, "docs/spec/cases/other.json"]]]);
});

test("the static findings join the cases with the rows and the declared commands with the steps", () => {
  const files = [{ file: FILE, cases: caseSteps(FILE, { cases: [{ name: "a", steps: [{ run: "core.one", params: {} }] }, { name: "lost", command: "core.two", params: {} }] }) }];
  files.push({ file: "g.json", cases: caseSteps("g.json", { cases: [{ name: "gen.one", steps: [{ run: "core.one", params: {} }] }] }) });
  const rows = new Map([["a", [FILE]], ["ghost", [FILE]], ["gen.*", ["g.json"]]]);
  const findings = staticFindings({ files, rows, commands: ["core.one", "core.two", "core.three", "core.four"], unrun: { "core.one": "x", "core.four": "y" } });
  assert.deepEqual(findings, [
    `case\t${FILE} lost\tis no row of the runtime cases table that names its file`,
    `row\tghost\tnames no case of ${FILE}`,
    "unrun\tcore.one\tis run by a step and listed in docs/spec/cases/runtime/unrun.json",
    "unrun\tcore.three\tis run by no step and not listed in docs/spec/cases/runtime/unrun.json",
  ]);
});

test("the runtime findings are the gaps of each labelled workbench, judged against the open items that list them", () => {
  const cases = caseSteps(FILE, { cases: [{ name: "read", steps: [{ run: "secret.get", params: {}, result: { found: true } }] }] });
  const declared = declaredCommands({ commands: [{ name: "secret.get", result: { type: "object", required: ["found", "value"] } }] });
  const apps = [
    { label: "one", declared, records: [{ case: "read", steps: [{ kind: "run", name: "secret.get", reply: { result: { found: true, value: "v" } } }] }] },
    { label: "two", declared, records: [{ case: "read", steps: [{ kind: "run", name: "secret.get", reply: { result: { found: false } } }] }] },
  ];
  const exemptions = [{ file: "docs/features.md", item: "F1", open: true, workbench: "two", lists: { runtime: ["schema secret.get"] } }];
  const { gaps, failures } = runtimeFindings(apps, cases, exemptions);
  assert.deepEqual(gaps, ["two\tread\tstep 1 run secret.get: states result {\"found\":true}, answered result {\"found\":false}", "two\tschema secret.get\tread"]);
  assert.deepEqual(failures, [`${FILE}: two answers the runtime case read otherwise than it states, and no open item of two lists it under Runtime:`]);
});

test("the shape of a value names its types, sorts the members of an object and joins the item shapes of an array", () => {
  assert.deepEqual(shapeOf({ value: "x", found: true, items: [1, 2, { b: null }] }), { found: "boolean", items: ["number", { b: "null" }], value: "string" });
});
