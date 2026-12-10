// The coverage of the room (F1987-6.94, docs/spec/host-parity.md#targets-of-the-generator): the clubhouse plugin composes its room parts
// from the generic kinds of core in its own spec, so a room part is written from the spec when it names its composition of that spec and
// the clubhouse draws it in no place by hand. This test reads the files of the repository and starts no process.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { coverage } from "../component-coverage.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const read = (path) => readFileSync(join(REPOSITORY, path), "utf8");
const part = (change) => ({ name: "roomSample", family: "room", summary: "a sample room part", spec: null, design: [], page: [], mygo: [],
  gpuikit: [], clubhouse: [], ...change });
const stateOf = (change) => coverage({ parts: [part(change)] }, read)[0];

test("a room part is from the spec when it names its composition and the clubhouse draws it nowhere by hand", () => {
  assert.equal(stateOf({ composition: "bubble" }).fromSpec, true);
  assert.equal(stateOf({ composition: "bubble", clubhouse: [{ file: "src/main.ts", symbol: ".st" }] }).fromSpec, false);
  assert.equal(stateOf({ composition: null }).fromSpec, false);
});

test("the coverage refuses a composition of a part of a family that no plugin draws", () => {
  assert.throws(() => coverage({ parts: [part({ family: "status", composition: "bar", clubhouse: undefined })] }, read),
    /names a composition/);
});
