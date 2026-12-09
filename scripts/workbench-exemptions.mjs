// Reads and judges the named exemptions of the workbenches (docs/spec/host-parity.md#workbench-conformance, rule 5). An open checklist
// item of a workbench, an item whose text names a package of its row of the implementations table in a code span, lists what that
// workbench does not yet implement in the forms ``<List>: `<id>`, ...`` of EXEMPTION_LISTS. A check fails for a gap that no open item
// lists, for a listed id that is no gap, and for a closed item that lists a gap. collectGaps gathers every gap that the audits of a run
// judge, so the report of scripts/check-parity.mjs prints the lists that the checklists must hold.
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { checklist } from "@soksak/kit/checklist";
import { checklistFiles } from "@soksak/kit/checklist-release";

// The lists of an item, each with the label that opens it.
export const EXEMPTION_LISTS = Object.freeze({
  cases: "Cases", names: "Names", hostCalls: "Host calls", viewCalls: "View calls", events: "Events", requests: "Requests",
  listeners: "Listeners", caseReads: "Case reads", mentions: "Mentions", runtime: "Runtime",
});

// The gaps that the audits of the running collectGaps judge, or null outside it.
let collecting = null;

/** The gaps that run judges, as {list, workbench, id} in the order of the audits; run is synchronous or returns a promise. */
export async function collectGaps(run) {
  const outer = collecting;
  const gaps = [];
  collecting = gaps;
  try {
    await run();
  } finally {
    collecting = outer;
  }
  return gaps;
}

/** Reports gaps, a map of id to place, of the list key of a workbench to the running collectGaps, without an item that lists them. */
export function reportGaps({ workbench, key, gaps }) {
  if (collecting) for (const id of gaps.keys()) collecting.push({ list: EXEMPTION_LISTS[key], workbench, id });
}

/**
 * The exemptions of the checklist files: for each {file, text}, each item that lists ids under a label of EXEMPTION_LISTS and names a
 * package of a workbench, with whether it is open, the workbench and the ids of each list. A checklist that the reader refuses is an
 * error.
 */
export function workbenchExemptions(checklists, workbenches) {
  const exemptions = [];
  for (const { file, text } of checklists) {
    const errors = [];
    const entries = checklist(text, file, errors);
    if (errors.length) throw new Error(errors.join("\n"));
    for (const { id: item, state, label } of entries) {
      const lists = Object.fromEntries(Object.entries(EXEMPTION_LISTS).map(([key, name]) => {
        const list = label.match(new RegExp(`\\b${name}: ((?:\`[^\`]+\`(?:,? (?:and )?)?)+)`));
        return [key, list ? [...list[1].matchAll(/`([^`]+)`/g)].map((match) => match[1]) : []];
      }));
      if (Object.values(lists).every((ids) => ids.length === 0)) continue;
      const spans = new Set([...label.matchAll(/`([^`]+)`/g)].map((match) => match[1]));
      for (const { name, packages } of workbenches) {
        if (packages.some((dir) => spans.has(dir))) exemptions.push({ file, item, open: [" ", "~", "!"].includes(state), workbench: name, lists });
      }
    }
  }
  return exemptions;
}

/** The exemptions of the checklist files of the repository at root. */
export function repositoryExemptions(root, workbenches) {
  return workbenchExemptions(checklistFiles(root).en.map((file) => ({ file, text: readFileSync(join(root, file), "utf8") })), workbenches);
}

/**
 * Judges the gaps of one list of one workbench: gaps holds each id that the workbench does not implement, with the file that shows it,
 * what names the kind of the ids, and key the list of EXEMPTION_LISTS. normalize gives the form in which a listed id is compared, and
 * lacks(id) the words that state the gap after the workbench.
 */
export function auditExemptions({ workbench, key, what, gaps, exemptions, normalize = (id) => id, lacks = null }) {
  const gapText = lacks ?? ((id) => `is missing ${what} ${id}`);
  const errors = [];
  if (collecting) for (const id of gaps.keys()) collecting.push({ list: EXEMPTION_LISTS[key], workbench, id });
  const own = exemptions.filter((exemption) => exemption.workbench === workbench);
  const listed = new Set(own.filter(({ open }) => open).flatMap(({ lists }) => lists[key].map(normalize)));
  for (const { file, item, open, lists } of own) {
    for (const id of lists[key]) {
      const gap = gaps.has(normalize(id));
      if (open && !gap) errors.push(`${file}: ${item} lists ${what} ${id} under ${EXEMPTION_LISTS[key]}:, and ${lacks ? `that is no gap of ${workbench}` : `${workbench} is not missing it`}`);
      if (!open && gap) errors.push(lacks ? `${file}: ${item} is closed, and ${workbench} still ${lacks(id)}, which it lists` : `${file}: ${item} is closed, and ${workbench} is still missing ${what} ${id} that it lists`);
    }
  }
  for (const [id, where] of [...gaps].sort(([left], [right]) => left.localeCompare(right))) {
    if (!listed.has(id)) errors.push(`${where}: ${workbench} ${gapText(id)}, and no open item of ${workbench} lists it under ${EXEMPTION_LISTS[key]}:`);
  }
  return errors;
}
