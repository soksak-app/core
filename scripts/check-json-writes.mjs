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

/** A declared float type: f32 or f64, by reference or in an Option. json! turns NaN, Infinity and -Infinity of such a value into
 * `null` while it builds the value, before any writer walks it, so a member holds Finite of json_write.rs, made where the number
 * entered the system, or takes the number through json_number, which refuses it with its path. */
const FLOAT_TYPE = /^&?(?:mut\s+)?(?:Option<\s*)?f(?:32|64)\s*>?$/;

/** A float named by its type inside a member: a conversion to f32 or f64, a cast to them, or a float duration. */
const FLOAT_NAMED = /\b(?:f32|f64)\b|\.as_secs_f(?:32|64)\s*\(/;

/** Arithmetic with a float literal: `place - 0.5`, `2.0 * w`. A float literal alone, such as `"x": 0.`, is finite. */
const FLOAT_ARITHMETIC = /[\w)\]]\s*[-+*\/]\s*\d+\.\d*(?![\w.])|(?<![\w.])\d+\.\d*\s*[-+*\/]\s*[\w(]/;

/** The type that bindingsAt gives a closure whose body is a float, so a call of it is a float. */
const FLOAT_CLOSURE = "fn -> f64";

/** A call whose text holds no float of the built value: json_number(...) and Finite::at(...), which refuse the number with its path. */
const SETTLED = [/\bjson_number\s*\(/g, /\bFinite::at\s*\(/g];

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

/** The field types of every struct of the files: struct name -> field name -> the declared types, one for each struct of that name
 * that declares the field, since structs of one name in several files are told apart only by a type checker. */
function structFields(sources) {
  const structs = new Map();
  for (const source of sources) {
    for (const item of source.matchAll(/\bstruct\s+(\w+)[^{;(]*\{([^}]*)\}/g)) {
      const fields = structs.get(item[1]) ?? new Map();
      for (const field of item[2].matchAll(/(?:pub(?:\([^)]*\))?\s+)?(\w+)\s*:\s*([^,\n]+)/g)) {
        fields.set(field[1], [...(fields.get(field[1]) ?? []), field[2].trim()]);
      }
      structs.set(item[1], fields);
    }
  }
  return structs;
}

/** The float that a call of name returns, in every declaration of that name in the sources: a float type, or, when `?` unwraps
 * the call, a Result of a float. */
function returnTypes(sources) {
  const returns = new Map();
  for (const source of sources) {
    for (const item of source.matchAll(/\bfn\s+(\w+)\s*(?:<[^>{]*>)?\s*\(/g)) {
      const open = item.index + item[0].length - 1;
      const after = source.slice(open + balanced(source, open).length);
      const type = /^\s*(?:->\s*([^{;]+?))?\s*(?:\bwhere\b[^{;]*)?[{;]/.exec(after);
      returns.set(item[1], [...(returns.get(item[1]) ?? []), type?.[1]?.trim() ?? "()"]);
    }
  }
  return (name, unwrapped) => {
    const types = (returns.get(name) ?? []).map((type) => (unwrapped ? FLOAT_RESULT.exec(type)?.[1] ?? type : type));
    return types.length > 0 && types.every((type) => FLOAT_TYPE.test(type)) ? types[0] : undefined;
  };
}

/** A Result of a float, whose `?` gives the float. */
const FLOAT_RESULT = /^Result<\s*(f(?:32|64))\s*,/;

/** The float type of types when every one of them is that float type, or undefined. */
const floatOf = (types) => (types.length > 0 && types.every((type) => FLOAT_TYPE.test(type)) ? types[0] : types.length === 1 ? types[0] : undefined);

/** The type of a field read where the struct of the receiver is unknown: the field's type when every struct that declares a field of
 * that name declares the same float type, or undefined. */
function fieldTypeByName(structs) {
  const named = new Map();
  for (const fields of structs.values()) {
    for (const [name, types] of fields) named.set(name, [...(named.get(name) ?? []), ...types]);
  }
  return (name) => {
    const types = named.get(name) ?? [];
    return types.length > 0 && types.every((type) => FLOAT_TYPE.test(type)) ? types[0] : undefined;
  };
}

/** The body of the closure that value, the text of a let from start in scope, binds, or undefined for no closure. A block body is
 * read to its matching `}` in scope, past the `;` that ends value. */
function closureBody(scope, start, value) {
  const head = /^\s*(?:move\s+)?\|[^|]*\|\s*(?:->\s*[^{]*)?/.exec(value);
  if (!head) return undefined;
  if (value[head[0].length] !== "{") return value.slice(head[0].length);
  const open = start + head[0].length;
  let depth = 0;
  for (let i = open; i < scope.length; i++) {
    if (scope[i] === "{") depth++;
    else if (scope[i] === "}" && --depth === 0) {
      return unsettled(scope.slice(open, i + 1)).replace(/"(?:[^"\\]|\\.)*"/g, (text) => " ".repeat(text.length));
    }
  }
  return value.slice(head[0].length);
}

/** The value a closure body returns: a block's text after its last `;` at the top level of the block, else the whole body. */
function tailOf(body) {
  const block = body.trim();
  if (!block.startsWith("{")) return body;
  let depth = 0;
  let last = 0;
  for (let i = 0; i < block.length; i++) {
    if ("({[".includes(block[i])) depth++;
    else if (")}]".includes(block[i])) depth--;
    else if (block[i] === ";" && depth === 1) last = i + 1;
  }
  return last > 0 ? block.slice(last) : block;
}

/** The declared types of the bindings and parameters of the function that holds offset: `name: Type`, and `let name = ...` whose
 * value holds a float as floatMember finds one (a float type named, arithmetic with a float literal, a float binding or field, a call
 * of a float closure); a closure whose body holds one is a float closure. `self` is the type of the enclosing impl. */
function bindingsAt(source, offset, structs, byName, returns) {
  const fn = source.lastIndexOf("fn ", offset);
  const scope = source.slice(Math.max(0, fn), offset);
  const bindings = new Map();
  const impl = [...source.slice(0, offset).matchAll(/\bimpl\b(?:<[^>]*>)?\s+(?:[\w:<>, ]+\s+for\s+)?(\w+)/g)].pop();
  if (impl) bindings.set("self", impl[1]);
  for (const declared of scope.matchAll(/\b(\w+)\s*:\s*(&?\s*(?:mut\s+)?[\w:]+(?:<[^<>]*>)?)/g)) bindings.set(declared[1], declared[2].trim());
  for (const bound of scope.matchAll(/\blet\s+(?:mut\s+)?(\w+)\s*=\s*([^;]*);/g)) {
    const value = unsettled(bound[2]).replace(/"(?:[^"\\]|\\.)*"/g, (text) => " ".repeat(text.length));
    const closure = closureBody(scope, bound.index + bound[0].length - bound[2].length - 1, value);
    const literal = /^\s*([A-Z]\w*)\s*\{/.exec(value);
    const floats = floatMember(closure !== undefined ? tailOf(closure) : value, bindings, structs, byName, returns) !== undefined;
    if (literal) bindings.set(bound[1], literal[1]);
    else if (floats) bindings.set(bound[1], closure !== undefined ? FLOAT_CLOSURE : "f64");
    else bindings.delete(bound[1]);
  }
  for (const bound of scope.matchAll(/\blet\s+(?:Some|Ok)\s*\(\s*(?:ref\s+)?(?:mut\s+)?(\w+)\s*\)\s*=\s*([^;{]*?)\s*(?:\belse\b|[{;])/g)) {
    const value = unsettled(bound[2]).replace(/"(?:[^"\\]|\\.)*"/g, (text) => " ".repeat(text.length));
    if (floatMember(value, bindings, structs, byName, returns) !== undefined) bindings.set(bound[1], "f64");
    else bindings.delete(bound[1]);
  }
  return bindings;
}

/** The member of body whose declared type is a float, or a float named by its type, or undefined. */
function floatMember(body, bindings, structs, byName, returns = () => undefined) {
  if (FLOAT_NAMED.test(body)) return FLOAT_NAMED.exec(body);
  if (FLOAT_ARITHMETIC.test(body)) return FLOAT_ARITHMETIC.exec(body);
  for (const call of body.matchAll(/(?<![\w.:])([a-z_]\w*)\s*\(/g)) {
    if (bindings.get(call[1]) === FLOAT_CLOSURE) return call;
  }
  for (const call of body.matchAll(/(?<!\w)([a-z_]\w*)\s*(?:::\s*<[^>]*>\s*)?\(/g)) {
    const open = call.index + call[0].length - 1;
    const unwrapped = body[open + balanced(body, open).length] === "?";
    if (!bindings.has(call[1]) && returns(call[1], unwrapped) !== undefined) return call;
  }
  for (const path of body.matchAll(/(?<![\w.:])([a-z_]\w*)((?:\.[a-z_]\w*)*)(?![\w(!:]|\s*[(!]|\s*::)/g)) {
    const [head, ...fields] = [path[1], ...(path[2] ? path[2].slice(1).split(".") : [])];
    let type = bindings.get(head);
    if (fields.length === 0) {
      if (FLOAT_TYPE.test(type ?? "")) return path;
      continue;
    }
    for (const field of fields) {
      const struct = structs.get((type ?? "").replace(/^&\s*(?:mut\s+)?/, ""));
      type = struct ? floatOf(struct.get(field) ?? []) : byName(field);
    }
    if (FLOAT_TYPE.test(type ?? "")) return path;
  }
  return undefined;
}

/** The json! members of Rust product code that hold a value declared f32 or f64, one finding `<file>:<line>: ...` each. */
export function jsonFloatMembers(files, read) {
  const findings = [];
  const product = files.filter((file) => !EXCLUDED.test(file) && RUST_FILES.test(file) && !/(^|\/)json_write\.rs$/.test(file));
  const sources = new Map(product.map((file) => [file, read(file).split("\n").map(codeOf).join("\n")]));
  const structs = structFields(sources.values());
  const byName = fieldTypeByName(structs);
  const returns = returnTypes(sources.values());
  for (const [file, source] of sources) {
    for (const macro of source.matchAll(/\bjson!\s*\(/g)) {
      const open = macro.index + macro[0].length - 1;
      const body = unsettled(balanced(source, open)).replace(/"(?:[^"\\]|\\.)*"/g, (text) => " ".repeat(text.length));
      const float = floatMember(body, bindingsAt(source, open, structs, byName, returns), structs, byName, returns);
      if (!float) continue;
      const line = source.slice(0, open + float.index).split("\n").length;
      findings.push(`${file}:${line}: a json! member holds a value declared f32 or f64; make it Finite of json_write.rs where the number enters, or take it through json_number, which refuses a number JSON cannot carry with its path`);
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
