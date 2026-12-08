import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { dirname, join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

import { markerErrors } from "@soksak/kit/events";
import { findFallbacks, listFallbacks } from "../check-fallbacks.mjs";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "../..");
const scan = (files) => findFallbacks(Object.keys(files), (file) => files[file]);

test("defaults and discarded errors without a stated reason are found in product code", () => {
  const found = scan({
    "packages/a/a.js": "const x = y ?? 0;\nconst z = w || \"\";\nf?.();\ntry { g(); } catch {}\np.catch(() => {});\np.catch((error) => {});\np.catch((error) => undefined);\np.catch(\n  (error) => {\n  },\n);\n",
    "packages/a/component.tsx": "const props = input ?? {};",
    "packages/a/component.jsx": "const props = input ?? {};",
    "packages/a/module.cjs": "callback?.();",
    "packages/a/module.mjs": "callback?.();",
    "packages/a/module.mts": "const value = input ?? 0;",
    "packages/a/module.cts": "const value = input ?? 0;",
    "packages/host/b/src/b.rs": "let _ = send();\nlet v = x.unwrap_or(0);\nx.ok();\n",
    "packages/host/c/src/c.go": "_ = file.Close()\nv, _ := strconv.Atoi(s)\nfunc closeIt() { _ = err }\n_, done := look(p)\nfor _, v := range xs {\n_, b, c = three()\n_, ok := m[k]\n_, ok := v.(T)\nif _, ok = <-ch; ok {\n_, err := f()\n",
    "packages/native/src/platform/darwin/d.m": "@try { f(); } @catch (NSException *e) {}\n",
  });
  assert.deepEqual(found.map((item) => `${item.file}:${item.line} ${item.pattern}`), [
    "packages/a/a.js:1 nullish default", "packages/a/a.js:2 or default", "packages/a/a.js:3 optional call",
    "packages/a/a.js:4 empty catch", "packages/a/a.js:5 swallowing catch", "packages/a/a.js:6 swallowing catch",
    "packages/a/a.js:7 swallowing catch", "packages/a/a.js:8 swallowing catch",
    "packages/a/component.tsx:1 nullish default", "packages/a/component.jsx:1 nullish default",
    "packages/a/module.cjs:1 optional call", "packages/a/module.mjs:1 optional call",
    "packages/a/module.mts:1 nullish default", "packages/a/module.cts:1 nullish default",
    "packages/host/b/src/b.rs:1 discarded result", "packages/host/b/src/b.rs:2 defaulting unwrap", "packages/host/b/src/b.rs:3 discarded error",
    "packages/host/c/src/c.go:1 discarded error", "packages/host/c/src/c.go:2 ignored second result", "packages/host/c/src/c.go:3 discarded error",
    "packages/host/c/src/c.go:4 ignored leading result", "packages/host/c/src/c.go:6 ignored leading result",
    "packages/native/src/platform/darwin/d.m:1 caught exception",
  ]);
});

test("a reason on the line or in the comment block above accepts a default", () => {
  assert.deepEqual(scan({
    "packages/a/a.js": [
      "// silent: a missing listener means nobody asked for the notification.",
      "notify?.();",
      "const size = options.size ?? 13; // default: the specification fixes the font size at 13.",
      "// default: an absent width means the declared minimum.",
      "// (continued comment)",
      "const w = card.width ?? min;",
    ].join("\n"),
  }), []);
});

test("the audit lists justified and unjustified defaults with their locations and reasons", () => {
  const listed = listFallbacks(["packages/a/a.js"], () => [
    "const width = card.width ?? 120; // default: the public layout contract starts at 120 points.",
    "const callback = readCallback() || fallbackCallback;",
    "selected = readSelected() || defaultSelection;",
    "const parsed = parseInput() || defaultValue;",
    "return readValue() || emptyValue;",
    "const multiline = readValue()\n  || multilineFallback;",
    "configure(readValue() || null);",
    "configure(readValue() || configuredDefault);",
    "value ??= declaredDefault;",
    "value ||= declaredDefault;",
  ].join("\n"));
  assert.deepEqual(listed.map(({ line, pattern, reason }) => ({ line, pattern, reason })), [
    { line: 1, pattern: "nullish default", reason: "default: the public layout contract starts at 120 points." },
    { line: 2, pattern: "or default", reason: null },
    { line: 3, pattern: "or default", reason: null },
    { line: 4, pattern: "or default", reason: null },
    { line: 5, pattern: "or default", reason: null },
    { line: 7, pattern: "or default", reason: null },
    { line: 8, pattern: "or default", reason: null },
    { line: 9, pattern: "or default", reason: null },
    { line: 10, pattern: "nullish assignment", reason: null },
    { line: 11, pattern: "or assignment", reason: null },
  ]);
  assert.deepEqual(findFallbacks(["packages/a/a.js"], () => [
    "const width = card.width ?? 120; // default: the public layout contract starts at 120 points.",
    "const callback = readCallback() || fallbackCallback;",
    "selected = readSelected() || defaultSelection;",
    "const parsed = parseInput() || defaultValue;",
    "return readValue() || emptyValue;",
    "const multiline = readValue()\n  || multilineFallback;",
    "configure(readValue() || null);",
    "configure(readValue() || configuredDefault);",
    "value ??= declaredDefault;",
    "value ||= declaredDefault;",
  ].join("\n")).map(({ line }) => line), [2, 3, 4, 5, 7, 8, 9, 10, 11]);
});

