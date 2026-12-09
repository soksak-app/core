// The parts of the settings family that each workbench and the plugin kit draw from docs/spec/components/settings.json, in every place
// that the inventory names, as scripts/component-coverage.mjs counts them (docs/spec/host-parity.md#components-from-one-spec, F1987-31).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { coverage, INVENTORY } from "../../../scripts/component-coverage.mjs";

const ROOT = fileURLToPath(new URL("../../../", import.meta.url));
const read = (path) => readFileSync(`${ROOT}${path}`, "utf8");

// The parts that no place draws by hand any more.
const FROM_SPEC = ["settingsStatusRow", "settingsOrder", "settingsOrderRow", "settingsOrderBlock", "settingsRowBranch", "settingsFold", "settingsSection"];

test("the settings parts converted from hand drawing are drawn from the spec in every host", () => {
  const states = coverage(JSON.parse(read(INVENTORY)), read);
  for (const name of FROM_SPEC) {
    const state = states.find((entry) => entry.name === name);
    assert.ok(state !== undefined, `the inventory names ${name}`);
    assert.deepEqual(state.hand, [], `${name} is drawn by hand`);
    assert.equal(state.fromSpec, true, `${name} is not from the spec`);
  }
});
