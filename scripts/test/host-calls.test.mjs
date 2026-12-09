// The host call table (docs/spec/host-calls.json) and its checks (scripts/host-calls.mjs).
import assert from "node:assert/strict";
import test from "node:test";
import { bindingFailures, goNativeMethods, hostCallFailures, hostCallTable, replaceBlock, runtimeArguments, runtimeSurfaceWire, surfaceWireFailures } from "../host-calls.mjs";

test("the generated host call blocks and the bindings of every host follow the host call table", () => {
  assert.deepEqual(hostCallFailures(), []);
});

test("a row of the host call table of another form is refused with its name", () => {
  const table = (row) => JSON.stringify({ calls: [row] });
  assert.throws(() => hostCallTable(table({ name: "a", arguments: [], answer: "maybe", grants: [] })), /row "a": the answer is none of/);
  assert.throws(() => hostCallTable(table({ name: "a", arguments: [], answer: "null", nullable: true, grants: [] })), /nullable is true on a value only/);
  assert.throws(() => hostCallTable(table({ name: "a", arguments: [], answer: "null", grants: ["page"] })), /the grants are no list/);
});

test("a generated block is replaced between its marker lines, and a file without one is an error", () => {
  const text = "x = [\n  // generated:begin hostCalls main\n  old,\n  // generated:end hostCalls main\n];";
  assert.equal(replaceBlock(text, "f", "main", ["  new,"]), "x = [\n  // generated:begin hostCalls main\n  new,\n  // generated:end hostCalls main\n];");
  assert.throws(() => replaceBlock("x", "f", "main", []), /f: no one generated block hostCalls main/);
});

test("the arguments of an ARG entry are the keys of the literal that it returns", () => {
  const source = [
    "const ARG = {",
    "  a: () => ({}), b: (request) => ({ request }),",
    "  c: ({ surface, name, x }) => ({ request: { surface, name }, x }),",
    "  d: ({ s, t }) => (t === undefined ? { s } : { s, t }),",
    "  e: (v) => {",
    "    if (!v) throw new TypeError(`bad ${v}`);",
    "    return { language: v };",
    "  },",
    "};",
  ].join("\n");
  const entries = runtimeArguments(source, "f");
  assert.deepEqual(Object.fromEntries(entries), { a: [], b: ["request"], c: ["request", "x"], d: ["s", "t"], e: ["language"] });
});

test("a host whose command takes other arguments or answers another kind than the table fails with the command", () => {
  const rows = [{ name: "fooBar", arguments: ["request"], answer: "null", grants: [] }];
  const failures = bindingFailures(rows, {
    tauriBindings: "\nbindings! {\n#[tauri::command]\nfn foo_bar(window: Window, id: Argument<String>) -> Result<bool, String> {\n}\n}",
    gpuikitBindings: "fn dispatch(\n) {\n}\n",
    goHost: [],
    runtimes: {},
  });
  assert.deepEqual(failures, [
    "packages/host/tauriv2/src/bindings.rs: foo_bar takes id, where the table sends request",
    "packages/host/tauriv2/src/bindings.rs: foo_bar answers bool, where the table answers null",
  ]);
});

test("a Go Host method answers null exactly when its row is nullable", () => {
  const rows = [
    { name: "pick", arguments: [], answer: "text", nullable: true, grants: ["main"] },
    { name: "state", arguments: [], answer: "object", grants: ["main"] },
  ];
  const failures = bindingFailures(rows, {
    tauriBindings: "\nbindings! {\n}",
    gpuikitBindings: "fn dispatch(\n) {\n}\n",
    goHost: ["func (h *Host) Pick(ctx context.Context) (string, error) {\nfunc (h *Host) State(ctx context.Context) (*State, error) {\n"],
    runtimes: {},
  }).filter((failure) => failure.startsWith("packages/host/go"));
  assert.deepEqual(failures, [
    "packages/host/go/src: Host.Pick answers no null, where the table answers null",
    "packages/host/go/src: Host.State answers null, where the table answers no null",
  ]);
});

test("the surface wire of each runtime and the calls of runNative are the surface rows", () => {
  const rows = [
    { name: "theme", arguments: [], answer: "object", grants: ["main", "surface"] },
    { name: "exposureReply", arguments: ["request"], answer: "null", grants: ["main", "surface"] },
    { name: "motion", arguments: [], answer: "object", grants: ["main"] },
  ];
  const goBindings = "\nfunc runNative(s *Surfaces) {\n\tswitch call.Method {\n\tcase \"Theme\":\n\tcase \"Motion\", \"Other\":\n\t}\n}\n";
  assert.deepEqual(goNativeMethods(goBindings), ["Theme", "Motion", "Other"]);
  const wire = "function surfaceWire(surface) {\n  return Object.fromEntries([\n    [\"theme\", {}],\n    request(\"exposureReply\", \"exposure_reply\"),\n  ]);\n}\n";
  assert.deepEqual(runtimeSurfaceWire(wire, "f"), ["theme", "exposureReply"]);
  assert.deepEqual(surfaceWireFailures(rows, { goBindings, runtimes: { f: wire } }), [
    "packages/host/go/src/bindings.go: runNative has motion, other, which no surface row of docs/spec/host-calls.json names",
    "packages/host/go/src/bindings.go: runNative lacks exposureReply of the surface rows of docs/spec/host-calls.json",
  ]);
});
