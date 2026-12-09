// The judgements of the runtime parity runner (docs/spec/host-parity.md#parity-facts, item 4) on recorded answers; the conversation
// with a running application goes through the sok of a stack and is not run here.
import assert from "node:assert/strict";
import test from "node:test";
import { answerRecord, commandInputs, declaredCommands, runtimeFindings, shapeOf } from "../check-parity-runtime.mjs";

test("the command inputs are the cases with a command and params, sorted, with the stated error or null", () => {
  const inputs = commandInputs([{ file: "a.json", json: { cases: [
    { name: "z runs", command: "core.b", params: {} },
    { name: "a refused", command: "core.a", params: { x: 1 }, error: "invalid params for core.a" },
    { name: "no params", command: "core.c" },
  ] } }]);
  assert.deepEqual(inputs.map(({ name, error }) => [name, error]), [["a refused", "invalid params for core.a"], ["z runs", null]]);
});

test("the shape of a value names its types, sorts the members of an object and joins the item shapes of an array", () => {
  assert.deepEqual(shapeOf({ value: "x", found: true, items: [1, 2, { b: null }] }), { found: "boolean", items: ["number", { b: "null" }], value: "string" });
});

test("an answer records its error, or its shape and whether it matches the declared result schema", () => {
  const declared = declaredCommands({ commands: [{ name: "secret.get", result: { type: "object", required: ["found", "value"] } }] });
  const input = { file: "a.json", name: "read", command: "secret.get", params: {} };
  assert.equal(answerRecord(input, { result: { found: true, value: "v" } }, declared).schema, "matches");
  assert.equal(answerRecord(input, { result: "v" }, declared).schema, "fails");
  assert.deepEqual(answerRecord(input, { error: { code: -32602, message: "bad" } }, declared).error, { code: -32602, message: "bad" });
  assert.equal(answerRecord({ ...input, command: "other" }, { result: null }, declared).schema, "undeclared");
});

test("the findings compare the applications with each other, with the cases and with the declarations, sorted", () => {
  const inputs = [{ file: "a.json", name: "read", command: "secret.get", params: {}, error: null }];
  const declared = declaredCommands({ commands: [{ name: "secret.get", result: { type: "object" } }, { name: "core.other" }] });
  const apps = [
    { label: "one", declared, records: [{ case: "a.json read", command: "secret.get", shape: { found: "boolean" }, schema: "matches" }] },
    { label: "two", declared: new Map(), records: [{ case: "a.json read", command: "secret.get", shape: "string", schema: "fails" }] },
  ];
  assert.deepEqual(runtimeFindings(apps, inputs), [
    "answer\ta.json read\tone: result {\"found\":\"boolean\"}; two: result \"string\"",
    "declared\ttwo\tsecret.get",
    "input\tone\tcore.other",
    "schema\ttwo\tsecret.get\ta.json read",
  ]);
  const refused = [{ label: "one", declared, records: [{ case: "a.json read", command: "secret.get", error: { code: 1, message: "no" } }] }];
  assert.ok(runtimeFindings(refused, inputs).includes("case\ta.json read\tone\tstates runs, answered error no"));
});
