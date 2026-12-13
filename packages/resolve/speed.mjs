// The time of the resolver on a list of 1,000 rows of four nodes: the first state, one changed row, a typed text and a row inserted above.
// The time is that of a whole update: the JSON text of the requests, the crossing, and the read answer. The bar is 16 ms, a frame.
//
//   node packages/resolve/speed.mjs <module>           measures the module in Node
//   node packages/resolve/speed.mjs --input            writes the input, which the example speed and a host of wazero read
import { readFileSync } from "node:fs";
import { resolverOf } from "./host.mjs";

const read = (path) => JSON.parse(readFileSync(new URL(path, import.meta.url), "utf8"));
const ROWS = 1000;
const ROUNDS = 50;
const table = read("./kinds.json");
const values = read("../../docs/spec/plugin-ui.json");
const caps = { ...values.caps, ...values.treeCaps };
const item = { kind: "Row", children: [
  { kind: "Text", props: { text: "item:/title" } },
  { kind: "TextArea", expose: "row.note", commit: { command: "row.note", params: { id: "item:/id" } } },
  { kind: "Button", expose: "row.open", props: { label: { format: "Open {n}", values: { n: "item:/id" } } }, press: { command: "row.open", params: { id: "item:/id" } } },
] };
const spec = { kind: "Column", children: [{ kind: "Each", props: { items: "/rows", key: "item:/id" }, item }] };
const row = (id) => ({ id: `row-${id}`, title: `The title of the row ${id}` });
const message = (call, params) => ({ do: "message", call, params: { surface: "speed", ...params } });
const patch = (base, ...ops) => message("ui.patch", { base, revision: base + 1, ops });
const names = ["first state", "one changed row", "a typed text", "a row inserted above"];
const updates = Array.from({ length: ROUNDS }, () => [
  [message("ui.state", { revision: 1, state: { rows: Array.from({ length: ROWS }, (_, i) => row(i)) } })],
  [patch(1, { op: "replace", path: "/rows/500/title", value: "changed" })],
  [{ do: "type", name: "row.note", row: "row-500", text: "typed" }],
  [patch(2, { op: "add", path: "/rows/0", value: row("new") })],
]);
const mount = JSON.stringify({ surface: "speed", spec, kinds: table.kinds, tokens: table.tokens, caps });

if (process.argv[2] === "--input") {
  console.log(JSON.stringify({ names, mount, updates: updates.map((round) => round.map((update) => JSON.stringify(update))) }));
} else {
  const resolver = await resolverOf(readFileSync(process.argv[2]));
  const times = names.map(() => []);
  for (const round of updates) {
    const surface = resolver(mount);
    round.forEach((update, i) => {
      const started = performance.now();
      const answer = surface.update(update);
      times[i].push(performance.now() - started);
      if (answer.refused !== undefined || answer.set === undefined) throw new Error(`${names[i]}: ${JSON.stringify(answer).slice(0, 300)}`);
    });
    surface.drop();
  }
  // The least is the cost of the work; the median also holds the wait for a core on a machine that runs other programs.
  names.forEach((name, i) => {
    const sorted = times[i].sort((a, b) => a - b);
    console.log(`node ${name}: least ${sorted[0].toFixed(2)} ms, median ${sorted[ROUNDS / 2].toFixed(2)} ms`);
  });
}