test("ordinary boolean OR conditions are not value fallbacks", () => {
  assert.deepEqual(scan({
    "packages/a/a.js": [
      "if (width < minimum || width > maximum) reject();",
      "const isAhead = side === 'left' || side === 'top';",
      "const aside = (id) => isPlace(id) || isRailId(id);",
      "return !!card && (!!fillOf(id) || soleSlots(card) !== null);",
      "const callback = readCallback() || fallbackCallback;",
      "button.textContent = entry.title || entry.url;",
      "return this.cards.has(id) || this.boxes.has(id);",
      "const listed = names.includes(id) || extra.includes(id);",
    ].join("\n"),
  }).map(({ line, pattern }) => `${line} ${pattern}`), ["5 or default", "6 or default"]);
});

test("a || in the text of a string is not an operator, and a || in a template part is", () => {
  assert.deepEqual(scan({
    "packages/a/a.js": [
      "const SEPARATOR = \" || \";",
      "const quoted = 'a || b';",
      "const escaped = \"\\\" || \";",
      "const shown = `${left || right}`;",
      "const label = `a || b`;",
      "const nested = `${pick({ a: 1 }) || other} || text`;",
    ].join("\n"),
  }).map(({ line, pattern }) => `${line} ${pattern}`), ["4 or default", "6 or default"]);
});

test("a short or missing reason does not accept a default", () => {
  const found = scan({ "packages/a/a.js": "// default: 그냥\nconst x = y ?? 0;\n// 다른 설명\nconst z = y ?? 1;\n" });
  assert.deepEqual(found.map((item) => item.line), [2, 4]);
});

test("a reason marker of another form than `(default|silent): <reason>` is an error that names the file and line", () => {
  const forms = ["// 기본값: 명세의 글자 크기는 13이다.", "// Default: the specification fixes the size.", "// DEFAULT: the specification fixes the size.", "// Silent: nobody listens to this.", "// default - the specification fixes the size.", "/* fallback: the specification fixes the size. */", "// default:the specification fixes the size."];
  for (const form of forms) {
    const errors = markerErrors("packages/a/a.js", `const a = 1;\n${form}\nconst x = y ?? 0;\n`);
    assert.equal(errors.length, 1, form);
    assert.match(errors[0], /^packages\/a\/a\.js:2: reason marker /, form);
  }
  assert.deepEqual(markerErrors("packages/a/a.js", "// default: the specification fixes the size.\n// silent: nobody listens to this.\nconst x = 1; // default: fixed by the contract.\n"), []);
});

test("variable defaults and multiline empty catches are audited", () => {
  const found = scan({
    "packages/a/a.js": "const x = value || fallback;\ntry { run(); } catch (error) {\n  \n}\n",
  });
  assert.deepEqual(found.map((item) => `${item.line} ${item.pattern}`), ["1 or default", "2 empty catch"]);
});

test("tests, tools, and generated output are excluded while product frontend is scanned", () => {
  assert.deepEqual(scan({
    "packages/a/test/a.test.mjs": "const x = y ?? 0;",
    "packages/soksak/dist/index.js": "const x = y ?? 0;",
    "scripts/check.mjs": "const x = y ?? 0;",
    "packages/a/frontend/module.ts": "const x = y ?? 0;",
    "packages/a/types.d.mts": "const x = y ?? 0;",
    "e2e/app.mjs": "const x = y ?? 0;",
    "packages/host/b/tests/b_test.rs": "let _ = f();",
  }).map(({ file, line, pattern }) => `${file}:${line} ${pattern}`), ["packages/a/frontend/module.ts:1 nullish default"]);
});

test("the repository states a reason for every default and discarded error in product code", () => {
  const output = spawnSync(process.execPath, [join(ROOT, "scripts/check-fallbacks.mjs")], { encoding: "utf8" });
  assert.equal(output.status, 0, output.stderr);
});

test("the command lists repository candidates with locations and contract reasons", () => {
  const output = spawnSync(process.execPath, [join(ROOT, "scripts/check-fallbacks.mjs"), "--list"], { encoding: "utf8" });
  assert.equal(output.status, 0, output.stderr);
  assert.match(output.stdout, /packages\/host\/rust\/src\/exposure\.rs:\d+: defaulting unwrap \[reason=default:/);
  assert.match(output.stdout, /Fallback checks passed: \d+ occurrences listed; \d+ have a stated contract reason\./);

  const invalid = spawnSync(process.execPath, [join(ROOT, "scripts/check-fallbacks.mjs"), "--unknown"], { encoding: "utf8" });
  assert.equal(invalid.status, 2);
  assert.match(invalid.stderr, /usage: node scripts\/check-fallbacks\.mjs \[--list\]/);
});
