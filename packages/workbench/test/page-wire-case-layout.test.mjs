// Every committed page-wire case has the layout that the recorder writes: JSON with two-space indentation, one member per line and a final
// newline, so a recording that rewrites a case changes only the lines of its content (docs/spec/cases/page-wire/README.md).
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import test from "node:test";

test("every committed page-wire case has the canonical layout of the recorder", () => {
  const directory = new URL("../../../docs/spec/cases/page-wire/", import.meta.url);
  const offenders = readdirSync(directory).filter((name) => name.endsWith(".json")).filter((name) => {
    const text = readFileSync(new URL(name, directory), "utf8");
    return text !== `${JSON.stringify(JSON.parse(text), null, 2)}\n`;
  });
  assert.deepEqual(offenders, [], `${offenders.length} cases are not in the canonical layout`);
});

// A recording writes a start case start-<hash> for the case that it records, so a start case that no case names is left from a recording
// that the case has since replaced, and no replay reads it (docs/spec/cases/page-wire/README.md).
test("every recorded start case is the start of a committed case", () => {
  const directory = new URL("../../../docs/spec/cases/page-wire/", import.meta.url);
  const names = readdirSync(directory).filter((name) => name.endsWith(".json"));
  const named = new Set(names.map((name) => JSON.parse(readFileSync(new URL(name, directory), "utf8")).start).filter((start) => start !== undefined));
  const unnamed = names.map((name) => name.slice(0, -".json".length)).filter((name) => /^start-[0-9a-f]{8}$/.test(name) && !named.has(name));
  assert.deepEqual(unnamed, [], `${unnamed.length} start cases are the start of no case`);
});

// The host answers a folder check with the canonical root of the asked folder (docs/spec/projects.md#project-home), so a case whose reply
// names another root states a host that this repository does not have. A test about a folder whose canonical root differs is listed here
// with the reason.
const OTHER_ROOT_CASES = {
  "home-removed-project": "the host resolves the missing root of a removed project to another folder, which the home reads as a missing folder",
};

test("a projectFolder reply names the root of the folder that its call asks for", () => {
  const directory = new URL("../../../docs/spec/cases/page-wire/", import.meta.url);
  const offenders = [];
  for (const name of readdirSync(directory).filter((file) => file.endsWith(".json"))) {
    const kase = JSON.parse(readFileSync(new URL(name, directory), "utf8"));
    const value = (text) => (typeof text === "string" && text.startsWith("$") ? kase.variables?.[text.slice(1)]?.example ?? text : text);
    kase.steps.forEach((step, index) => {
      if (step.call?.name !== "projectFolder" || Object.hasOwn(OTHER_ROOT_CASES, name.slice(0, -".json".length))) return;
      const root = kase.steps[index + 1]?.reply?.result?.root;
      if (root !== undefined && value(root) !== value(step.call.payload)) offenders.push(`${name} step ${index}: ${step.call.payload} answered with ${root}`);
    });
  }
  assert.deepEqual(offenders, [], `${offenders.length} folder checks are answered with another root`);
});

// A producer without windows runs only the calls log and workspace, so a case that it replays holds no other call; a case with another
// call declares window: true, or its start case does, or it has replay false with its reason (docs/spec/cases/page-wire/README.md).
test("a case that a producer without windows replays holds only the calls log and workspace", () => {
  const directory = new URL("../../../docs/spec/cases/page-wire/", import.meta.url);
  const read = (name) => JSON.parse(readFileSync(new URL(`${name}.json`, directory), "utf8"));
  const offenders = [];
  for (const name of readdirSync(directory).filter((file) => file.endsWith(".json")).map((file) => file.slice(0, -".json".length))) {
    const kase = read(name);
    if (kase.replay !== true || kase.window === true || (kase.start !== undefined && read(kase.start).window === true)) continue;
    const others = [...new Set(kase.steps.map((step) => step.call?.name).filter((call) => call !== undefined && call !== "log" && call !== "workspace"))];
    if (others.length > 0) offenders.push(`${name}.json: ${others.join(", ")}`);
  }
  assert.deepEqual(offenders, [], `${offenders.length} cases that a producer without windows replays hold other calls`);
});
