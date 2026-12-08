#!/usr/bin/env node
// Copies the published contract case files of @soksak/plugin-api from docs/spec/cases with the same bytes (make create-published-cases):
// the sidecar and layout folders with every file and folder under them, the status value cases, and each published page-wire and
// view-wire file from its case file. A published folder holds only what its case folder holds, so a file that the specification
// removed is removed from the copy. Node copies the files, so the target runs without a shell of Unix on every system.
import { copyFileSync, cpSync, readdirSync, rmSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = fileURLToPath(new URL("../", import.meta.url));
const CASES = join(ROOT, "docs/spec/cases");
const CONTRACT = join(ROOT, "packages/plugin-api/contract");

for (const folder of ["sidecars", "layout"]) {
  rmSync(join(CONTRACT, folder), { recursive: true, force: true });
  cpSync(join(CASES, folder), join(CONTRACT, folder), { recursive: true });
}
copyFileSync(join(CASES, "status-values.json"), join(CONTRACT, "status-values.json"));
for (const folder of ["page-wire", "view-wire"]) {
  for (const name of readdirSync(join(CONTRACT, folder))) copyFileSync(join(CASES, folder, name), join(CONTRACT, folder, name));
}
