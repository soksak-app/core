import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import test from "node:test";
import { coverageProblems, inventoryProblems } from "../check-text-limits.mjs";

const ROOT = fileURLToPath(new URL("../..", import.meta.url));

// repository writes the files of a repository of the test, which the test removes after it.
function repository(t, files) {
  const root = mkdtempSync(join(tmpdir(), "text-limits-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  for (const [path, text] of Object.entries(files)) {
    mkdirSync(dirname(join(root, path)), { recursive: true });
    writeFileSync(join(root, path), typeof text === "string" ? text : JSON.stringify(text));
  }
  return root;
}

const SPEC = "A name has 1 to 40 characters.\nA path of 260 UTF-16 code units or more is refused.\n";
const NAME = { spec: "a.md", where: "A name has", number: 40, class: "text", case: "group.name", hosts: ["page"] };
const PATH = { spec: "a.md", where: "A path of", number: 260, class: "platform", unit: "UTF-16 code units" };
const REPLAYS = { page: "packages/page/test/text-limits.test.mjs" };
const CASES = { limits: [{ name: "group.name", min: 1, max: 40 }] };

test("each limit sentence of the specification with its entry passes the inventory", (t) => {
  const root = repository(t, { "docs/spec/a.md": SPEC, "docs/spec/a.ko.md": "40 characters", "docs/spec/text-limits.json": { limits: [NAME, PATH] } });
  assert.deepEqual(inventoryProblems(root), []);
});

test("a limit sentence without an entry fails the inventory", (t) => {
  const root = repository(t, { "docs/spec/a.md": SPEC, "docs/spec/text-limits.json": { limits: [PATH] } });
  assert.deepEqual(inventoryProblems(root), ["a.md:1 states 40 without an entry of docs/spec/text-limits.json"]);
});

test("an entry whose sentence the specification no longer holds fails the inventory", (t) => {
  const root = repository(t, { "docs/spec/a.md": SPEC, "docs/spec/text-limits.json": { limits: [NAME, PATH, { ...NAME, number: 41 }] } });
  assert.deepEqual(inventoryProblems(root), ["entry 2 (a.md: A name has, 41) names no limit of the specification"]);
});

test("a platform limit whose sentence does not state its unit fails the inventory", (t) => {
  const root = repository(t, { "docs/spec/a.md": "A path of 260 characters or more is refused.\n", "docs/spec/text-limits.json": { limits: [PATH] } });
  assert.deepEqual(inventoryProblems(root), ["a.md:1 states the platform limit 260 without its unit UTF-16 code units"]);
});

test("a text limit stated in another word than characters fails the inventory", (t) => {
  const root = repository(t, { "docs/spec/a.md": "A name has 1 to 40 code points.\nA name has 1 to 40 Unicode scalar values.\n", "docs/spec/text-limits.json": { limits: [NAME, NAME] } });
  assert.deepEqual(inventoryProblems(root), [
    "a.md:1 states the text limit 40 in code points, not in characters",
    "a.md:2 states the text limit 40 in Unicode scalar values, not in characters",
  ]);
});

test("an entry of an unknown class or a platform entry without a unit fails the inventory", (t) => {
  const root = repository(t, { "docs/spec/a.md": SPEC, "docs/spec/text-limits.json": { limits: [{ ...NAME, class: "other" }, { ...PATH, unit: undefined }] } });
  assert.deepEqual(inventoryProblems(root), [
    "entry 0 (a.md: A name has) has the class other, not one of observed, ascii, platform, text",
    "entry 1 (a.md: A path of) of the class platform names no unit",
    "a.md:2 states the platform limit 260 without its unit undefined",
  ]);
});

test("a text limit whose case each named host replays passes the coverage", (t) => {
  const root = repository(t, {
    "docs/spec/a.md": SPEC, "docs/spec/text-limits.json": { limits: [NAME, PATH], replays: REPLAYS },
    "docs/spec/cases/text-lengths.json": CASES, "packages/page/test/text-limits.test.mjs": 'const targets = { "group.name": run };',
  });
  assert.deepEqual(coverageProblems(root), []);
});

test("a cut whose list of cases each named host replays by its key passes the coverage", (t) => {
  const root = repository(t, {
    "docs/spec/a.md": SPEC, "docs/spec/text-limits.json": { limits: [{ ...NAME, case: "errorLines" }, PATH], replays: REPLAYS },
    "docs/spec/cases/text-lengths.json": { ...CASES, errorLines: [{ count: 41, title: 40 }] },
    "packages/page/test/text-limits.test.mjs": 'for (const line of cases["errorLines"]) run(line);',
  });
  assert.deepEqual(coverageProblems(root), []);
});

test("a text limit without a case or without the replay of a host fails the coverage", (t) => {
  const root = repository(t, {
    "docs/spec/a.md": SPEC,
    "docs/spec/text-limits.json": { limits: [NAME, { ...NAME, where: "A title has", case: "group.title" }, { ...NAME, hosts: ["mygo"] }], replays: REPLAYS },
    "docs/spec/cases/text-lengths.json": CASES, "packages/page/test/text-limits.test.mjs": "const targets = {};",
  });
  assert.deepEqual(coverageProblems(root), [
    "a.md: A name has, 40: the replay of page (packages/page/test/text-limits.test.mjs) does not run the case group.name",
    "a.md: A title has, 40 has no case of docs/spec/cases/text-lengths.json",
    "a.md: A name has, 40 names the host mygo, which has no replay in docs/spec/text-limits.json",
  ]);
});

// F2048: the list holds every limit sentence of the specification of this repository, and each text limit has a shared case that each
// host that holds the limit replays (docs/spec/text-limits.md).
test("every limit sentence of the specification has its entry", () => {
  assert.deepEqual(inventoryProblems(ROOT), []);
});

// The coverage holds over the whole list, so it also needs every limit sentence in the list.
test("every text limit of the specification has a case that each of its hosts replays", () => {
  assert.deepEqual([...inventoryProblems(ROOT), ...coverageProblems(ROOT)], []);
});
