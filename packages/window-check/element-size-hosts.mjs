// Reads the drawn size of each element of the running applications whose configuration folders the arguments name, and prints the
// elements that every application draws with the same text whose width or height differs by more than SIZE_TOLERANCE (F2166). It
// only reads: it sends windows.list and exposure.snapshot through the command line sok of the bundle of each application, the sok
// whose methods match the application, and changes no state. Usage:
//   node packages/window-check/element-size-hosts.mjs <name>=<configuration folder>... [--window main]
// The exit code is 0 when no element differs, 1 when one does and 2 when a reading fails.
import { readFileSync } from "node:fs";
import { join } from "node:path";

import { connectThroughSok } from "@soksak/client";
import { siblingSok } from "./app.mjs";
import { sizeDifferences, sizesOf } from "./element-presence.mjs";

const args = process.argv.slice(2);
const at = args.indexOf("--window");
const window = at >= 0 ? args.splice(at, 2)[1] : "main";
const apps = args.map((arg) => {
  const [name, configDir] = arg.split("=");
  if (!name || !configDir) throw new Error(`${arg} is not <name>=<configuration folder>`);
  return { name, configDir };
});
if (apps.length < 2) throw new Error("name two applications or more");

const sizes = {};
let failed = false;
for (const { name, configDir } of apps) {
  const { executable } = JSON.parse(readFileSync(join(configDir, "endpoint.json"), "utf8"));
  const client = await connectThroughSok({ configDir, sok: siblingSok(executable) });
  try {
    sizes[name] = sizesOf(await client.request("exposure.snapshot", { window }));
    console.log(`${name}: ${Object.keys(sizes[name]).length} drawn elements with text`);
  } catch (error) {
    console.log(`${name}: ${error.message}`);
    failed = true;
  } finally {
    client.close();
    await client.stopped;
  }
}
const differences = sizeDifferences(sizes);
for (const line of differences) console.log(line);
console.log(`${differences.length} size differences`);
process.exitCode = failed ? 2 : differences.length > 0 ? 1 : 0;
