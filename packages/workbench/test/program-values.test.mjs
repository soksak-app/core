// The shared cases of the program state values (docs/spec/cases/program-values.json, docs/spec/program-state.md#value): the check of a
// value that a status of a surface or the event program.state of a background session reports gives the program state of the case, or
// the text of its refusal that follows the source of the error.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";

const dom = new JSDOM("<body></body>", { url: "https://example.test/" });
globalThis.window = dom.window;
globalThis.document = dom.window.document;

const { programValue } = await import("../activity.js");

// contract: program-state.value-check
test("each shared program value case gives its program state or the text of its refusal", () => {
  const cases = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/program-values.json", import.meta.url), "utf8")).cases;
  for (const kase of cases) {
    assert.deepEqual(programValue(kase.value), { program: kase.program, problem: kase.problem }, kase.name);
  }
});
