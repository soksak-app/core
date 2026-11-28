// Checks that each page-wire case name is selected by one test scope only: a test, or the module scope of one test file
// (docs/spec/cases/page-wire/README.md). A case that two tests select records and replays the calls of both, so the failure of one
// test is a failure of the case of the other. The scope of a call is the title of the nearest test( call above it in its file.
//
// Every selectPageWire call is resolved to the case names that it can select. A literal name (double or single quotes), a template
// literal and a ternary of literals are read from the call. An argument that is a parameter of the enclosing top-level function is
// resolved through the literal arguments of every call of that function, so a helper that passes its name through selectPageWire is
// judged at each of its calls. An argument that is a variable of a for-of loop over a literal table, or over an inline table with
// entries(), is resolved through the rows of the table. A selection that no rule resolves fails the check, so no case name is missed.
import { readFileSync, readdirSync, statSync } from "node:fs";
import { dirname, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

// The first argument names the repository to check. default: without the argument, the repository is the parent folder of this script.
const root = process.argv[2] ?? fileURLToPath(new URL("..", import.meta.url));
const MAX_DEPTH = 8;
const FUNCTION = /^(?:export\s+)?(?:async\s+)?function\s+([A-Za-z_$][\w$]*)\s*\(([^)]*)\)/;
const ARROW = /^(?:export\s+)?const\s+([A-Za-z_$][\w$]*)\s*=\s*(?:async\s+)?\(([^)]*)\)\s*=>/;
const SELECT = /(?<![\w$])(?<!function\s)selectPageWire\(/g;
const LITERAL = /^(["'])([^"'\\]*)\1$/;
const TEMPLATE = /^`([^`\\]*)`$/;
const HOLE = /\$\{([A-Za-z_$][\w$]*)\}/g;
const TERNARY = /^(.*)\?\s*(["'][^"'\\]*["'])\s*:\s*(["'][^"'\\]*["'])$/;
const LOOP = /^\s*for \(const (.+?) of (.*)$/;
const IDENTIFIER = /^[A-Za-z_$][\w$]*$/;
const IMPORT = /import\s*\{([^}]*)\}\s*from\s*["']([^"']+)["']/g;

const sourceFiles = [];
const walk = (directory) => {
  for (const entry of readdirSync(directory)) {
    if (entry === "node_modules") continue;
    const path = join(directory, entry);
    if (statSync(path).isDirectory()) walk(path);
    else if (/\.(mjs|js)$/.test(entry)) sourceFiles.push(path);
  }
};
walk(join(root, "packages"));

// The parameters of a function by position: the name of an identifier parameter, or null for a destructured one.
const parameterNames = (list) => {
  const names = [];
  let depth = 0;
  let current = "";
  for (const ch of `${list},`) {
    if (ch === "," && depth === 0) {
      const match = current.trim().match(/^([A-Za-z_$][\w$]*)/);
      names.push(match === null ? null : match[1]);
      current = "";
      continue;
    }
    if ("([{".includes(ch)) depth += 1;
    if (")]}".includes(ch)) depth -= 1;
    current += ch;
  }
  return names;
};

// The arguments of a call whose open parenthesis ends before `start` on one line. A call that opens a block on the line returns its
// arguments with complete set to false: the last argument is then partial, and only the arguments before it are read.
const callArguments = (line, start) => {
  const args = [];
  let depth = 0;
  let quote = null;
  let current = "";
  for (let i = start; i < line.length; i += 1) {
    const ch = line[i];
    if (quote !== null) {
      current += ch;
      if (ch === "\\") {
        current += i + 1 < line.length ? line[i + 1] : "";
        i += 1;
      } else if (ch === quote) quote = null;
      continue;
    }
    if (ch === '"' || ch === "'" || ch === "`") {
      quote = ch;
      current += ch;
      continue;
    }
    if (ch === "(" || ch === "[" || ch === "{") depth += 1;
    else if (ch === ")" || ch === "]" || ch === "}") {
      if (depth === 0) {
        if (ch !== ")") return null;
        if (current.trim() !== "" || args.length === 0) args.push(current.trim());
        args.complete = true;
        return args;
      }
      depth -= 1;
    } else if (ch === "," && depth === 0) {
      args.push(current.trim());
      current = "";
      continue;
    }
    current += ch;
  }
  if (current.trim() !== "") args.push(current.trim());
  args.complete = false;
  return args;
};

