#!/usr/bin/env node
// Copies the published contract case files of @soksak/plugin-api from docs/spec/cases with the same bytes (make create-published-cases):
// the sidecar and layout folders with every file and folder under them, the status value cases, and each published page-wire and
// view-wire file from its case file. A published folder holds only what its case folder holds, so a file that the specification
// removed is removed from the copy. Node copies the files, so the target runs without a shell of Unix on every system.
import { copyFileSync, cpSync, readdirSync, rmSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

/** Copies the published cases from the case folder `cases` into the contract folder `contract` of the plugin API. */
export function createPublishedCases(cases, contract) {
  for (const folder of ["sidecars", "layout"]) {
    rmSync(join(contract, folder), { recursive: true, force: true });
    cpSync(join(cases, folder), join(contract, folder), { recursive: true });
  }
  copyFileSync(join(cases, "status-values.json"), join(contract, "status-values.json"));
  for (const folder of ["page-wire", "view-wire"]) {
    for (const name of readdirSync(join(contract, folder))) copyFileSync(join(cases, folder, name), join(contract, folder, name));
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const root = fileURLToPath(new URL("../", import.meta.url));
  createPublishedCases(join(root, "docs/spec/cases"), join(root, "packages/plugin-api/contract"));
}
