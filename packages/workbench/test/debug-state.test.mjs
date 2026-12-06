// The state files of the debug view: parsing, the tree lines and the comparison of two files (docs/spec/debug.md).
import assert from "node:assert/strict";
import test from "node:test";
import { compareStates, parseState, stateFiles, stateLines } from "../debug-state.js";

const state = (change = {}) => JSON.stringify({
  time: "20261010T100000Z",
  host: "wailsv3",
  versions: { core: "0.0.10", os: "26.1", installed: { plugins: [{ id: "a" }] } },
  windows: [],
  workbench: { "core.screen": { modal: null } },
  ...change,
});

test("the state files of the file list are the state-<time>.json files of logs/ in path order", () => {
  const entries = ["logs/state-2.json", "logs/host-a.jsonl", "logs/state-1.json", "logs/captures/state-3.json", "logs/state-1.json.bak"].map((path) => ({ path }));
  assert.deepEqual(stateFiles(entries), ["logs/state-1.json", "logs/state-2.json"]);
});

test("a state file that breaks the structure is refused with its name and what was found", () => {
  assert.throws(() => parseState("logs/state-1.json", "{", false), /^Error: logs\/state-1\.json: not JSON: /);
  assert.throws(() => parseState("logs/state-1.json", "[]", false), /logs\/state-1\.json: not a state object: \[\]/);
  assert.throws(() => parseState("logs/state-1.json", state({ host: "web" }), false), /logs\/state-1\.json: host "web" is not one of wailsv3, tauriv2, mygo, gpuikit$/);
  assert.throws(() => parseState("logs/state-1.json", JSON.stringify({ time: "t", host: "wailsv3" }), false), /logs\/state-1\.json: versions must be an object, found undefined/);
  assert.throws(() => parseState("logs/state-1.json", state({ versions: { core: "0.0.10", macos: "26.1", installed: {} } }), false),
    /logs\/state-1\.json: versions must have exactly the members core, os and installed, found \["core","macos","installed"\]$/);
  assert.throws(() => parseState("logs/state-1.json", state({ versions: { core: "0.0.10", os: "26.1", installed: {}, macos: "26.1" } }), false),
    /logs\/state-1\.json: versions must have exactly the members core, os and installed, found \["core","os","installed","macos"\]$/);
  assert.throws(() => parseState("logs/state-1.json", state(), true), /logs\/state-1\.json: the text was cut at the read limit/);
  assert.equal(parseState("logs/state-1.json", state(), false).host, "wailsv3");
});

test("a state file of each host is read", () => {
  for (const host of ["wailsv3", "tauriv2", "mygo", "gpuikit"]) assert.equal(parseState("logs/state-1.json", state({ host }), false).host, host);
});

test("the tree lines hold the depth, the key and the value of each member", () => {
  const lines = stateLines(parseState("logs/state-1.json", state(), false));
  assert.deepEqual(lines.slice(0, 9), [
    { depth: 0, key: "time", value: '"20261010T100000Z"' },
    { depth: 0, key: "host", value: '"wailsv3"' },
    { depth: 0, key: "versions", value: null, size: "{3}" },
    { depth: 1, key: "core", value: '"0.0.10"' },
    { depth: 1, key: "os", value: '"26.1"' },
    { depth: 1, key: "installed", value: null, size: "{1}" },
    { depth: 2, key: "plugins", value: null, size: "[1]" },
    { depth: 3, key: "[0]", value: null, size: "{1}" },
    { depth: 4, key: "id", value: '"a"' },
  ]);
  assert.deepEqual(lines.at(-4), { depth: 0, key: "windows", value: "[]" });
});

test("a comparison lists the paths whose values differ, including paths present in one file", () => {
  const a = parseState("logs/state-1.json", state(), false);
  const b = parseState("logs/state-2.json", state({
    time: "20261010T110000Z",
    versions: { core: "0.0.11", os: "26.1", installed: { plugins: [{ id: "a" }, { id: "b" }] } },
    workbench: { "core.screen": { modal: "debug" } },
  }), false);
  assert.deepEqual(compareStates(a, b), [
    { path: "time", a: '"20261010T100000Z"', b: '"20261010T110000Z"' },
    { path: "versions.core", a: '"0.0.10"', b: '"0.0.11"' },
    { path: 'workbench["core.screen"].modal', a: "null", b: '"debug"' },
    { path: "versions.installed.plugins[1].id", a: null, b: '"b"' },
  ]);
  assert.deepEqual(compareStates(a, a), []);
});

test("the workbench member of a state file is the value the workbench sent: an array of entries is accepted", () => {
  const state = { time: "20261010T151707Z", host: "wailsv3", versions: { core: "0.0.10", os: "26.1", installed: {} }, windows: [], workbench: [{ name: "core.screen", surface: null, result: { modal: null } }] };
  assert.deepEqual(parseState("logs/state-a.json", JSON.stringify(state), false).workbench, state.workbench);
  assert.throws(() => parseState("logs/state-a.json", JSON.stringify({ ...state, workbench: "text" }), false), /logs\/state-a\.json: workbench must be an object or an array, found "text"/);
  const { workbench, ...earlier } = state;
  assert.throws(() => parseState("logs/state-a.json", JSON.stringify({ ...earlier, page: workbench }), false), /logs\/state-a\.json: workbench must be an object or an array, found undefined/);
});
