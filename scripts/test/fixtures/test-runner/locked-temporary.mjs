// Makes a folder `locked-*` with the entry `entry` in the temporary folder that the test runner gives this process, names it in the
// file `made` of the folder that OUT names, and makes it read-only for every user (lockFolder), so the runner cannot remove the entry.
import { mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { lockFolder } from "../platform/read-only-folder.mjs";

const made = mkdtempSync(join(tmpdir(), "locked-"));
writeFileSync(join(made, "entry"), "");
writeFileSync(join(process.env.OUT, "made"), made);
lockFolder(made, 0o500);