// The elements of the array literal that starts at `offset` of the text, and the offset after its closing bracket. Comments are skipped.
const readArray = (text, offset) => {
  if (text[offset] !== "[") return null;
  const elements = [];
  let depth = 0;
  let quote = null;
  let current = "";
  for (let i = offset + 1; i < text.length; i += 1) {
    const ch = text[i];
    if (quote !== null) {
      current += ch;
      if (ch === "\\") {
        current += i + 1 < text.length ? text[i + 1] : "";
        i += 1;
      } else if (ch === quote) quote = null;
      continue;
    }
    if (ch === "/" && text[i + 1] === "/") {
      while (i < text.length && text[i] !== "\n") i += 1;
      continue;
    }
    if (ch === '"' || ch === "'" || ch === "`") {
      quote = ch;
      current += ch;
      continue;
    }
    if (ch === "(" || ch === "[" || ch === "{") depth += 1;
    else if (ch === ")" || ch === "]" || ch === "}") {
      if (depth === 0) {
        if (ch !== "]") return null;
        if (current.trim() !== "") elements.push(current.trim());
        return { elements, end: i + 1 };
      }
      depth -= 1;
    } else if (ch === "," && depth === 0) {
      if (current.trim() !== "") elements.push(current.trim());
      current = "";
      continue;
    }
    current += ch;
  }
  return null;
};

// The value of a table element: its string, its number, or its array elements.
const valueOf = (text) => {
  if (text.startsWith("[")) {
    const array = readArray(text, 0);
    return array === null ? { raw: text } : { array: array.elements.map(valueOf) };
  }
  const literal = text.match(LITERAL);
  if (literal) return { str: literal[2] };
  if (/^-?\d+$/.test(text)) return { str: text };
  return { raw: text };
};

// Binds the identifiers of an array destructuring pattern to the parts of a value.
const bind = (pattern, value, into) => {
  if (IDENTIFIER.test(pattern)) {
    into[pattern] = value;
    return;
  }
  const items = readArray(pattern, 0);
  if (items === null || value.array === undefined) return;
  items.elements.forEach((item, position) => {
    if (value.array[position] !== undefined) bind(item, value.array[position], into);
  });
};

const parsed = sourceFiles.map((path) => {
  const rel = relative(root, path);
  const text = readFileSync(path, "utf8");
  const lines = text.split("\n");
  const offsets = [];
  let offset = 0;
  for (const line of lines) {
    offsets.push(offset);
    offset += line.length + 1;
  }
  const scopes = [];
  const enclosing = [];
  let scope = `${rel} (module)`;
  let current = null;
  lines.forEach((line) => {
    const title = line.match(/^\s*test\("((?:[^"\\]|\\.)*)"/);
    if (title) scope = `${rel} :: ${title[1]}`;
    scopes.push(scope);
    // A top-level function is the enclosing one of the lines of its block body, which ends with a closing brace at column 0.
    const definition = FUNCTION.exec(line) || ARROW.exec(line);
    if (definition && line.trimEnd().endsWith("{")) current = { name: definition[1], params: parameterNames(definition[2]) };
    else if (/^[^\s})\]/]/.test(line) || /^\}/.test(line)) current = null;
    enclosing.push(current);
  });
  return { rel, abs: path, text, lines, offsets, scopes, enclosing };
});

const errors = [];
const selections = []; // { file, index, expr }
for (const file of parsed) {
  file.lines.forEach((line, index) => {
    for (const match of line.matchAll(SELECT)) {
      const args = callArguments(line, match.index + match[0].length);
      if (args === null || !args.complete || args.length !== 1) {
        errors.push(`${file.rel}:${index + 1}: selectPageWire takes one argument on one line`);
        continue;
      }
      selections.push({ file, index, expr: args[0] });
    }
  });
}

// The values of a loop variable: the rows of the literal table that the for-of loop iterates, or the indexes of an inline table with
// entries(). Returns null when no loop of the file declares the identifier.
const loopValues = (file, index, identifier, outer) => {
  for (let k = index; k >= 0; k -= 1) {
    const header = file.lines[k].match(LOOP);
    if (!header) continue;
    const pattern = header[1];
    if (!new RegExp(`(?<![\\w$])${identifier}(?![\\w$])`).test(pattern)) continue;
    const sourceOffset = file.offsets[k] + header[0].indexOf(" of ") + 4;
    let table;
    let entries = false;
    if (file.text[sourceOffset] === "[") {
      table = readArray(file.text, sourceOffset);
      if (table === null) return null;
      entries = /^\.entries\(\)/.test(file.text.slice(table.end));
    } else {
      const name = header[2].match(/^([A-Za-z_$][\w$]*)/);
      if (name === null) return null;
      const declared = new RegExp(`\\bconst ${name[1]} = \\[`).exec(file.text);
      if (declared === null) return null;
      table = readArray(file.text, declared.index + declared[0].length - 1);
      if (table === null) return null;
    }
    const scope = outer === null ? file.scopes[index] : outer;
    return table.elements.map((row, position) => {
      const into = {};
      bind(pattern, entries ? { array: [{ str: String(position) }, valueOf(row)] } : valueOf(row), into);
      const bound = into[identifier];
      if (bound === undefined || bound.str === undefined) throw new Error(`${identifier} is not a literal in the table row ${row}`);
      return { value: bound.str, scope };
    });
  }
  return null;
};

