// A recording that adds a missing top-level member to a case file keeps every other byte of the file. The rewrite finds the member
// offsets of the file before it replaces any value, so a replaced member before the inserted position does not shift the insertion.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { rewriteCase } from "./runtime/page-wire.js";

const CASE_FILE = new URL("../../../docs/spec/cases/page-wire/background-sessions-context.json", import.meta.url);

test("rewriting the background-sessions-context case with a new start member inserts it before steps and keeps the other members", () => {
  const text = readFileSync(CASE_FILE, "utf8");
  const original = JSON.parse(text);
  const variables = { ...original.variables, "start-probe": { type: "string", example: "start-1" } };
  const written = { name: original.name, description: original.description, replay: original.replay, reason: original.reason, start: "start-1", steps: original.steps, variables };
  const out = rewriteCase(text, written);
  assert.deepEqual(JSON.parse(out), { ...original, start: "start-1", variables });
  for (const member of ["name", "description", "replay", "reason"]) {
    const line = text.split("\n").find((candidate) => candidate.startsWith(`  "${member}":`));
    assert.ok(out.includes(line), `the member ${member} changed its text`);
  }
});
