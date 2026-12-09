#!/usr/bin/env node
// The contract generator (docs/spec/native-surfaces.md#view-call-names): writes the runtime cases that the view call names table
// decides, so the table is their one source. For each row it writes the case view-call.routes.<call>, whose one view step makes the
// call from the view of the fixture plugin viewprobe and states that the workbench routes it, and it writes the case
// view-call.unrouted.refused-with-one-text, whose call no row names and which every workbench refuses with one text. A case that the
// table does not decide, added by hand to the file, is a difference from the output. It also writes the dispatch of the view-call
// router of each workbench, the generated block viewCalls of its router file: one arm for each row, which calls the handler that the
// naming rule names, or refuses the call as not routed when the workbench defines no such handler, and one arm for each call of the
// not served table, which refuses it as not served.
//
//   node scripts/generate-contract.mjs            write the case file and the block of each router
//   node scripts/generate-contract.mjs --check    fail when the case file or a block differs from the output
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { VIEW_CALLS_SPEC, repositoryViewRouter, specViewCalls } from "./check-hosts-same.mjs";
import { tableCells } from "./markdown-table.mjs";
import { nativeRouter } from "./parity/facts.mjs";
import { repositoryWorkbenches } from "./workbench-implementations.mjs";

const ROOT = fileURLToPath(new URL("../", import.meta.url));
export const VIEW_CALL_CASES = "docs/spec/cases/runtime/view-call-names.json";
// The call that no row of the table names, which every workbench refuses with the text of an unrouted call.
export const UNROUTED_CALL = "probe.unrouted";
/** The refusal of a view call that the router of a workbench does not route (docs/spec/native-surfaces.md#view-call-names). */
export const unroutedText = (call) => `view call ${call} is not routed`;

/** The refusal of a view call that every workbench refuses as not served (docs/spec/native-surfaces.md#view-call-names). */
export const notServedText = (call) => `view call ${call} is not served`;

/**
 * The name of the handler of a view call by the naming rule of the view call names table: the segments of the call, split at each dot,
 * each with its first letter in upper case and joined, so tab.state.read names TabStateRead.
 */
export const handlerName = (call) => call.split(".").map((part) => part.charAt(0).toUpperCase() + part.slice(1)).join("");

