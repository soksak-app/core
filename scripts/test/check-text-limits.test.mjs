import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import test from "node:test";
import { coverageProblems, inventoryProblems, sourceProblems, trackedFiles, unitProblems } from "../check-text-limits.mjs";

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

// A limit that a plugin holds names the repository of that plugin, which replays it; the coverage of core leaves it out.
const TITLE = { spec: "a.md", where: "A name has", number: 40, class: "plugin", repository: "soksak-app/plugin-probe" };

test("a plugin limit names the repository of its plugin and leaves the coverage of core", (t) => {
  const root = repository(t, { "docs/spec/a.md": SPEC, "docs/spec/text-limits.json": { replays: REPLAYS, limits: [TITLE, PATH] }, "docs/spec/cases/text-lengths.json": CASES });
  assert.deepEqual(inventoryProblems(root), []);
  assert.deepEqual(coverageProblems(root), []);
  const without = repository(t, { "docs/spec/a.md": SPEC, "docs/spec/text-limits.json": { limits: [{ ...TITLE, repository: undefined }, PATH] } });
  assert.deepEqual(inventoryProblems(without), ["entry 0 (a.md: A name has) of the class plugin names no repository"]);
  const coded = repository(t, { "docs/spec/a.md": "A name has 1 to 40 code points.\n", "docs/spec/text-limits.json": { limits: [TITLE] } });
  assert.deepEqual(inventoryProblems(coded), ["a.md:1 states the text limit 40 in code points, not in characters"]);
});

