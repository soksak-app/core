// The coverage of the room family (F1987-6.80, 6.82, docs/spec/host-parity.md#targets-of-the-generator): the clubhouse is a bundled
// plugin, so the parts of room are workbench components of the page, mygo and gpuikit. A part of room is written from the spec when the
// page draws it inside the generated block of its component in components-room.js and room.css, which the kit copies, mygo and gpuikit
// draw it inside its block of components_room.go and components_room.rs, and the clubhouse draws it in no place of its own; each place
// that the inventory names under `clubhouse` is drawn by hand. This test reads no file of the repository and starts no process.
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
const ROOM_GO = "packages/workbench-mygo/src/components_room.go";
const ROOM_RS = "packages/workbench-gpuikit/src/components_room.rs";
const GO_BLOCK = [
  "// generated:begin roomStateDot by scripts/generate-components.mjs from docs/spec/components/room.json; edit the spec, not this block",
  "func (s *Shell) roomStateDot(c *ui.Context, state string) ui.Element {",
  "\treturn ui.Box(c)",
  "}",
  "// generated:end roomStateDot",
].join("\n");
const RS_BLOCK = [
  "// generated:begin roomStateDot by scripts/generate-components.mjs from docs/spec/components/room.json; edit the spec, not this block",
  "pub struct RoomStateDot {",
  "}",
  "// generated:end roomStateDot",
].join("\n");
const read = (path) => (path === ROOM_GO ? GO_BLOCK : path === ROOM_RS ? RS_BLOCK : path === ROOM_JS ? BLOCK : path === "packages/plugin-api/ui-elements.js" ? "" : path === "packages/plugin-api/ui-style.js" ? "" : undefined);
const dot = (clubhouse) => ({ name: "roomStateDot", family: "room", spec: "roomStateDot", page: [{ file: ROOM_JS, symbol: "roomStateDotElement" }],
  mygo: [{ file: ROOM_GO, symbol: "func (s *Shell) roomStateDot(" }], gpuikit: [{ file: ROOM_RS, symbol: "pub struct RoomStateDot" }], clubhouse });

test("a part of room is from the spec when every workbench draws it in its block and the clubhouse draws it nowhere by hand", () => {
  const [state] = coverage({ parts: [dot([])] }, read);
  assert.deepEqual(state.hosts, { page: "spec", mygo: "spec", gpuikit: "spec", plugin: "none" });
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

test("a part of room that mygo or gpuikit does not draw is not from the spec", () => {
  for (const host of ["mygo", "gpuikit"]) {
    const [state] = coverage({ parts: [{ ...dot([]), [host]: [] }] }, read);
    assert.equal(state.hosts[host], "none");
    assert.equal(state.fromSpec, false);
  }
});

test("a part of a family of no plugin names no place of the clubhouse", () => {
  const part = { name: "bar", family: "status", spec: null, page: [], mygo: [], gpuikit: [], clubhouse: [{ file: "src/main.ts", symbol: ".st" }] };
  assert.throws(() => coverage({ parts: [part] }, read), /bar names a place of clubhouse, which draws no part of the family status/);
});
