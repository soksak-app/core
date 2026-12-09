// The judgements of the runtime parity runner (docs/spec/host-parity.md#parity-facts, item 4) on case files and recorded answers; the
// conversation with a running application goes through the sok of a stack and is not run here.
import assert from "node:assert/strict";
import test from "node:test";
import { caseSteps, declaredCommands, inOrder, matches, resolveNames, runtimeCaseRows, runtimeFindings, shapeOf, staticFindings, stepFailure }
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

test("a log step reads its query and states an order, a restart names a sidecar and an occlude step a boolean", () => {
  const [entry] = caseSteps(FILE, { cases: [{ name: "kinds", steps: [
    { log: { event: "host.binding.call" }, order: [{ fields: { name: "set_theme" } }, { fields: { name: "sync_surfaces" } }] },
    { restart: "agentprobe" }, { occlude: true }] }] });
  assert.deepEqual(entry.steps.map(({ kind, name, params }) => [kind, name, params]),
    [["log", null, { event: "host.binding.call" }], ["restart", "agentprobe", {}], ["occlude", null, { minimized: true }]]);
  assert.deepEqual(entry.steps[0].expect, [{ fields: { name: "set_theme" } }, { fields: { name: "sync_surfaces" } }]);
  assert.throws(() => caseSteps(FILE, { cases: [{ name: "bare", steps: [{ log: {} }] }] }), /step 1 of bare is a log step without a query object and a non-empty order/);
  assert.throws(() => caseSteps(FILE, { cases: [{ name: "nameless", steps: [{ restart: "" }] }] }), /step 1 of nameless restarts no sidecar/);
  assert.throws(() => caseSteps(FILE, { cases: [{ name: "vague", steps: [{ occlude: "yes" }] }] }), /step 1 of vague occludes with no boolean/);
});

test("a log order holds when its rows appear in that order with other rows between them", () => {
  const rows = [{ event: "a" }, { event: "x" }, { event: "b", fields: { n: 1 } }];
  assert.ok(inOrder([{ event: "a" }, { event: "b" }], rows));
  assert.ok(!inOrder([{ event: "b" }, { event: "a" }], rows));
  assert.ok(!inOrder([{ event: "b", fields: { n: 2 } }], rows));
  const log = { kind: "log", name: null, error: null, code: null, expect: [{ event: "b" }, { event: "a" }] };
  assert.equal(stepFailure({ ...log, expect: [{ event: "a" }, { event: "b" }] }, { result: { rows } }), null);
  assert.equal(stepFailure(log, { result: { rows } }), 'states log order [{"event":"b"},{"event":"a"}], answered events ["a","x","b"]');
  assert.equal(stepFailure(log, { error: { code: -32602, message: "bad" } }), 'states log order [{"event":"b"},{"event":"a"}], answered error -32602 bad');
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
  assert.ok(matches({ args: "$text:\"watch\"" }, { args: '[{"operation":"watch"}]' }));
  assert.ok(!matches("$text:watch", "open") && !matches("$text:1", 1));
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
  // A refusal stated as "$text:<part>" is a refusal whose text holds the part, for a text that names an identifier of the run.
  const held = { ...run, error: "$text:declares no sendNow input" };
  assert.equal(stepFailure(held, { error: { code: null, message: "session s-1 declares no sendNow input" } }), null);
  assert.equal(stepFailure(held, { error: { code: null, message: "session s-1 is not open" } }),
    "states error $text:declares no sendNow input, answered error session s-1 is not open");
  assert.equal(stepFailure(held, { result: null }), "states error $text:declares no sendNow input, answered result null");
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

test("the contract generator writes the dispatch of each router by the naming rule, refusing a row without a handler as not routed", async () => {
  const { handlerName, routerBlockLines, routerPlan, specNotServedCalls, withRouterBlock } = await import("../generate-contract.mjs");
  assert.equal(handlerName("tab.state.read"), "TabStateRead");
  assert.equal(handlerName("runtime.clipboard.persistPNG"), "RuntimeClipboardPersistPNG");
  const markdown = "### View call names\n\n| View call | Stated in |\n| --- | --- |\n| `tab.title` | x |\n\nText.\n\n| Call not served | Stated in |\n| --- | --- |\n| `runtime.theme` | x |\n\n### Next\n";
  assert.deepEqual(specNotServedCalls(markdown), ["runtime.theme"]);
  assert.throws(() => specNotServedCalls("### View call names\n"), /has no table of the calls not served/);
  const calls = ["tab.title", "page.done"];
  const js = routerPlan("JavaScript", ["async function answerTabTitle(command, params, context) {}\n"], calls, ["runtime.theme"]);
  assert.deepEqual(js, { routed: ["tab.title"], unrouted: ["page.done"], notServed: ["runtime.theme"] });
  assert.deepEqual(routerBlockLines("JavaScript", js).slice(1, -1), [
    "  switch (command) {", "    case \"tab.title\":", "      return answerTabTitle(command, params, context);",
    "    case \"page.done\":", "      throw new Error(`view call ${command} is not routed`);",
    "    case \"runtime.theme\":", "      throw new Error(`view call ${command} is not served`);", "    default:", "      break;", "  }",
  ]);
  const go = routerPlan("Go", ["package src\n", "func (s *Shell) answerPageDone(c *viewCallContext) error {\n"], calls, ["runtime.theme"]);
  assert.deepEqual(routerBlockLines("Go", go).slice(1, -1), [
    "", "\tswitch call.Command {", "\tcase \"page.done\":", "\t\treturn s.answerPageDone(c)",
    "\tcase \"tab.title\":", "\t\treturn fmt.Errorf(\"view call %s is not routed\", call.Command)",
    "\tcase \"runtime.theme\":", "\t\treturn fmt.Errorf(\"view call %s is not served\", call.Command)", "\t}", "",
  ]);
  const rust = routerPlan("Rust", ["pub enum Route {\n    Command,\n    TabTitle,\n    Refused(String),\n}\n"], calls, ["runtime.theme"]);
  assert.deepEqual(routerBlockLines("Rust", rust).slice(1, -1), [
    "", "    match command {", "        _ if command.starts_with(\"core.\") => Route::Command,", "        \"tab.title\" => Route::TabTitle,",
    "        \"page.done\" => Route::Refused(format!(\"view call {command} is not routed\")),",
    "        \"runtime.theme\" => Route::Refused(format!(\"view call {command} is not served\")),",
    "        _ => Route::Refused(format!(\"view call {command} is not routed\")),", "    }", "",
  ]);
  assert.match(routerBlockLines("Rust", rust)[0], /^    \/\/ generated:begin viewCalls by scripts\/generate-contract.mjs/);
  const file = "a\n  // generated:begin viewCalls by x\n  old\n  // generated:end viewCalls\nb";
  assert.equal(withRouterBlock(file, ["  new"], "r.js"), "a\n  new\nb");
  assert.throws(() => withRouterBlock("a\nb", ["x"], "r.js"), /r.js: the router has no one generated block viewCalls/);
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