test("an entry of an unknown class or a platform entry without a unit fails the inventory", (t) => {
  const root = repository(t, { "docs/spec/a.md": SPEC, "docs/spec/text-limits.json": { limits: [{ ...NAME, class: "other" }, { ...PATH, unit: undefined }] } });
  assert.deepEqual(inventoryProblems(root), [
    "entry 0 (a.md: A name has) has the class other, not one of observed, ascii, platform, text, plugin",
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

test("a host whose replay has several files runs a case in any of them", (t) => {
  const replays = { page: ["packages/page/test/manifests.test.mjs", "packages/page/test/text-limits.test.mjs"] };
  const root = repository(t, {
    "docs/spec/a.md": SPEC, "docs/spec/text-limits.json": { limits: [NAME, PATH], replays },
    "docs/spec/cases/text-lengths.json": CASES, "packages/page/test/manifests.test.mjs": "const table = {};",
    "packages/page/test/text-limits.test.mjs": 'const targets = { "group.name": run };',
  });
  assert.deepEqual(coverageProblems(root), []);
  writeFileSync(join(root, "packages/page/test/text-limits.test.mjs"), "const targets = {};");
  assert.deepEqual(coverageProblems(root), [
    "a.md: A name has, 40: the replay of page (packages/page/test/manifests.test.mjs, packages/page/test/text-limits.test.mjs) does not run the case group.name",
  ]);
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

const MAKER = { spec: "a.md", where: "A name has", number: 40, class: "text", manifest: { cases: ["top.name"], hosts: ["sdk"] } };
const MANIFEST_REPLAY = { sdk: "packages/sdk/test/manifests.test.mjs" };
const MANIFESTS = (cases) => ({ cases });
const WIDE_CASES = [
  { id: "top.name-wide-40", manifest: { name: "\u{1F600}".repeat(40) }, accepted: true },
  { id: "top.name-wide-41", manifest: { name: "\u{1F600}".repeat(41) }, error: "name must be 1 to 40 characters" },
];

test("a limit of the manifest readers whose wide cases each named host replays passes the coverage", (t) => {
  const root = repository(t, {
    "docs/spec/a.md": SPEC, "docs/spec/text-limits.json": { limits: [MAKER, PATH], replays: MANIFEST_REPLAY },
    "docs/spec/cases/manifest-validation.json": MANIFESTS(WIDE_CASES),
    "packages/sdk/test/manifests.test.mjs": 'const table = read("docs/spec/cases/manifest-validation.json");',
  });
  assert.deepEqual(coverageProblems(root), []);
});

test("a limit of the manifest readers without its wide cases or without the replay of a host fails the coverage", (t) => {
  const root = repository(t, {
    "docs/spec/a.md": SPEC,
    "docs/spec/text-limits.json": {
      limits: [MAKER, { ...MAKER, where: "A title has", manifest: { cases: ["top.title"], hosts: ["sdk", "go"] } }, { ...MAKER, where: "A mark has", manifest: { cases: ["top.mark"] } }],
      replays: MANIFEST_REPLAY,
    },
    "docs/spec/cases/manifest-validation.json": MANIFESTS([
      ...WIDE_CASES,
      { id: "top.title-wide-40", manifest: { title: "a".repeat(40) }, accepted: true },
      { id: "top.mark-wide-40", manifest: { mark: "\u{1F600}".repeat(40) }, error: "mark must be 1 to 40 characters" },
      { id: "top.mark-wide-41", manifest: { mark: "\u{1F600}".repeat(41) }, accepted: true },
    ]),
    "packages/sdk/test/manifests.test.mjs": "const table = {};",
  });
  assert.deepEqual(coverageProblems(root), [
    "a.md: A name has, 40: the replay of sdk (packages/sdk/test/manifests.test.mjs) does not run docs/spec/cases/manifest-validation.json",
    "a.md: A title has, 40: the case top.title-wide-40 of docs/spec/cases/manifest-validation.json has no character outside the basic multilingual plane",
    "a.md: A title has, 40 has no case top.title-wide-41 of docs/spec/cases/manifest-validation.json",
    "a.md: A title has, 40: the replay of sdk (packages/sdk/test/manifests.test.mjs) does not run docs/spec/cases/manifest-validation.json",
    "a.md: A title has, 40 names the host go, which has no replay in docs/spec/text-limits.json",
    "a.md: A mark has, 40: the case top.mark-wide-40 of docs/spec/cases/manifest-validation.json is not accepted",
    "a.md: A mark has, 40: the case top.mark-wide-41 of docs/spec/cases/manifest-validation.json is not refused",
  ]);
});

const NOTICE = "| `text` | 0 to 1024 characters |\n";
const NOTICE_TEXT = { spec: "notices.md", where: "| `text` | 0 to", number: 1024, class: "text", case: "notice.text" };
const OF_NOTICE = { spec: "a.md", where: "the limit of a notice,", number: 1024, class: "text", case: "refusals", of: { spec: "notices.md", case: "notice.text" } };

test("a limit that links the limit whose number it restates passes the sources", (t) => {
  const root = repository(t, {
    "docs/spec/notices.md": NOTICE,
    "docs/spec/a.md": "A refusal is cut to the limit of a notice, 1024 characters ([notices](notices.md#notices)); it ends with an ellipsis.\n",
    "docs/spec/text-limits.json": { limits: [NOTICE_TEXT, OF_NOTICE] },
  });
  assert.deepEqual(sourceProblems(root), []);
});

test("a limit that restates another without a link in its clause, or with another number, fails the sources", (t) => {
  const root = repository(t, {
    "docs/spec/notices.md": NOTICE,
    "docs/spec/a.md": "See [notices](notices.md#notices). A refusal is cut to the limit of a notice, 1024 characters; the limit of a notice, 1000 characters; the limit of a notice, 1024 characters.\n",
    "docs/spec/text-limits.json": { limits: [NOTICE_TEXT, OF_NOTICE, { ...OF_NOTICE, number: 1000 }, { ...OF_NOTICE, of: { spec: "notices.md", case: "notice.title" } }] },
  });
  assert.deepEqual(sourceProblems(root), [
    "a.md:1 restates 1024 of notices.md notice.text without a link to notices.md in its clause",
    "a.md: the limit of a notice,, 1000 restates notices.md notice.text, which is 1024",
    "a.md:1 restates 1000 of notices.md notice.text without a link to notices.md in its clause",
    "a.md: the limit of a notice,, 1024 takes its number from notices.md notice.title, which the list does not hold",
    "a.md:1 restates 1024 of notices.md notice.title without a link to notices.md in its clause",
  ]);
});

test("a limit that restates a limit of its own file links its section", (t) => {
  const root = repository(t, {
    "docs/spec/notices.md": `${NOTICE}The text of an error line is cut to 1024 characters ([fields](#fields)).\n`,
    "docs/spec/text-limits.json": { limits: [NOTICE_TEXT, { ...NOTICE_TEXT, where: "error line is cut to", case: "errorLines", of: { spec: "notices.md", case: "notice.text" } }] },
  });
  assert.deepEqual(sourceProblems(root), []);
});

test("a count of UTF-16 code units or the maxLength of a field fails the units, unless a comment marks its platform unit", (t) => {
  const root = repository(t, {
    "packages/plugin-api/a.js": "if (ready) fail();\ninput.maxLength = 40;\nif (input.maxLength === 40) {}\n",
    "packages/workbench-mygo/src/a.go": "n := len(utf16.Encode([]rune(text)))\n// platform unit: UTF-16, the offsets of an input method.\nunits := len(utf16.Encode([]rune(text)))\n",
    "packages/workbench-mygo/src/a_test.go": "n := len(utf16.Encode([]rune(text)))\n",
    "packages/workbench-gpuikit/src/a.rs": "let n = text.encode_utf16().count();\n",
    "packages/sok/go/src/a.go": "if utf16Length(text) > 40 {}\n",
    "packages/other/a.rs": "let n = text.encode_utf16().count();\n",
    "packages/sok/rust/src/platform/windows/a.rs": "let wide: Vec<u16> = name.encode_utf16().collect();\n",
  });
  const files = ["packages/plugin-api/a.js", "packages/workbench-mygo/src/a.go", "packages/workbench-mygo/src/a_test.go", "packages/workbench-gpuikit/src/a.rs", "packages/sok/go/src/a.go", "packages/other/a.rs", "packages/sok/rust/src/platform/windows/a.rs"];
  assert.deepEqual(unitProblems(root, files), [
    "packages/plugin-api/a.js:2 counts UTF-16 code units, not characters: input.maxLength = 40;",
    "packages/workbench-mygo/src/a.go:1 counts UTF-16 code units, not characters: n := len(utf16.Encode([]rune(text)))",
    "packages/workbench-gpuikit/src/a.rs:1 counts UTF-16 code units, not characters: let n = text.encode_utf16().count();",
    "packages/sok/go/src/a.go:1 counts UTF-16 code units, not characters: if utf16Length(text) > 40 {}",
  ]);
});

// The length of a JavaScript string counts UTF-16 code units, so a .length compared with a limit, a maxLength or a number of two
// digits or more counts a text in them; the count of a list of items, characters spread from a text among them, carries the mark.
test("a .length of JavaScript compared with a limit fails the units, unless it is spread or a comment marks a count of items", (t) => {
  const root = repository(t, {
    "packages/plugin-api/a.js": [
      "if (text.length > 40) fail();",
      "if (item.label.length > SETTING_LABEL_MAX) fail();",
      "if (value.length > declaration.maxLength) fail();",
      "if (TITLE_LIMIT < title.length) fail();",
      "if ([...text].length > 40) fail();",
      "if (list.length > 2) fail();",
      "// counts items: the args of a program.",
      "if (args.length > SLOTS_MAX) fail();",
      "if (text.length === 0) fail();",
      "",
    ].join("\n"),
    "packages/workbench-mygo/src/a.go": "if len(text.length) > 40 {}\n",
  });
  assert.deepEqual(unitProblems(root, ["packages/plugin-api/a.js", "packages/workbench-mygo/src/a.go"]), [
    "packages/plugin-api/a.js:1 counts UTF-16 code units, not characters: if (text.length > 40) fail();",
    "packages/plugin-api/a.js:2 counts UTF-16 code units, not characters: if (item.label.length > SETTING_LABEL_MAX) fail();",
    "packages/plugin-api/a.js:3 counts UTF-16 code units, not characters: if (value.length > declaration.maxLength) fail();",
    "packages/plugin-api/a.js:4 counts UTF-16 code units, not characters: if (TITLE_LIMIT < title.length) fail();",
  ]);
});

// F2048: the list holds every limit sentence of the specification of this repository, and each text limit has a shared case that each
// host that holds the limit replays (docs/spec/text-limits.md).
// The pre-commit hook runs the check with --units, so a commit that counts a text in UTF-16 code units without the mark fails.
test("the check with --units runs the units of the tracked sources with the inventory", (t) => {
  const root = mkdtempSync(join(tmpdir(), "text-limits-units-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  mkdirSync(join(root, "docs/spec"), { recursive: true });
  mkdirSync(join(root, "packages/workbench"), { recursive: true });
  writeFileSync(join(root, "docs/spec/text-limits.json"), JSON.stringify({ limits: [] }));
  writeFileSync(join(root, "packages/workbench/field.js"), "input.maxLength = 40;\n");
  execFileSync("git", ["init", "-q"], { cwd: root });
  execFileSync("git", ["add", "."], { cwd: root });
  const script = fileURLToPath(new URL("../check-text-limits.mjs", import.meta.url));
  assert.equal(spawnSync(process.execPath, [script, root], { encoding: "utf8" }).status, 0, "the inventory alone reads the sources");
  const done = spawnSync(process.execPath, [script, root, "--units"], { encoding: "utf8" });
  assert.equal(done.status, 1, `the check with --units ended with ${done.status}: ${done.stdout}${done.stderr}`);
  assert.match(done.stderr, /packages\/workbench\/field\.js:1 counts UTF-16 code units, not characters/);
});

test("every limit sentence of the specification has its entry", () => {
  assert.deepEqual(inventoryProblems(ROOT), []);
});

// The coverage holds over the whole list, so it also needs every limit sentence in the list.
test("every text limit of the specification has a case that each of its hosts replays", () => {
  assert.deepEqual([...inventoryProblems(ROOT), ...coverageProblems(ROOT)], []);
});

// The limits that restate the limit of the title or the text of a notice link it (#F2048).
test("every limit that restates another limit links it and has its number", () => {
  assert.deepEqual(sourceProblems(ROOT), []);
});

// F2063: no source of a workbench, of the plugin SDK or of sok counts a text limit in UTF-16 code units; a platform unit is marked.
test("no source counts a text in UTF-16 code units without the mark of a platform unit", () => {
  assert.deepEqual(unitProblems(ROOT, trackedFiles(ROOT)), []);
});
