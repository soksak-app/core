import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

import { directJsonWrites } from "../check-json-writes.mjs";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "../..");
const scan = (files) => directJsonWrites(Object.keys(files), (file) => files[file]).map((line) => line.split(": ")[0]);

test("a darwin NSJSONSerialization write outside json_write.m is a finding, and a read, a comment and a test are not", () => {
  assert.deepEqual(scan({
    "packages/native/src/platform/darwin/a.m": [
      "NSData *d = [NSJSONSerialization dataWithJSONObject:v options:0 error:NULL];",
      "// [NSJSONSerialization dataWithJSONObject:v options:0 error:NULL] raises for NaN.",
      "id parsed = [NSJSONSerialization JSONObjectWithData:d options:0 error:NULL];",
      "[NSJSONSerialization writeJSONObject:v toStream:s options:0 error:NULL];",
    ].join("\n"),
    "packages/native/src/platform/darwin/json_write.m": "NSData *d = [NSJSONSerialization dataWithJSONObject:v options:0 error:&e];\n",
    "packages/native/tests/platform/darwin/a_test.m": "NSData *d = [NSJSONSerialization dataWithJSONObject:v options:0 error:NULL];\n",
  }), ["packages/native/src/platform/darwin/a.m:1", "packages/native/src/platform/darwin/a.m:4"]);
});

test("the product code writes JSON only through the refusing writer of its language", () => {
  const files = execFileSync("git", ["ls-files"], { cwd: ROOT, encoding: "utf8" }).split("\n").filter(Boolean);
  assert.deepEqual(directJsonWrites(files, (file) => readFileSync(join(ROOT, file), "utf8")), []);
});
