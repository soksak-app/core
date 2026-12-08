// Checks that window checks use neither arbitrary code execution nor the former observation channels.
//
// Window checks use only the declared entries of the local endpoint (status, command, dom) and native input.
// There is no way to send code to a document and run it, and a check that writes such a call is rejected.
// State is awaited through status.watch notifications. Waits of a fixed duration and repeated queries are
// rejected. setTimeout may be used only as the upper bound of a wait (the wait is rejected when the time passes),
// or to record an observation through report (the record never settles the wait). The timer rule does not apply to
// the tests of the harness: they run on mocked time, and their timers simulate the input of a request.
// A timeout may reject through local helper calls and their attached Promise completion callbacks.
// Checks every .mjs file under e2e and the window check harness (packages/window-check) (node_modules excluded), except the
// fixture programs of the harness (packages/window-check/fixtures): they are the inputs of the harness tests, and the behavior
// that a harness test needs of them (a process that ignores SIGTERM, a probe whose cleanup fails on purpose) is not a window check.
//
//   node scripts/check-app-tests.mjs
import { mkdtempSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { join, relative, resolve, sep } from "node:path";
import { tmpdir } from "node:os";
import { pathToFileURL } from "node:url";
import { parse } from "acorn";
import { timerReasonAt } from "./check-timers.mjs";
import { urlPath } from "./url-path.mjs";

const ROOT = urlPath(new URL("../", import.meta.url));
const DIRS = [join(ROOT, "e2e"), join(ROOT, "packages", "window-check")];
const TYPESCRIPT_API_PATH = createRequire(join(ROOT, "packages", "soksak", "package.json"))
  .resolve("typescript/unstable/sync");
const TYPESCRIPT_API = await import(pathToFileURL(TYPESCRIPT_API_PATH).href);
const E2E_ROOT = join(ROOT, "e2e");
const HARNESS_FIXTURES = join(ROOT, "packages", "window-check", "fixtures");

/** The name of the file at path in the repository, with forward slashes on every system, as the exemptions name files. */
const repositoryName = (path) => relative(ROOT, path).split(sep).join("/");

const RULES = [
  { what: "eval", pattern: /\beval(Async)?\b/ },
  { what: "Function constructor", pattern: /\bnew\s+Function\s*\(/ },
  { what: "native probe", pattern: /\bnativeProbe\b|["'`]native ["'`]\s*\+/ },
  // A window check reaches the application through the Unix socket that <config-dir>/endpoint.json names, which node:net connects
  // to by its path; a control connection by TCP names one of the control ports 49731 to 49733 or connects to a port. A web server
  // that a check listens with on a loopback port serves pages and is no control path.
  { what: "TCP control port", pattern: /\b4973[1-3]\b|\b(connect|createConnection)\s*\(\s*(\d|\{\s*port\b)/ },
  { what: "a repeating timer", pattern: /\bsetInterval\s*\(/ },
  // A skipped test ends as a pass of its file, so a check whose precondition fails reports nothing.
  { what: "a skipped test; assert its precondition", pattern: /\bt\.skip\s*\(/, skippedTest: true },
  // A wait for which no event exists is bounded and states its bound in the marker of docs/spec/logging.md#timers (`timer bound
  // <event>: <reason>`), which scripts/check-timers.mjs reads; any other sleep paces the check by time.
  { what: "a fixed sleep", pattern: /\b(sleep|delay|pause)\s*\(|timers\/promises/, boundedWait: true },
  // The cleanup of a window check goes into session.cleanup. When the cleanup of open fails, a t.after registered after it does not run,
  // so a server or process remains and the check process does not end. The cleanup of a session runs every step even when one fails.
  { what: "t.after for cleanup; register it with session.cleanup", pattern: /\bt\.after\s*\(/, sessionCleanup: true },
  // A window check does not read source paths of other components and receives values through declared status entries. The
  // fixtures of core under e2e/fixtures, its fixture sidecars included, belong to the checks themselves.
  { what: "a source path of another repository component", pattern: /(["'`/]|\.\.\/)(?<!e2e\/fixtures\/)(packages|plugins|sidecars|native|apps)\//, sourcePath: true },
  // A window check drives the application with the input that its host emulates inside the application, in a covered window of an
  // application that is not active (docs/spec/exposure.md#virtual-key-window): the HID events of the window server move the pointer
  // and the keyboard of the person, the real pointer decides nothing of the emulated input, and an emulated activation makes the
  // window the virtual key window, not the key window of an application that the system holds as active.
  { what: "the real input of the window server; use input.pointer, input.key and input.text", pattern: /\bCGEventPost\b|\bhid\.mjs\b/, realState: true },
  { what: "the real pointer of the window server", pattern: /\bkeepPointerOutside\s*\(/, realState: true },
  // Every window check passes the end gate of its session (packages/window-check/run-gate.mjs): its records of level error and
  // warn, its notices and the captures of its windows. Only the tests of the harness, whose recorded cases have no window, open a
  // session without it.
  { what: "a session without the end gate; declare its records and notices with expectRecords and expectNotices", pattern: /\bgate\s*:\s*false\b/, sessionCleanup: true },
  { what: "a wait for the real activation; wait for virtualKey of host.window", pattern: /\.active(\s*===\s*true)?\s*&&\s*\w+\.key\b/, realState: true },
];

// The checks that keep the real activation (F756): the composition of the input method of the system, which serves only the key window
// of the application that the system holds as active. The session defines the helper of the real pointer for them.
const REAL_STATE_EXEMPT = ["e2e/activation/", "packages/window-check/app.mjs", "packages/window-check/test/pointer-outside.test.mjs"];

// app.mjs of the harness reports a check of an application whose host process exited as not run: the check that found the exit
// failed with it and its log records, so the skip hides no failure, and starting the application again would hide the exit.
const NOT_RUN_REPORTER = "packages/window-check/app.mjs";
// app.mjs of the harness, which creates sessions, and unit checks that are not window checks use t.after.
const SESSION_CLEANUP_EXEMPT = ["packages/window-check/app.mjs", "packages/window-check/test/", "e2e/test/"];

/* A timeout rejects its Promise directly or forwards that Promise's reject callback to one local helper. */
function isFunction(node) {
  return node?.type === "ArrowFunctionExpression" || node?.type === "FunctionExpression" || node?.type === "FunctionDeclaration";
}

function visit(node, ancestors, callback) {
  if (!node || typeof node !== "object" || typeof node.type !== "string") return;
  const path = [...ancestors, node];
  callback(node, path);
  for (const value of Object.values(node)) {
    if (Array.isArray(value)) {
      for (const child of value) visit(child, path, callback);
    } else if (value && typeof value === "object" && typeof value.type === "string") {
      visit(value, path, callback);
    }
  }
}

function identifier(node) {
  return node?.type === "Identifier" ? node.name : null;
}

const ASSERT_PATH_METHODS = new Set([
  "deepEqual", "deepStrictEqual", "strictEqual", "notDeepEqual", "notDeepStrictEqual", "notStrictEqual",
]);

function staticExpectedValue(node) {
  if (!node) return false;
  if (node.type === "Literal") return true;
  if (node.type === "TemplateLiteral") return node.expressions.length === 0;
  if (node.type === "ArrayExpression") return node.elements.every(staticExpectedValue);
  if (node.type === "ObjectExpression") return node.properties.every((property) => property.type === "Property"
    && !property.computed && !property.method && staticExpectedValue(property.value));
  return false;
}

function nodeAssertBindings(source) {
  const objects = new Set();
  const functions = new Set();
  for (const statement of source.body) {
    if (statement.type !== "ImportDeclaration"
      || !/^node:assert(?:\/strict)?$/.test(statement.source.value)) continue;
    for (const specifier of statement.specifiers) {
      if (specifier.type === "ImportDefaultSpecifier" || specifier.type === "ImportNamespaceSpecifier") {
        objects.add(specifier.local.name);
      } else if (specifier.type === "ImportSpecifier") {
        const imported = identifier(specifier.imported);
        if (ASSERT_PATH_METHODS.has(imported)) functions.add(specifier.local.name);
      }
    }
  }
  const candidates = new Set([...objects, ...functions]);
  const shadowed = new Set();
  visit(source, [], (node) => {
    if (!isFunction(node)) return;
    const local = functionBindings(node);
    for (const name of candidates) if (local.has(name)) shadowed.add(name);
  });
  for (const name of shadowed) {
    objects.delete(name);
    functions.delete(name);
  }
  return { objects, functions };
}

function assertionMethod(node, bindings) {
  if (node.callee.type === "Identifier" && bindings.functions.has(node.callee.name)) return node.callee.name;
  const callee = node.callee;
  if (callee.type !== "MemberExpression" || callee.computed
    || !bindings.objects.has(identifier(callee.object))) return null;
  const method = identifier(callee.property);
  return ASSERT_PATH_METHODS.has(method) ? method : null;
}

function expectedPathLiteralRanges(source, file) {
  if (!file.startsWith("e2e/") || !file.endsWith(".test.mjs")) return [];
  const bindings = nodeAssertBindings(source);
  const ranges = [];
  const collect = (node) => {
    if (!node) return;
    if (node.type === "Literal" && typeof node.value === "string"
      && RULES.some((rule) => rule.sourcePath && rule.pattern.test(node.value))) {
      ranges.push({ start: node.start, end: node.end });
      return;
    }
    if (node.type === "TemplateLiteral" && node.expressions.length === 0
      && RULES.some((rule) => rule.sourcePath && rule.pattern.test(node.quasis[0].value.cooked ?? ""))) {
      ranges.push({ start: node.start, end: node.end });
      return;
    }
    for (const value of Object.values(node)) {
      if (Array.isArray(value)) value.forEach((child) => child?.type && collect(child));
      else if (value?.type) collect(value);
    }
  };
  visit(source, [], (node) => {
    if (node.type !== "CallExpression" || !ASSERT_PATH_METHODS.has(assertionMethod(node, bindings))) return;
    const expected = node.arguments[1];
    if (staticExpectedValue(expected)) collect(expected);
  });
  return ranges;
}

function bindingNames(pattern, names) {
  if (!pattern) return;
  if (pattern.type === "Identifier") names.add(pattern.name);
  else if (pattern.type === "RestElement") bindingNames(pattern.argument, names);
  else if (pattern.type === "AssignmentPattern") bindingNames(pattern.left, names);
  else if (pattern.type === "ArrayPattern") pattern.elements.forEach((item) => bindingNames(item, names));
  else if (pattern.type === "ObjectPattern") {
    for (const property of pattern.properties) bindingNames(property.type === "RestElement" ? property.argument : property.value, names);
  }
}

function functionBindings(fn) {
  const names = new Set();
  fn.params.forEach((parameter) => bindingNames(parameter, names));
  const collect = (node) => {
    if (!node || typeof node !== "object" || typeof node.type !== "string") return;
    if (isFunction(node)) {
      if (node !== fn && node.type === "FunctionDeclaration") bindingNames(node.id, names);
      return;
    }
    if (node.type === "VariableDeclarator") bindingNames(node.id, names);
    if (node.type === "ClassDeclaration") bindingNames(node.id, names);
    if (node.type === "CatchClause") bindingNames(node.param, names);
    for (const value of Object.values(node)) {
      if (Array.isArray(value)) value.forEach(collect);
      else if (value && typeof value === "object" && typeof value.type === "string") collect(value);
    }
  };
  collect(fn.body);
  return names;
}

function promiseExecutor(ancestors) {
  for (let index = ancestors.length - 2; index >= 1; index--) {
    const executor = ancestors[index];
    const parent = ancestors[index - 1];
    if (isFunction(executor) && parent?.type === "NewExpression" && identifier(parent.callee) === "Promise"
      && parent.arguments?.[0] === executor) {
      return executor;
    }
  }
  return null;
}

function localHelper(executor, name) {
  const matches = [];
  for (const statement of executor?.body?.body ?? []) {
    if (statement.type === "FunctionDeclaration" && identifier(statement.id) === name) matches.push(statement);
    if (statement.type !== "VariableDeclaration") continue;
    for (const declaration of statement.declarations) {
      if (identifier(declaration.id) === name && isFunction(declaration.init)) matches.push(declaration.init);
    }
  }
  return matches.length === 1 ? matches[0] : null;
}

function memberName(node) {
  return node?.type === "MemberExpression" && !node.computed ? identifier(node.property) : null;
}

function invokesEffect(node, executor, effectName, environment = new Map(), shadowed = new Set(), active = new Set(), depth = 0) {
  if (!node || depth > 8 || isFunction(node)) return false;
  if (node.type === "Identifier") {
    return false;
  }
  if (node.type === "CallExpression") {
    const calleeName = identifier(node.callee);
    const binding = environment.get(calleeName);
    if (binding && invokesCallback(binding.node, executor, effectName, binding.environment, binding.shadowed, active, depth + 1)) return true;
    if (calleeName === effectName && !shadowed.has(effectName)) return true;
    // Resolve only names that still refer to the executor's helper at this
    // call site. A callback-local binding with the same name takes precedence.
    const helper = shadowed.has(calleeName) ? null : localHelper(executor, calleeName);
    if (helper && !active.has(helper)) {
      const nextActive = new Set(active).add(helper);
      const helperEnvironment = new Map();
      helper.params.forEach((parameter, index) => {
        const name = identifier(parameter);
        const argument = node.arguments[index];
        if (name && argument) helperEnvironment.set(name, { node: argument, environment, shadowed });
      });
      // A helper closes over its definition scope. Caller-local bindings do
      // not shadow identifiers referenced inside the helper body; forwarded
      // arguments keep their caller scope in helperEnvironment above.
      const helperShadowed = functionBindings(helper);
      if (invokesEffect(helper.body, executor, effectName, helperEnvironment, helperShadowed, nextActive, depth + 1)) return true;
    }
    if (["then", "catch"].includes(memberName(node.callee))) {
      for (const argument of node.arguments) {
        if (invokesCallback(argument, executor, effectName, environment, shadowed, active, depth + 1)) return true;
      }
    }
    if (node.callee?.type === "MemberExpression"
      && invokesEffect(node.callee.object, executor, effectName, environment, shadowed, active, depth + 1)) return true;
    return node.arguments.some((argument) => !isFunction(argument)
      && invokesEffect(argument, executor, effectName, environment, shadowed, active, depth + 1));
  }
  for (const value of Object.values(node)) {
    if (Array.isArray(value)) {
      if (value.some((child) => invokesEffect(child, executor, effectName, environment, shadowed, active, depth + 1))) return true;
    } else if (value && typeof value === "object" && typeof value.type === "string"
      && invokesEffect(value, executor, effectName, environment, shadowed, active, depth + 1)) {
      return true;
    }
  }
  return false;
}

function invokesCallback(node, executor, effectName, environment, shadowed, active, depth) {
  if (node?.type === "Identifier") {
    const binding = environment.get(node.name);
    if (binding) return invokesCallback(binding.node, executor, effectName, binding.environment, binding.shadowed, active, depth + 1);
    return node.name === effectName && !shadowed.has(effectName);
  }
  if (node?.type === "FunctionExpression" || node?.type === "ArrowFunctionExpression") {
    const callbackShadowed = new Set([...shadowed, ...functionBindings(node)]);
    return invokesEffect(node.body, executor, effectName, environment, callbackShadowed, active, depth + 1);
  }
  return invokesEffect(node, executor, effectName, environment, shadowed, active, depth + 1);
}

// A callback that is not a function, such as the name of the resolve function, neither rejects nor reports.
function timeoutRejects(callback, executor) {
  const rejectName = identifier(executor?.params?.[1]);
  return Boolean(rejectName && isFunction(callback)
    && invokesEffect(callback.body, executor, rejectName, new Map(), functionBindings(callback)));
}

function timeoutReports(callback, executor) {
  return Boolean(isFunction(callback) && invokesEffect(callback.body, executor, "report", new Map(), functionBindings(callback)));
}

function* sources(dir) {
  for (const name of readdirSync(dir)) {
    if (name === "node_modules") continue;
    const path = join(dir, name);
    if (statSync(path).isDirectory()) yield* sources(path);
    else if (name.endsWith(".mjs")) yield path;
  }
}

/** The sources of the window checks under e2e/, without the fixtures, whose plugins run in the application. */
function* windowCheckSources() {
  for (const path of sources(E2E_ROOT)) {
    if (!relative(E2E_ROOT, path).split(sep).includes("fixtures")) yield path;
  }
}

export function auditUnboundNames(paths = [...windowCheckSources()], {
  createAPI = (options) => new TYPESCRIPT_API.API(options),
} = {}) {
  // A window check runs only in a window run, which no CI runner provides, so a lexical name mistake would show only there;
  // catch it without imposing the unrelated type and import diagnostics of a JavaScript project.
  const sourceNames = new Map(paths.map((path) => [resolve(ROOT, relative(ROOT, path)), repositoryName(path)]));
  if (sourceNames.size === 0) throw new Error("TypeScript unbound-name check received no window check sources");
  const formatDiagnostic = (diagnostic) => {
    const name = diagnostic.fileName && sourceNames.get(resolve(diagnostic.fileName));
    const location = diagnostic.fileName
      ? `${name ?? diagnostic.fileName}${name && diagnostic.pos >= 0
        ? `:${readFileSync(diagnostic.fileName, "utf8").slice(0, diagnostic.pos).split(/\r?\n/).length}`
        : ""}`
      : "compiler";
    const message = diagnostic.text ?? "diagnostic message unavailable";
    return `${location}: error TS${diagnostic.code}: ${message}`;
  };
  let configDirectory;
  let api;
  let snapshot;
  const errors = [];
  let result = [];
  try {
    configDirectory = mkdtempSync(join(tmpdir(), "soksak-window-check-typescript-"));
    const configPath = join(configDirectory, "tsconfig.json");
    // TypeScript 7 exposes compiler diagnostics through its project API; keep the
    // prior command-line options and root working directory for this file set.
    writeFileSync(configPath, JSON.stringify({
      compilerOptions: {
        allowJs: true,
        checkJs: true,
        noEmit: true,
        noResolve: true,
        target: "ESNext",
        module: "NodeNext",
        moduleResolution: "NodeNext",
        skipLibCheck: true,
      },
      files: [...sourceNames.keys()],
    }));
    api = createAPI({ cwd: ROOT });
    snapshot = api.updateSnapshot({ openProjects: [configPath] });
    const project = snapshot.getProject(configPath);
    if (!project) throw new Error(`TypeScript did not load compiler project ${configPath}`);
    const program = project.program;
    const compilerErrors = [
      ...program.getProgramDiagnostics(),
      ...program.getGlobalDiagnostics(),
      ...program.getSyntacticDiagnostics(),
    ].filter((diagnostic) => diagnostic.category === TYPESCRIPT_API.DiagnosticCategory.Error);
    if (compilerErrors.length > 0) throw new Error(compilerErrors.map(formatDiagnostic).join("\n"));
    const diagnostics = program.getSemanticDiagnostics();
    const unboundNameCodes = new Set([2304, 18004, 2552]);
    result = diagnostics.flatMap((diagnostic) => {
      if (!unboundNameCodes.has(diagnostic.code)) return [];
      if (!diagnostic.fileName || !Number.isSafeInteger(diagnostic.pos) || diagnostic.pos < 0) {
        throw new Error(`TypeScript unbound-name diagnostic TS${diagnostic.code} has no valid source file and position`);
      }
      const name = sourceNames.get(resolve(diagnostic.fileName));
      if (!name) {
        const metadata = program.getSourceFileMetadata(diagnostic.fileName);
        if (metadata?.isDefaultLibrary || metadata?.isFromExternalLibrary) return [];
        throw new Error(`TypeScript unbound-name diagnostic TS${diagnostic.code} came from an unaudited source file: ${diagnostic.fileName}`);
      }
      const line = readFileSync(diagnostic.fileName, "utf8").slice(0, diagnostic.pos).split(/\r?\n/).length;
      return [`${name}:${line}: ${diagnostic.text}`];
    });
  } catch (error) {
    errors.push(new Error(`TypeScript unbound-name check could not analyze window check sources: ${error.message}`, { cause: error }));
  }
  if (snapshot) {
    try {
      snapshot.dispose();
    } catch (error) {
      errors.push(new Error(`TypeScript snapshot cleanup failed: ${error.message}`, { cause: error }));
    }
  }
  if (api) {
    try {
      api.close();
    } catch (error) {
      errors.push(new Error(`TypeScript API cleanup failed: ${error.message}`, { cause: error }));
    }
  }
  if (configDirectory) {
    try {
      rmSync(configDirectory, { recursive: true, force: true });
    } catch (error) {
      errors.push(new Error(`TypeScript temporary config cleanup failed: ${error.message}`, { cause: error }));
    }
  }
  if (errors.length === 1) throw errors[0];
  if (errors.length > 1) throw new AggregateError(errors, "TypeScript unbound-name analysis and cleanup failed");
  return result;
}

export function auditE2ESource(text, file) {
  const errors = [];
  const harnessTest = file.startsWith("packages/window-check/test/");
  let source = null;
  if (!harnessTest) {
    try {
      source = parse(text, { ecmaVersion: "latest", sourceType: "module", locations: true });
    } catch (error) {
      const line = Number.isInteger(error.loc?.line) ? error.loc.line : 1;
      errors.push(`${file}:${line}: cannot parse JavaScript source: ${error.message}`);
    }
  }
  const allowedPathRanges = source ? expectedPathLiteralRanges(source, file) : [];
  let lineStart = 0;
  const lines = text.split("\n");
  lines.forEach((line, index) => {
    for (const rule of RULES) {
      if (rule.boundedWait && timerReasonAt(lines, index) === "bound") continue;
      if (rule.realState && REAL_STATE_EXEMPT.some((exempt) => file === exempt || file.startsWith(exempt))) continue;
      if (rule.skippedTest && file === NOT_RUN_REPORTER) continue;
      if (rule.sessionCleanup && SESSION_CLEANUP_EXEMPT.some((exempt) => file === exempt || file.startsWith(exempt))) continue;
      if (rule.sourcePath) {
        const pattern = new RegExp(rule.pattern.source, "g");
        const blocked = [...line.matchAll(pattern)].some((match) => {
          const offset = lineStart + match.index;
          return !allowedPathRanges.some((range) => range.start <= offset && offset < range.end);
        });
        if (blocked) errors.push(`${file}:${index + 1}: uses ${rule.what}`);
      } else if (rule.pattern.test(line)) {
        errors.push(`${file}:${index + 1}: uses ${rule.what}`);
      }
    }
    lineStart += line.length + 1;
  });
  if (source) {
    visit(source, [], (node, ancestors) => {
      if (node.type !== "CallExpression" || identifier(node.callee) !== "setTimeout") return;
      const callback = node.arguments[0];
      const executor = promiseExecutor(ancestors);
      if (timeoutReports(callback) || timeoutRejects(callback, executor)) return;
      errors.push(`${file}:${node.loc.start.line}: uses setTimeout as a wait; a timeout must reject`);
    });
  }
  return errors;
}

/** The sources that the window-source audit reads: the window checks and the harness, without the harness fixture programs. */
export function auditedSources() {
  return DIRS.flatMap((dir) => [...sources(dir)]).filter((path) => !path.startsWith(HARNESS_FIXTURES + sep));
}

const errors = [];
for (const path of auditedSources()) {
  errors.push(...auditE2ESource(readFileSync(path, "utf8"), repositoryName(path)));
}
errors.push(...auditUnboundNames());

if (import.meta.url === pathToFileURL(resolve(process.argv[1] ?? "")).href) {
  if (errors.length) {
    console.error(errors.join("\n"));
    process.exitCode = 1;
  } else {
    console.log("Window check sources use only the endpoint");
  }
}
