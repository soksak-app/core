#!/usr/bin/env node
// Finds the JSON writes of product code that bypass the refusing writer of their language (docs/spec/hosts.md#rules). A value that JSON
// cannot carry, such as NaN, Infinity or -Infinity, is refused with its path and never ends the process: on darwin NSJSONSerialization
// raises an exception for such a value, so every write of the native library goes through sp_json_data of json_write.h, and only
// json_write.m calls NSJSONSerialization to write; serde_json writes such a number as `null`, so every write and conversion of the
// Rust product code, the libraries and the framework adapters alike, goes through json_write.rs of the command line library.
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
  {
    // serde_json writes a non-finite float as `null`, and to_value makes it `Value::Null`, so the writes and the conversions of
    // Rust product code go through json_write.rs of the command line library, which refuses such a number with its path.
    name: "Rust",
    files: /^(?:packages|apps)\/.*\.rs$/,
    owners: /(^|\/)json_write\.rs$/,
    call: /\bserde_json::(?:to_string|to_string_pretty|to_vec|to_vec_pretty|to_writer|to_writer_pretty|to_value)\s*\(/,
    writer: "write_json, write_json_string, write_json_pretty_string, write_json_to or json_value of json_write.rs",
  },
];

/** The Rust files whose json! members the float rule reads: the product code of every crate. */
const RUST_FILES = /^(?:packages|apps)\/.*\.rs$/;

/** A float a json! member makes: a conversion to f32 or f64, a float duration, or arithmetic with a float literal. json! turns NaN,
 * Infinity and -Infinity into `null` while it builds the value, before any writer walks it, so such a member takes its number
 * through json_number of json_write.rs, which refuses it with its path. */
const FLOAT = /\b(?:f32|f64)::from\s*\(|\bas\s+f(?:32|64)\b|\.as_secs_f(?:32|64)\s*\(|[-+*/]\s*\d+\.\d*(?![\w.])|(?<![\w.])\d+\.\d*\s*[-+*/](?![/*])/;

/** A call whose text holds no float of the built value: json_number(...), and a parenthesized float cast back to an integer. */
const SETTLED = [/\bjson_number\s*\(/g, /\((?=[^()]*(?:\([^()]*\)[^()]*)*\)(?:\.\w+\(\))*\s+as\s+[ui](?:8|16|32|64|128|size)\b)/g];

/** The text of source from the `(` at open to its matching `)`, or to the end. */
function balanced(source, open) {
  let depth = 0;
  for (let i = open; i < source.length; i++) {
    if (source[i] === "(") depth++;
    else if (source[i] === ")" && --depth === 0) return source.slice(open, i + 1);
  }
  return source.slice(open);
}

/** body without the calls of SETTLED: each is blanked to spaces, so the offsets of the rest keep their lines. */
function unsettled(body) {
  let text = body;
  for (const pattern of SETTLED) {
    for (const match of [...text.matchAll(pattern)]) {
      const open = text.indexOf("(", match.index);
      const call = balanced(text, open);
      text = text.slice(0, match.index) + text.slice(match.index, open + call.length).replace(/[^\n]/g, " ") + text.slice(open + call.length);
    }
  }
  return text;
}

/** The json! members of Rust product code that make a float without json_number, one finding `<file>:<line>: ...` each. */
export function jsonFloatMembers(files, read) {
  const findings = [];
  for (const file of files) {
    if (EXCLUDED.test(file) || !RUST_FILES.test(file) || /(^|\/)json_write\.rs$/.test(file)) continue;
    const source = read(file).split("\n").map(codeOf).join("\n");
    for (const macro of source.matchAll(/\bjson!\s*\(/g)) {
      const open = macro.index + macro[0].length - 1;
      const body = unsettled(balanced(source, open));
      const float = FLOAT.exec(body);
      if (!float) continue;
      const line = source.slice(0, open + float.index).split("\n").length;
      findings.push(`${file}:${line}: a json! member makes a float; take it through json_number of json_write.rs, which refuses a number JSON cannot carry with its path`);
    }
  }
  return findings;
}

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
  const read = (file) => readFileSync(join(ROOT, file), "utf8");
  const findings = [...directJsonWrites(files, read), ...jsonFloatMembers(files, read)];
  for (const finding of findings) console.error(finding);
  if (findings.length > 0) {
    console.error(`${findings.length} direct JSON writes and json! floats (docs/spec/hosts.md#rules)`);
    process.exit(1);
  }
  console.log("JSON write checks passed");
}
