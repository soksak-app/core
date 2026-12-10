import assert from "node:assert/strict";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

import { builtProgram, cargoBuildFolder } from "../cargo-build-folder.mjs";

const ROOT = fileURLToPath(new URL("../..", import.meta.url));

test("the build folder is CARGO_TARGET_DIR when it is set and the target folder of the repository otherwise", () => {
  assert.equal(cargoBuildFolder({ env: { CARGO_TARGET_DIR: "/shared/target" } }), "/shared/target");
  assert.equal(cargoBuildFolder({ env: {} }), join(ROOT, "target"));
  assert.equal(cargoBuildFolder({ env: { CARGO_TARGET_DIR: "" } }), join(ROOT, "target"));
});

test("a relative CARGO_TARGET_DIR is read from the folder that cargo ran in, as cargo reads it", () => {
  assert.equal(cargoBuildFolder({ env: { CARGO_TARGET_DIR: "out" }, cwd: "/work" }), "/work/out");
});

test("a built program is the file of its profile in the build folder", () => {
  assert.equal(builtProgram("sok", { env: { CARGO_TARGET_DIR: "/shared/target" } }), "/shared/target/debug/sok");
  assert.equal(builtProgram("sok", { profile: "release", env: {} }), join(ROOT, "target", "release", "sok"));
});
