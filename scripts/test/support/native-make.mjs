// The checks of the commands that the make files print that the native make tests share.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const workspace = fileURLToPath(new URL("../../../", import.meta.url));
// The make of Windows prints each line of `make -n` with \r\n and names cargo as cargo.exe, so the check splits the lines at /\r?\n/
// and reads a Cargo command of either name (docs/spec/hosts.md#structure-checks).
const CARGO_BUILD = String.raw`\bcargo(?:\.exe)? build\b`;
// The staging and the checks of core build, pack and read no plugin or sidecar repository and pass no registry of their own.
export const NO_PLUGIN_REPOSITORY = /--registry-index|\.\.\/(?:plugins|sidecars)\b|\bregistry use\b/;

/** Checks that `make -n target` with variables expands to one app build and one bundled CLI build, each with the feature list whole. */
export function assertGpuikitFeatures(target, variables, features) {
  const output = execFileSync("make", ["-n", "-o", "check-cargo", "-o", "build-native", "-o", "build", "-o", "copy-frontend-gpuikit", ...variables, target], {
    cwd: workspace, encoding: "utf8",
  });
  const cargo = output.split(/\r?\n/).filter((line) => new RegExp(`${CARGO_BUILD}.*-p (?:sok-gpuikit|soksak-sok)(?:\\s|$)`).test(line));
  assert.equal(cargo.length, 2, `${target} ${variables.join(" ")} must expand to one app build and one bundled CLI build:\n${output}`);
  for (const command of cargo) {
    // The arguments of cargo build up to the copy of the bundled CLI: the feature lists, and every other argument that is not
    // --locked, --release or the package.
    const words = command.replace(new RegExp(`^.*?${CARGO_BUILD}`), "").replace(/&&.*$/, "").trim().split(/\s+/);
    const lists = [];
    const others = [];
    for (let index = 0; index < words.length; index += 1) {
      if (words[index] === "--features") lists.push(words[++index]);
      else if (words[index] === "-p") index += 1;
      else if (!["--locked", "--release"].includes(words[index])) others.push(words[index]);
    }
    assert.deepEqual({ lists, others }, { lists: [features], others: [] }, `${target} ${variables.join(" ")}: ${command}`);
  }
}
