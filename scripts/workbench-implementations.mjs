// Reads the workbench implementations table of the hosts specification (docs/spec/hosts.md#workbench-implementations). The checks of
// workbench conformance (docs/spec/host-parity.md#workbench-conformance) read the workbenches only through this module, so a workbench
// that the table lists is judged by every check and no check names a workbench in its code.
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { tableCells } from "./markdown-table.mjs";

// The document that holds the workbench implementations table.
export const HOSTS_SPEC = "docs/spec/hosts.md";

// The languages of the table, each with the reader that the checks have for it.
export const WORKBENCH_LANGUAGES = Object.freeze(["JavaScript", "Go", "Rust"]);

const codeSpans = (cell) => [...cell.matchAll(/`([^`]+)`/g)].map((match) => match[1]);

/**
 * The rows of the workbench implementations table: the name, the packages, the language and the applications of each workbench. A
 * document without the table, a table without a row, a row without a package or an application, and a language that no check
 * reads are errors that name the file.
 */
export function workbenchImplementations(markdown, file = HOSTS_SPEC) {
  const lines = markdown.split("\n");
  const heading = lines.indexOf("## Workbench implementations");
  if (heading < 0) throw new Error(`${file} has no section Workbench implementations`);
  const header = lines.findIndex((line, index) => index > heading && line.startsWith("|"));
  if (header < 0 || lines[header] !== "| Workbench | Packages | Language | Applications |") {
    throw new Error(`${file} has no workbench implementations table with the columns Workbench, Packages, Language and Applications`);
  }
  const rows = [];
  for (const line of lines.slice(header + 2)) {
    if (!line.startsWith("|")) break;
    const [name, packages, language, applications] = tableCells(line);
    const row = { name, packages: codeSpans(packages), language, applications: codeSpans(applications) };
    if (row.packages.length === 0) throw new Error(`${file}: the workbench ${name} names no package`);
    if (row.applications.length === 0) throw new Error(`${file}: the workbench ${name} names no application`);
    if (!WORKBENCH_LANGUAGES.includes(language)) {
      throw new Error(`${file}: the workbench ${name} has the language ${language}, which no check reads (${WORKBENCH_LANGUAGES.join(", ")})`);
    }
    rows.push(row);
  }
  if (rows.length === 0) throw new Error(`${file}: the workbench implementations table has no row`);
  return rows;
}

/** The rows of the workbench implementations table of the repository at root. */
export function repositoryWorkbenches(root) {
  return workbenchImplementations(readFileSync(join(root, HOSTS_SPEC), "utf8"));
}