// Every value that an expression of a call site can take, each with the scope of the test that makes the selection.
// `outer` is the test scope of the first call of a chain of helpers, or null when the call itself is in a test.
const valuesOf = (file, index, expr, outer, depth) => {
  if (depth > MAX_DEPTH) throw new Error(`the helper chain is deeper than ${MAX_DEPTH} calls`);
  const scope = outer === null ? file.scopes[index] : outer;
  const literal = expr.match(LITERAL);
  if (literal) return [{ value: literal[2], scope }];
  const template = expr.match(TEMPLATE);
  if (template) {
    const holes = [...new Set([...template[1].matchAll(HOLE)].map((match) => match[1]))];
    // The scope of a template comes from the values of its holes, which the test that makes the call provides.
    let results = [{ value: template[1], scope: null }];
    for (const hole of holes) {
      const values = identifierValues(file, index, hole, outer, depth);
      results = results.flatMap((result) => values.map((item) => ({
        value: result.value.split("${" + hole + "}").join(item.value),
        scope: result.scope === null ? item.scope : result.scope,
      })));
    }
    return results;
  }
  const ternary = expr.match(TERNARY);
  if (ternary) return [ternary[2], ternary[3]].map((literalText) => ({ value: literalText.slice(1, -1), scope }));
  if (IDENTIFIER.test(expr)) return identifierValues(file, index, expr, outer, depth);
  throw new Error(`the argument ${expr} is not a literal, a template, a ternary of literals, a parameter or a loop variable`);
};

// The values of an identifier at a call site: the literal arguments that the callers of the enclosing function pass for it, or the
// rows of the literal table of the loop that declares it.
const identifierValues = (file, index, identifier, outer, depth) => {
  const enclosing = file.enclosing[index];
  const position = enclosing === null ? -1 : enclosing.params.indexOf(identifier);
  if (position < 0) {
    const looped = loopValues(file, index, identifier, outer);
    if (looped !== null) return looped;
    throw new Error(`${identifier} is neither a parameter of a top-level function nor a loop variable of a literal table`);
  }
  const name = enclosing.name;
  const escaped = name.replace(/\$/g, "\\$");
  const pattern = new RegExp(`(?<![\\w$.])${escaped}\\(`, "g");
  const definition = new RegExp(`(?:function|const)\\s+${escaped}\\b`);
  // A caller is a call in the defining file or in a file that imports the helper from the defining file, so a helper that another
  // module also names is not confused with it.
  const importsHelper = (caller) => [...caller.text.matchAll(IMPORT)].some((match) => {
    const imported = match[1].split(",").map((item) => item.trim());
    if (!imported.includes(name) || !match[2].startsWith(".")) return false;
    const target = resolve(dirname(caller.abs), match[2]).replace(/\.(mjs|js)$/, "");
    return target === file.abs.replace(/\.(mjs|js)$/, "");
  });
  const importers = parsed.filter((caller) => caller.rel === file.rel || importsHelper(caller));
  const values = [];
  let callers = 0;
  for (const caller of importers) {
    caller.lines.forEach((line, callerIndex) => {
      if (definition.test(line)) return;
      for (const match of line.matchAll(pattern)) {
        callers += 1;
        const args = callArguments(line, match.index + match[0].length);
        if (args === null || position >= args.length - (args.complete ? 0 : 1)) {
          throw new Error(`a call of ${name} at ${caller.rel}:${callerIndex + 1} has no argument ${position}`);
        }
        const callerScope = caller.scopes[callerIndex];
        const next = callerScope.endsWith(" (module)") && outer !== null ? outer : callerScope;
        values.push(...valuesOf(caller, callerIndex, args[position], next, depth + 1));
      }
    });
  }
  if (callers === 0) throw new Error(`no call of ${name} passes ${identifier}`);
  return values;
};

const scopes = new Map();
const addSelection = (name, scope) => {
  if (!scopes.has(name)) scopes.set(name, new Set());
  scopes.get(name).add(scope);
};
for (const { file, index, expr } of selections) {
  try {
    for (const { value, scope } of valuesOf(file, index, expr, null, 0)) addSelection(value, scope);
  } catch (error) {
    errors.push(`${file.rel}:${index + 1}: selectPageWire(${expr}): ${error.message}`);
  }
}

if (errors.length > 0) {
  console.error(`Page-wire case checks failed: ${errors.length} selections cannot be resolved to case names:\n${errors.map((item) => `    ${item}`).join("\n")}`);
  process.exit(1);
}

const shared = [...scopes].filter(([, names]) => names.size > 1);
if (shared.length > 0) {
  const lines = shared.map(([name, names]) => `${name} is selected by ${names.size} scopes:\n${[...names].map((item) => `    ${item}`).join("\n")}`);
  console.error(`Page-wire case checks failed: ${shared.length} case names are selected by more than one test:\n${lines.join("\n")}`);
  process.exit(1);
}
console.log(`Page-wire case checks passed: ${scopes.size} case names, each selected by one test scope.`);