/** The calls of the table of the calls that every workbench refuses as not served, under the view call names table. */
export function specNotServedCalls(markdown, file = VIEW_CALLS_SPEC) {
  const lines = markdown.split("\n");
  const header = lines.findIndex((line, index) => index > lines.indexOf("### View call names") && line.startsWith("| Call not served |"));
  if (header < 0) throw new Error(`${file} has no table of the calls not served under View call names`);
  const calls = [];
  for (const line of lines.slice(header + 2)) {
    if (!line.startsWith("|")) break;
    const name = /^`([^`]+)`$/.exec(tableCells(line)[0] ?? "")?.[1];
    if (!name) throw new Error(`${file}: the row ${line} of the calls not served names no call in one code span`);
    calls.push(name);
  }
  return calls;
}

const BEGIN = "generated:begin viewCalls";
const END = "generated:end viewCalls";
const beginText = `${BEGIN} by scripts/generate-contract.mjs from ${VIEW_CALLS_SPEC}; edit the spec, not this block`;

// The form of the dispatch in each language: whether the workbench defines the handler of a name, among the production sources of
// its router, and the lines of the block for the arms of the routed rows, of the unrouted rows and of the calls not served.
const ROUTER_FORMS = Object.freeze({
  JavaScript: {
    comment: "//",
    defines: (sources, name) => sources.some((text) => new RegExp(`^(?:export )?(?:async )?function answer${name}\\(`, "m").test(text)),
    lines: ({ routed, unrouted, notServed }) => [
      "  switch (command) {",
      ...routed.flatMap((call) => [`    case "${call}":`, `      return answer${handlerName(call)}(command, params, context);`]),
      ...refusal(unrouted, (call) => `    case "${call}":`, ["      throw new Error(`view call ${command} is not routed`);"]),
      ...refusal(notServed, (call) => `    case "${call}":`, ["      throw new Error(`view call ${command} is not served`);"]),
      "    default:",
      "      break;",
      "  }",
    ],
    indent: "  ",
  },
  Go: {
    comment: "//",
    defines: (sources, name) => sources.some((text) => new RegExp(`^func \\(s \\*Shell\\) answer${name}\\(`, "m").test(text)),
    lines: ({ routed, unrouted, notServed }) => [
      "\tswitch call.Command {",
      ...routed.flatMap((call) => [`\tcase "${call}":`, `\t\treturn s.answer${handlerName(call)}(c)`]),
      ...goRefusal(unrouted, "is not routed"),
      ...goRefusal(notServed, "is not served"),
      "\t}",
    ],
    indent: "\t",
    blank: true,
  },
  Rust: {
    comment: "//",
    defines: (sources, name) => {
      const route = /pub enum Route \{([^}]*)\}/.exec(sources[0] ?? "")?.[1] ?? "";
      return new RegExp(`^\\s*${name},$`, "m").test(route);
    },
    lines: ({ routed, unrouted, notServed }) => [
      "    match command {",
      "        _ if command.starts_with(\"core.\") => Route::Command,",
      ...routed.map((call) => `        "${call}" => Route::${handlerName(call)},`),
      ...rustRefusal(unrouted, "is not routed"),
      ...rustRefusal(notServed, "is not served"),
      "        _ => Route::Refused(format!(\"view call {command} is not routed\")),",
      "    }",
    ],
    indent: "    ",
    blank: true,
  },
});

function refusal(calls, arm, body) {
  return calls.length === 0 ? [] : [...calls.map(arm), ...body];
}

function goRefusal(calls, what) {
  return calls.length === 0 ? [] : [`\tcase ${calls.map((call) => `"${call}"`).join(", ")}:`, `\t\treturn fmt.Errorf("view call %s ${what}", call.Command)`];
}

// A Rust arm of several calls is written as rustfmt writes it in 100 columns: the arm on one line when it fits, else its patterns on
// one line and its body in a block, else one pattern a line with the body after the last one when that fits, else in a block.
function rustRefusal(calls, what) {
  if (calls.length === 0) return [];
  const body = `Route::Refused(format!("view call {command} ${what}"))`;
  const block = (head) => [`${head} => {`, `            ${body}`, "        }"];
  const patterns = `        ${calls.map((call) => `"${call}"`).join(" | ")}`;
  if (`${patterns} => ${body},`.length <= 100) return [`${patterns} => ${body},`];
  if (`${patterns} => {`.length <= 100) return block(patterns);
  const lines = [`        "${calls[0]}"`, ...calls.slice(1).map((call) => `        | "${call}"`)];
  const last = lines.pop();
  return `${last} => ${body},`.length <= 100 ? [...lines, `${last} => ${body},`] : [...lines, ...block(last)];
}

/**
 * The dispatch of a router: the rows whose handler the workbench defines among sources, the production sources of the language with the
 * router file first, in the order of the table; the rows that it does not define; and the calls not served.
 */
export function routerPlan(language, sources, calls, notServed) {
  const form = ROUTER_FORMS[language];
  const rows = [...calls];
  return {
    routed: rows.filter((call) => form.defines(sources, handlerName(call))),
    unrouted: rows.filter((call) => !form.defines(sources, handlerName(call))),
    notServed: [...notServed],
  };
}

/** The lines of the generated block viewCalls of a router of language for plan, with its marker lines. */
export function routerBlockLines(language, plan) {
  const form = ROUTER_FORMS[language];
  const marker = (text) => `${form.indent}${form.comment} ${text}`;
  return [marker(beginText), ...(form.blank ? [""] : []), ...form.lines(plan), ...(form.blank ? [""] : []), marker(END)];
}

/** The text of a router file with its block viewCalls replaced by lines. A file without the block, or with two, is an error. */
export function withRouterBlock(text, lines, file) {
  const all = text.split("\n");
  const begins = all.flatMap((line, index) => (line.includes(BEGIN) ? [index] : []));
  const ends = all.flatMap((line, index) => (line.trim() === `// ${END}` ? [index] : []));
  if (begins.length !== 1 || ends.length !== 1 || ends[0] < begins[0]) {
    throw new Error(`${file}: the router has no one generated block viewCalls; mark its place with a ${BEGIN} line and a ${END} line`);
  }
  return [...all.slice(0, begins[0]), ...lines, ...all.slice(ends[0] + 1)].join("\n");
}

// The production sources of a package of a language in which the generator looks for the handlers: the router file of JavaScript and
// Rust, and every source of src of a Go package.
function handlerSources(root, router, language) {
  const text = (path) => readFileSync(join(root, path), "utf8");
  if (language !== "Go") return [text(router)];
  const folder = router.slice(0, router.lastIndexOf("/"));
  const others = readdirSync(join(root, folder)).filter((name) => name.endsWith(".go") && !name.endsWith("_test.go") && `${folder}/${name}` !== router).sort();
  return [text(router), ...others.map((name) => text(`${folder}/${name}`))];
}

/** The router files of the workbenches of the repository, once each, with their language. */
export function repositoryRouters(root = ROOT) {
  const routers = new Map();
  for (const row of repositoryWorkbenches(root)) {
    for (const dir of row.packages) {
      const file = row.language === "JavaScript" ? repositoryViewRouter(root, dir, row.language) : nativeRouter(root, dir, row.language);
      if (file) routers.set(file, row.language);
    }
  }
  return [...routers].map(([file, language]) => ({ file, language }));
}

/** The plan and the generated text of each router file of the repository. */
export function routerOutputs(root = ROOT) {
  const markdown = readFileSync(join(root, VIEW_CALLS_SPEC), "utf8");
  const calls = specViewCalls(markdown);
  const notServed = specNotServedCalls(markdown);
  return repositoryRouters(root).map(({ file, language }) => {
    const plan = routerPlan(language, handlerSources(root, file, language), calls, notServed);
    const text = readFileSync(join(root, file), "utf8");
    return { file, language, plan, text, expected: withRouterBlock(text, routerBlockLines(language, plan), file) };
  });
}

/** The text of the runtime case file of the view call names table in markdown. */
export function viewCallCasesText(markdown) {
  const calls = [...specViewCalls(markdown)].sort((left, right) => (left < right ? -1 : left > right ? 1 : 0));
  const json = {
    description: `Generated by scripts/generate-contract.mjs from the view call names table (${VIEW_CALLS_SPEC}#view-call-names); do not edit. Each case view-call.routes.<call> makes the call of one row with params null from the view of the fixture plugin viewprobe, and the workbench routes it: it answers it or refuses it with any text other than the refusal of an unrouted call, \`view call <call> is not routed\`. The case view-call.unrouted.refused-with-one-text makes a call that no row names, which every workbench refuses with that text.`,
    cases: [
      ...calls.map((call) => ({ name: `view-call.routes.${call}`, steps: [{ fixture: {} }, { view: call, params: null, routes: true }] })),
      { name: "view-call.unrouted.refused-with-one-text", steps: [{ fixture: {} }, { view: UNROUTED_CALL, params: null, error: unroutedText(UNROUTED_CALL) }] },
    ],
  };
  return `${JSON.stringify(json, null, 2)}\n`;
}

/** The difference of the generated file of the repository from the output, as failure texts. */
export function contractFailures(root = ROOT) {
  const expected = viewCallCasesText(readFileSync(join(root, VIEW_CALLS_SPEC), "utf8"));
  let actual = null;
  try {
    actual = readFileSync(join(root, VIEW_CALL_CASES), "utf8");
  } catch {
    actual = null;
  }
  const failures = actual === expected ? [] : [`${VIEW_CALL_CASES} differs from the output of scripts/generate-contract.mjs for the view call names table; run node scripts/generate-contract.mjs`];
  for (const { file, text, expected: output } of routerOutputs(root)) {
    if (text !== output) failures.push(`${file}: the generated block viewCalls differs from the output of scripts/generate-contract.mjs; run node scripts/generate-contract.mjs`);
  }
  return failures;
}

if (process.argv[1]?.endsWith("generate-contract.mjs")) {
  if (process.argv.includes("--check")) {
    const failures = contractFailures();
    for (const failure of failures) console.error(`FAIL: ${failure}`);
    process.exit(failures.length > 0 ? 1 : 0);
  }
  writeFileSync(join(ROOT, VIEW_CALL_CASES), viewCallCasesText(readFileSync(join(ROOT, VIEW_CALLS_SPEC), "utf8")));
  for (const { file, text, expected } of routerOutputs()) if (text !== expected) writeFileSync(join(ROOT, file), expected);
}
