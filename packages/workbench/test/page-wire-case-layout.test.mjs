// Every committed page-wire case has the layout that the recorder writes: JSON with two-space indentation, one member per line and a final
// newline, so a recording that rewrites a case changes only the lines of its content (docs/spec/cases/page-wire/README.md).
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import test from "node:test";

test("every committed page-wire case has the canonical layout of the recorder", () => {
  const directory = new URL("../../../docs/spec/cases/page-wire/", import.meta.url);
  const offenders = readdirSync(directory).filter((name) => name.endsWith(".json")).filter((name) => {
    const text = readFileSync(new URL(name, directory), "utf8");
    return text !== `${JSON.stringify(JSON.parse(text), null, 2)}\n`;
  });
  assert.deepEqual(offenders, [], `${offenders.length} cases are not in the canonical layout`);
});
