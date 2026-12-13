// The wasm32 module of the one resolver gives the bytes of the native crate on every shared case (docs/spec/cases/resolve.json, F2190).
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { cargoCommand } from "@soksak/window-check/cargo.mjs";
import { resolveWasm } from "../resolve-wasm.mjs";
import { resolverOf } from "../../packages/resolve/host.mjs";

const ROOT = fileURLToPath(new URL("../../", import.meta.url));
const read = (path) => JSON.parse(readFileSync(new URL(path, import.meta.url), "utf8"));
const values = read("../../docs/spec/plugin-ui.json");
const caps = { ...values.caps, ...values.treeCaps };
const file = read("../../docs/spec/cases/resolve.json");
const kinds = read("../../packages/resolve/kinds.json");
const events = read("../../docs/spec/cases/spec-events.json");
const generic = read("../../docs/spec/cases/spec-kinds.json");

/** {"@count": n} as an array of the texts 0 to n - 1. */
const counted = (value) => Array.isArray(value) ? value.map(counted)
  : value === null || typeof value !== "object" ? value
    : Object.hasOwn(value, "@count") ? Array.from({ length: value["@count"] }, (_, i) => String(i))
      : Object.fromEntries(Object.entries(value).map(([name, each]) => [name, counted(each)]));
const state = (revision, value, lists) => ({ do: "message", call: "ui.state", params: { surface: "tab-1", revision, state: value, ...(lists === undefined ? {} : { lists }) } });

test("the module gives the bytes of the native crate on every case", { timeout: 600_000 }, async () => {
  const surfaces = file.cases.map((each) => ({
    mount: JSON.stringify({ surface: "s", spec: each.spec, trees: each.trees ?? {}, kinds: file.kinds, tokens: file.tokens, caps: { ...caps, ...each.caps } }),
    updates: (each.steps ?? []).map((step) => JSON.stringify([...counted(step.do), { do: "tree" }])),
  }));
  const native = execFileSync(cargoCommand(), ["run", "-q", "--release", "--locked", "-p", "soksak-resolve", "--example", "answers"],
    { cwd: ROOT, input: JSON.stringify(surfaces), maxBuffer: 1 << 28, encoding: "utf8" }).trimEnd().split("\n");
  const resolver = await resolverOf(readFileSync(resolveWasm()));
  const module = surfaces.flatMap(({ mount, updates }) => {
    let surface;
    try { surface = resolver(mount); } catch (error) { return [JSON.stringify({ error: error.message })]; }
    return updates.map((update) => surface.updateText(update));
  });
  assert.ok(native.length > file.cases.length);
  assert.deepEqual(module, native);
});

test("the resolver answers the events of the shared cases of the renderers", { timeout: 600_000 }, async () => {
  const resolver = await resolverOf(readFileSync(resolveWasm()));
  const mount = (spec) => resolver(JSON.stringify({ surface: "tab-1", spec, kinds: kinds.kinds, tokens: kinds.tokens, caps }));
  for (const each of events.cases) {
    const surface = mount(each.spec);
    surface.update([state(1, each.state)]);
    surface.update(each.drafts.map(({ name, item, value }) => ({ do: "type", name, row: item, text: value })));
    const { name, item, event, value } = each.event;
    const [{ call }] = surface.update([{ do: "press", name, row: item, event, ...(value === undefined ? {} : { value }) }]).replies;
    assert.deepEqual({ command: call.command, params: call.params }, each.call, each.name);
  }
  for (const each of events.refusals) assert.throws(() => mount(each.spec), { message: each.error }, each.name);
  for (const each of events.fields) {
    const surface = mount(each.spec);
    let shown = "";
    const take = (answer) => { for (const node of answer.set ?? []) if (node.name === each.spec.expose) shown = node.draft ?? ""; return answer; };
    let revision = 0;
    for (const step of each.steps) {
      if (step.state !== undefined) take(surface.update([state(++revision, step.state)]));
      if (step.type !== undefined) take(surface.update([{ do: "type", name: each.spec.expose, row: "", text: step.type }]));
      if (step.commit !== undefined) {
        const [{ call }] = take(surface.update([{ do: "commit", name: each.spec.expose, row: "", on: step.commit }])).replies;
        assert.deepEqual(call?.params ?? null, step.call, each.name);
      }
      assert.equal(shown, step.text, each.name);
    }
  }
});

test("the resolver draws the generic kinds of the shared cases", { timeout: 600_000 }, async () => {
  const resolver = await resolverOf(readFileSync(resolveWasm()));
  for (const each of generic.cases.filter(({ drawn }) => drawn !== undefined)) {
    // A case of a row is drawn as the one row of a list.
    const spec = each.row === undefined ? each.spec : { kind: "List", id: "row", item: each.spec };
    const lists = each.row === undefined ? each.lists : { row: { length: 1, from: 0, rows: [{ key: "row", value: each.row }] } };
    const surface = resolver(JSON.stringify({ surface: "tab-1", spec, kinds: kinds.kinds, tokens: kinds.tokens, caps }));
    const answer = surface.update([state(1, each.state, lists)]);
    assert.equal(answer.refused, undefined, each.name);
    const nodes = new Map((answer.set ?? []).map((node) => [node.path, node]));
    const holds = (path, want) => {
      const node = nodes.get(path);
      assert.equal(node.kind, want.kind, each.name);
      if (want.expose !== undefined) assert.equal(node.name, want.expose, each.name);
      if (want.item !== undefined) assert.equal(node.row, want.item, each.name);
      for (const [event, { command, params }] of Object.entries(want.events ?? {})) {
        assert.equal(node.events[event].command, command, each.name);
        assert.deepEqual(node.events[event].params ?? {}, params, each.name);
      }
      for (const [prop, value] of Object.entries(want.props ?? {})) assert.deepEqual({ ...node.props, length: node.list?.length, from: node.list?.from }[prop], value, `${each.name}: ${prop}`);
      assert.equal((node.children ?? []).length, (want.children ?? []).length, each.name);
      (want.children ?? []).forEach((child, i) => holds(node.children[i], child));
    };
    // A tree that is empty from its first draw changes nothing, so the answer has no root.
    const root = each.row === undefined ? answer.root ?? [] : nodes.get("0").children;
    assert.equal(root.length, each.drawn.length, each.name);
    each.drawn.forEach((want, i) => holds(root[i], want));
  }
});

test("a text nested too deep is refused, and none of the requests of its update runs", { timeout: 600_000 }, async () => {
  const resolver = await resolverOf(readFileSync(resolveWasm()));
  const mount = (spec) => resolver(JSON.stringify({ surface: "tab-1", spec, kinds: kinds.kinds, tokens: kinds.tokens, caps }));
  const text = { kind: "Text", props: { text: "/a" } };
  const tree = (levels) => Array.from({ length: levels - 1 }).reduce((node) => ({ kind: "Column", children: [node] }), text);
  assert.equal(mount(tree(63)).update([state(1, { a: "x" })]).nodes, 63);
  assert.throws(() => mount(tree(64)), /^Error: mount: recursion limit exceeded/);
  const surface = mount(text);
  surface.update([state(1, { a: "first" })]);
  const deep = Array.from({ length: 200 }).reduce((value) => [value], 1);
  assert.match(surface.update([state(2, { a: "second" }), state(3, { a: deep })]).error, /^requests: recursion limit exceeded/);
  const after = surface.update([{ do: "tree" }]);
  assert.equal(after.revision, 1);
  assert.match(JSON.stringify(after), /"first"/);
});
