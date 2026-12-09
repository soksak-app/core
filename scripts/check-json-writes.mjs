#!/usr/bin/env node
// Finds the JSON writes of product code that bypass the refusing writer of their language (docs/spec/hosts.md#rules). A value that JSON
// cannot carry, such as NaN, Infinity or -Infinity, is refused with its path and never ends the process: on darwin NSJSONSerialization
// raises an exception for such a value, so every write of the native library goes through sp_json_data of json_write.h, and only
// json_write.m calls NSJSONSerialization to write.
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");

/** Test code, check tools and generated output are not product code. */
const EXCLUDED = /(^|\/)(test|tests|testing|bench|benchmark|dist|build|scripts|node_modules|fixtures)\/|_test\.(go|rs|m|c)$/;

/** Each rule: the files it reads, the files that own the direct write, the call it refuses elsewhere and the writer to use. */
export const RULES = [
  {
    name: "darwin",
    files: /\.(m|mm)$/,
    owners: /(^|\/)json_write\.m$/,
    call: /\bNSJSONSerialization\s+(?:dataWithJSONObject|writeJSONObject)\b/,
    writer: "sp_json_data of json_write.h",
  },
];

/** The code of a line without its `//` comment; a line inside a block comment has no code. */
const codeOf = (line) => (/^\s*(?:\/\/|\*|\/\*)/.test(line) ? "" : line.replace(/\/\/.*$/, ""));

/** The direct JSON writes of the files, one finding `<file>:<line>: ...` each, in file order. */
export function directJsonWrites(files, read) {
  const findings = [];
  for (const file of files) {
    if (EXCLUDED.test(file)) continue;
    for (const rule of RULES) {
      if (!rule.files.test(file) || rule.owners.test(file)) continue;
      const lines = read(file).split("\n");
      lines.forEach((line, index) => {
        if (rule.call.test(codeOf(line))) {
          findings.push(`${file}:${index + 1}: a direct JSON write; write through ${rule.writer}, which refuses a value JSON cannot carry with its path`);
        }
      });
    }
  }
  return findings;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const files = execFileSync("git", ["ls-files"], { cwd: ROOT, encoding: "utf8" }).split("\n").filter(Boolean);
  const findings = directJsonWrites(files, (file) => readFileSync(join(ROOT, file), "utf8"));
  for (const finding of findings) console.error(finding);
  if (findings.length > 0) {
    console.error(`${findings.length} direct JSON writes (docs/spec/hosts.md#rules)`);
    process.exit(1);
  }
  console.log("JSON write checks passed");
}
