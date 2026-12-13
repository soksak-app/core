// Checks that the node schema of a surface spec declares the commit slot fully (docs/spec/plugin-ui.md#events-of-the-tree): the
// command, its params, the param name of the draft and the keys that commit it, and no other member.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const schema = JSON.parse(readFileSync(new URL("../../../docs/spec/plugin-ui-node.schema.json", import.meta.url), "utf8"));

test("the commit slot declares command, params, valueName and on, and no other member", () => {
  const commit = schema.$defs[schema.$defs.node.properties.commit.$ref.replace("#/$defs/", "")];
  assert.deepEqual(commit.required, ["command"]);
  assert.equal(commit.additionalProperties, false);
  assert.deepEqual(Object.keys(commit.properties).sort(), ["command", "on", "params", "valueName"]);
  assert.deepEqual(commit.properties.valueName, { type: "string", minLength: 1, default: "value" });
  assert.deepEqual(commit.properties.on, {
    type: "array", items: { enum: ["enter", "blur", "input"] }, minItems: 1, uniqueItems: true, default: ["enter", "blur"],
  });
});
