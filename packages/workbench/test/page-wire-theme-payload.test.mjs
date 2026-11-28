// The theme payload of a setTheme call is chosen by the page, so a case holds it as a page variable of type object. The reader refuses a
// literal payload and names the case file, a recording writes the payload as theme-<n>, and a page variable accepts any token set of its
// type (docs/spec/cases/page-wire/README.md).
import assert from "node:assert/strict";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import test from "node:test";
import { createWire, readCase } from "../../plugin-api/wire-case.js";
import { SHAPE } from "./runtime/page-wire.js";

const THEME = { scheme: "dark", tokens: { "--bg": "#101117" } };

/** Runs the check with a directory that holds the case file of kase, and removes the directory afterwards. */
function withCaseFile(kase, check) {
  const directory = mkdtempSync(join(tmpdir(), "page-wire-theme-payload-"));
  try {
    writeFileSync(join(directory, `${kase.name}.json`), JSON.stringify(kase));
    check(pathToFileURL(`${directory}/`));
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
}

test("a setTheme payload held as a literal is refused, and the error names the case file", () => {
  const kase = {
    name: "literal-theme",
    description: "A setTheme call whose payload is a literal object.",
    replay: true,
    steps: [{ call: { name: "setTheme", payload: THEME } }, { reply: { result: null } }],
  };
  withCaseFile(kase, (directory) => {
    assert.throws(() => readCase(directory, "literal-theme", SHAPE), /literal-theme\.json: .*setTheme/);
  });
});

test("a recording writes the setTheme payload as a page variable theme-1 with its example", () => {
  const saved = process.env.PAGE_WIRE_RECORD;
  process.env.PAGE_WIRE_RECORD = "theme-recording";
  try {
    const wire = createWire("theme-recording", { name: "theme-recording", replay: true, steps: [] }, SHAPE);
    const outcome = wire.match(wire.onTheWire({ name: "setTheme", payload: THEME }));
    assert.equal(outcome.error, undefined);
    assert.deepEqual(wire.recorded, [{ call: { name: "setTheme", payload: "$theme-1" } }, { reply: { result: null } }]);
    assert.deepEqual(wire.recordedVariables, { "theme-1": { type: "object", example: THEME, source: "page" } });
  } finally {
    if (saved === undefined) delete process.env.PAGE_WIRE_RECORD;
    else process.env.PAGE_WIRE_RECORD = saved;
  }
});

test("a page variable payload accepts a token set of any content of its type", async () => {
  const kase = {
    name: "theme-variable",
    description: "A setTheme call whose payload is the page variable theme-1.",
    replay: true,
    variables: { "theme-1": { type: "object", example: THEME, source: "page" } },
    steps: [{ call: { name: "setTheme", payload: "$theme-1" } }, { reply: { result: null } }],
  };
  const wire = createWire("theme-variable", kase, SHAPE);
  const withNewToken = { scheme: "dark", tokens: { "--bg": "#101117", "--order-badge-font-stack": "x" } };
  assert.equal(wire.match(wire.onTheWire({ name: "setTheme", payload: withNewToken })).error, undefined);
  await wire.finish();
});
