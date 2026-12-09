// The check of the plugin UI kind fixtures (scripts/check-ui-kinds.mjs): it runs only the page, mygo and gpuikit writers of
// scripts/generate-components.mjs in this process; it starts no process and does not reach the writer of the plugin binding.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { repositoryUiKinds, uiKindFindings } from "../check-ui-kinds.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));

const part = (look) => ({
  name: "sampleLine", family: "room", summary: "a sample line", element: null, role: null, params: [{ name: "text", kind: "text" }],
  parts: { kind: "text", text: "text" }, look, states: [], behaviors: [], targets: { page: { class: "sample-line" } },
});
const ANY = { scale: "text-small-at-base", color: "muted", wrap: "anywhere" };
const fixture = (cases) => [{ file: "sample.json", fixture: { kind: "sample", cases } }];
const failures = (cases) => uiKindFindings(fixture(cases), DECLARATION).map((each) => each.failure);

test("a case passes when every host writer emits its fragments", () => {
  assert.deepEqual(failures([{ name: "ok", part: part(ANY), expect: { page: ["overflow-wrap:anywhere"], mygo: [".Wrap()"], gpuikit: [".min_w_0()"] } }]), []);
});

test("a fragment no writer emits, a missing host and a missing case are findings", () => {
  assert.deepEqual(failures([{ name: "miss", part: part(ANY), expect: { page: ["no-such-rule"], mygo: [".Wrap()"] } }]), [
    "the case expects nothing of the host gpuikit",
    "the page writer does not emit no-such-rule",
  ]);
  assert.deepEqual(failures([]), ["the fixture has no cases"]);
});

test("a refusal case passes only on the reader's refusal with its message", () => {
  const wrong = part({ ...ANY, wrap: "pre-line" });
  assert.deepEqual(failures([{ name: "refused", part: wrong, refusal: "the look wrap pre-line is not" }]), []);
  assert.match(failures([{ name: "other", part: wrong, refusal: "another message" }])[0], /^the reader refuses with another message/);
  assert.match(failures([{ name: "taken", part: part(ANY), refusal: "anything" }])[0], /^the reader takes the part/);
  assert.match(failures([{ name: "unwanted", part: wrong, expect: { page: [], mygo: [], gpuikit: [] } }])[0], /^the reader refuses: /);
});

test("every fixture of docs/spec/cases/ui-kinds passes", () => {
  const fixtures = repositoryUiKinds();
  assert.ok(fixtures.length >= 3);
  assert.deepEqual(uiKindFindings(fixtures, DECLARATION), []);
});
