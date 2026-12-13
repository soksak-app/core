// The files of cases of this folder (README.md): {summary, source, chrome, cases}, one case on a line so that a change of one case is a
// change of one line.
import { readFileSync, readdirSync, writeFileSync } from "node:fs";
import { chromeVersion, measureFine } from "./chrome.mjs";

const FOLDER = new URL("cases/", import.meta.url);

/** The names of the files of cases, sorted. */
export const caseFiles = () => readdirSync(FOLDER).filter((name) => name.endsWith(".json")).sort();

/** The file of cases of name. */
export const readCases = (name) => JSON.parse(readFileSync(new URL(name, FOLDER), "utf8"));

/** The text of a file of cases. */
export function casesText({ cases, ...head }) {
  const lines = Object.entries(head).map(([key, value]) => `  ${JSON.stringify(key)}: ${JSON.stringify(value)},`);
  return ["{", ...lines, '  "cases": [', cases.map((each) => `    ${JSON.stringify(each)}`).join(",\n"), "  ]", "}", ""].join("\n");
}

/** Measures cases in Chrome and writes them with their rects as the file of name. A case that Chrome refuses is an error. */
export async function writeCases(name, head, cases) {
  const answers = await measureFine(cases);
  const refused = answers.filter((answer) => answer.error !== undefined);
  if (refused.length > 0) throw new Error(refused.map((answer) => `${answer.name}: ${answer.error}`).join("\n"));
  const measured = cases.map((each, index) => ({ ...each, rects: answers[index].rects }));
  writeFileSync(new URL(name, FOLDER), casesText({ ...head, chrome: await chromeVersion(), cases: measured }));
  return measured;
}
