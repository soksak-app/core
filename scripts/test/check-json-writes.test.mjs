import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

import { directJsonWrites, jsonFloatMembers } from "../check-json-writes.mjs";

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

test("a serde_json write or conversion of Rust product code outside json_write.rs is a finding, and a test and a read are not", () => {
  assert.deepEqual(scan({
    "packages/host/rust/src/a.rs": [
      "let text = serde_json::to_string(&value)?;",
      "let bytes = serde_json::to_vec_pretty(&value)?;",
      "serde_json::to_writer(&mut out, &value)?;",
      "let value = serde_json::to_value(rect)?;",
      "let value: Value = serde_json::from_str(&text)?;",
      "// serde_json::to_string(&value) writes NaN as null.",
    ].join("\n"),
    "packages/host/rust/src/json_write.rs": "serde_json::to_vec(value)\n",
    "packages/host/rust/src/a_test.rs": "serde_json::to_vec(&value).unwrap();\n",
    "packages/sok/rust/src/b.rs": "serde_json::to_vec(&value)?;\n",
    "packages/sok/rust/src/json_write.rs": "serde_json::to_vec(value)\n",
    "packages/sok/rust/tests/b_test.rs": "serde_json::to_vec(&value).unwrap();\n",
    "packages/workbench-gpuikit/src/c.rs": "let value = serde_json::to_value(&next)?;\n",
    "packages/workbench-gpuikit/tests/c_test.rs": "serde_json::to_string(&value).unwrap();\n",
    "packages/host/gpuikit/src/d.rs": "serde_json::to_string(name)?;\n",
    "packages/host/tauriv2/src/e.rs": "serde_json::to_value(reply.clock)?;\n",
  }), [
    "packages/host/rust/src/a.rs:1", "packages/host/rust/src/a.rs:2", "packages/host/rust/src/a.rs:3", "packages/host/rust/src/a.rs:4",
    "packages/sok/rust/src/b.rs:1", "packages/workbench-gpuikit/src/c.rs:1", "packages/host/gpuikit/src/d.rs:1",
    "packages/host/tauriv2/src/e.rs:1",
  ]);
});

const floats = (files) => jsonFloatMembers(Object.keys(files), (file) => files[file]).map((line) => line.split(": ")[0]);

test("a json! member that makes a float without json_number is a finding, and a literal, an integer cast and a test are not", () => {
  assert.deepEqual(floats({
    "packages/workbench-gpuikit/src/a.rs": [
      'let a = json!({"x": f64::from(f32::from(bounds.origin.x))});',
      'let b = json!({"x": json_number("x", f64::from(f32::from(bounds.origin.x)))?, "w": 0.});',
      "let c = json!({",
      '    "id": id,',
      '    "ms": clock.elapsed().as_secs_f64() * 1000.0,',
      "});",
      'let d = json!({"x": place - hit / 2.0});',
      'let e = json!({"asked": ((plan.times * 2) as f64 * plan.ms).round() as u64});',
      'let f = json!([f32::from(plane.width), 1]);',
      '// json!({"x": f64::from(x)}) turns NaN into null.',
      'let g = json!({"x": x as f64 / scale});',
    ].join("\n"),
    "packages/host/rust/src/json_write.rs": 'json!({"x": f64::from(x)})\n',
    "packages/host/rust/src/a_test.rs": 'json!({"x": f64::from(x)})\n',
    "packages/workbench-gpuikit/tests/b_test.rs": 'json!({"x": 1.5 * 2.0})\n',
  }), [
    "packages/workbench-gpuikit/src/a.rs:1", "packages/workbench-gpuikit/src/a.rs:5", "packages/workbench-gpuikit/src/a.rs:7",
    "packages/workbench-gpuikit/src/a.rs:9", "packages/workbench-gpuikit/src/a.rs:11",
  ]);
});

test("the product code builds no json! float without json_number", () => {
  const files = execFileSync("git", ["ls-files"], { cwd: ROOT, encoding: "utf8" }).split("\n").filter(Boolean);
  assert.deepEqual(jsonFloatMembers(files, (file) => readFileSync(join(ROOT, file), "utf8")), []);
});

test("the product code writes JSON only through the refusing writer of its language", () => {
  const files = execFileSync("git", ["ls-files"], { cwd: ROOT, encoding: "utf8" }).split("\n").filter(Boolean);
  assert.deepEqual(directJsonWrites(files, (file) => readFileSync(join(ROOT, file), "utf8")), []);
});
