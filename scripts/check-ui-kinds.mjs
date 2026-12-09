// Checks the plugin UI kind fixtures (docs/spec/cases/ui-kinds/<kind>.json, docs/spec/host-parity.md#components-from-one-spec)
// against the writers of scripts/generate-components.mjs: each case is a part of the component spec with, per host, the fragments
// its writer emits, or the refusal of the reader. It runs only the page, mygo and gpuikit writers in this process, starts no
// process and does not reach the writer of the plugin binding.
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { DECLARATION, readSpec, TARGETS } from "./generate-components.mjs";

const ROOT = fileURLToPath(new URL("../", import.meta.url));
export const UI_KINDS_DIR = "docs/spec/cases/ui-kinds";

const write = (target, comment) => TARGETS.find((each) => each.target === target && each.comment === comment).write;
// The page host writes a factory and its rules, so its fragments are read in both.
const WRITERS = Object.freeze({ page: (part) => `${write("page", "js")(part)}\n${write("page", "css")(part)}`, mygo: write("mygo", "go"),
  gpuikit: write("gpuikit", "rust") });

/** The findings of the fixtures, each {file, kind, name, failure}: [{file, fixture}] read against declaration. */
export function uiKindFindings(fixtures, declaration) {
  const findings = [];
  for (const { file, fixture } of fixtures) {
    if (!Array.isArray(fixture.cases) || fixture.cases.length === 0) {
      findings.push({ file, name: null, failure: "the fixture has no cases" });
      continue;
    }
    for (const each of fixture.cases) {
      const found = (failure) => findings.push({ file, name: each.name, failure });
      let part;
      try {
        part = readSpec({ components: [each.part] }, declaration)[0];
      } catch (error) {
        if (!each.refusal) found(`the reader refuses: ${error.message}`);
        else if (!error.message.includes(each.refusal)) found(`the reader refuses with another message: ${error.message}`);
        continue;
      }
      if (each.refusal) {
        found(`the reader takes the part, which the case wants refused with "${each.refusal}"`);
        continue;
      }
      const hosts = Object.keys(each.expect ?? {});
      for (const host of ["page", "mygo", "gpuikit"]) if (!hosts.includes(host)) found(`the case expects nothing of the host ${host}`);
      for (const host of hosts) {
        const writer = WRITERS[host];
        if (!writer) {
          found(`the host ${host} has no writer`);
          continue;
        }
        let text;
        try {
          text = writer(part);
        } catch (error) {
          found(`the ${host} writer refuses: ${error.message}`);
          continue;
        }
        for (const fragment of each.expect[host]) if (!text.includes(fragment)) found(`the ${host} writer does not emit ${fragment}`);
      }
    }
  }
  return findings;
}

/** The fixtures of the folder UI_KINDS_DIR of root, as [{file, fixture}]. */
export function repositoryUiKinds(root = ROOT) {
  const dir = join(root, UI_KINDS_DIR);
  return readdirSync(dir).filter((name) => name.endsWith(".json")).sort().map((file) => ({ file, fixture: JSON.parse(readFileSync(join(dir, file), "utf8")) }));
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  const declaration = JSON.parse(readFileSync(join(ROOT, DECLARATION), "utf8"));
  const fixtures = repositoryUiKinds();
  const findings = uiKindFindings(fixtures, declaration);
  for (const each of findings) console.error(`${UI_KINDS_DIR}/${each.file} ${each.name ?? ""}: ${each.failure}`);
  if (findings.length > 0) process.exit(1);
  console.log(`ui-kinds: ${fixtures.length} fixtures, ${fixtures.reduce((sum, each) => sum + each.fixture.cases.length, 0)} cases pass`);
}
