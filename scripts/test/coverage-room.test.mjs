// The coverage of a family that only a plugin draws (F1987-6.80, docs/spec/host-parity.md#targets-of-the-generator): the family room has
// the plugin target only, so mygo and gpuikit draw none of its parts and each workbench shows the views of the clubhouse plugin in its web
// view surface. A part of room is written from the spec when the page draws it inside the generated block of its component in
// components-room.js and room.css, which the kit copies, and the clubhouse draws it in no place of its own; each place that the inventory
// names under `clubhouse` is drawn by hand. This test reads no file of the repository and starts no process.
import assert from "node:assert/strict";
import test from "node:test";
import { coverage, families } from "../component-coverage.mjs";

const ROOM_JS = "packages/workbench/components-room.js";
const BLOCK = [
  "// generated:begin roomStateDot by scripts/generate-components.mjs from docs/spec/components/room.json; edit the spec, not this block",
  "export function roomStateDotElement(doc) {",
  "  return doc.createElement(\"span\");",
  "}",
  "// generated:end roomStateDot",
].join("\n");
const read = (path) => (path === ROOM_JS ? BLOCK : path === "packages/plugin-api/ui-elements.js" ? "" : path === "packages/plugin-api/ui-style.js" ? "" : undefined);
const dot = (clubhouse) => ({ name: "roomStateDot", family: "room", spec: "roomStateDot", page: [{ file: ROOM_JS, symbol: "roomStateDotElement" }],
  mygo: [], gpuikit: [], clubhouse });

test("a part of room is from the spec when the page draws it in its block and the clubhouse draws it nowhere by hand", () => {
  const [state] = coverage({ parts: [dot([])] }, read);
  assert.deepEqual(state.hosts, { page: "spec", mygo: "none", gpuikit: "none", plugin: "none" });
  assert.deepEqual(state.outside, []);
  assert.equal(state.fromSpec, true);
});

test("a place of the clubhouse is a place drawn by hand, which its family counts", () => {
  const places = [{ file: "src/room/components.ts", symbol: ".ch-dot" }, { file: "src/room/components.ts", symbol: "MemberRow" }];
  const states = coverage({ parts: [dot(places), { ...dot([places[1]]), name: "roomMemberRow", spec: null, page: [] }] }, read);
  assert.equal(states[0].fromSpec, false);
  assert.deepEqual(states[0].outside, places);
  assert.equal(states[1].fromSpec, false);
  // The place MemberRow, which draws both parts, counts once in the family.
  assert.deepEqual(families(states), [{ family: "room", parts: 2, hand: 2, lines: 0, outside: 2 }]);
});

test("a part of room that the page does not draw is drawn by hand", () => {
  const [state] = coverage({ parts: [{ ...dot([]), page: [] }] }, read);
  assert.equal(state.hosts.page, "none");
  assert.equal(state.fromSpec, false);
});

test("a part of room names no place of mygo or gpuikit, which draw no part of the family", () => {
  const place = [{ file: "packages/workbench-mygo/src/room.go", symbol: "room" }];
  assert.throws(() => coverage({ parts: [{ ...dot([]), mygo: place }] }, read), /roomStateDot names a place of mygo, which draws no part of the family room/);
  assert.throws(() => coverage({ parts: [{ ...dot([]), gpuikit: place }] }, read), /roomStateDot names a place of gpuikit, which draws no part of the family room/);
});

test("a part of a family of no plugin names no place of the clubhouse", () => {
  const part = { name: "bar", family: "status", spec: null, page: [], mygo: [], gpuikit: [], clubhouse: [{ file: "src/main.ts", symbol: ".st" }] };
  assert.throws(() => coverage({ parts: [part] }, read), /bar names a place of clubhouse, which draws no part of the family status/);
});
