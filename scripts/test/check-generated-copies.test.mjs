import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import test from "node:test";
import { copyFindings } from "../check-generated-copies.mjs";

function withTree(files, run) {
  const root = mkdtempSync(join(tmpdir(), "generated-copies-test-"));
  try {
    for (const [path, text] of Object.entries(files)) {
      mkdirSync(join(root, dirname(path)), { recursive: true });
      writeFileSync(join(root, path), text);
    }
    run(root);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
}

test("a copy with the same bytes as its source has no finding", () => {
  withTree({ "src/a.json": "{}\n", "copy/a.json": "{}\n" }, (root) => {
    assert.deepEqual(copyFindings(root, [["src/a.json", "copy/a.json"]]), []);
  });
});

test("a copy that differs from its source is reported with both paths", () => {
  withTree({ "src/a.json": '{"k":1}\n', "copy/a.json": '{"k":0}\n' }, (root) => {
    assert.deepEqual(copyFindings(root, [["src/a.json", "copy/a.json"]]), [
      "copy/a.json: the tracked copy differs from its source src/a.json",
    ]);
  });
});

test("a missing copy is reported with its source", () => {
  withTree({ "src/a.json": "{}\n" }, (root) => {
    assert.deepEqual(copyFindings(root, [["src/a.json", "copy/a.json"]]), [
      "copy/a.json: the tracked copy is missing; its source is src/a.json",
    ]);
  });
});
