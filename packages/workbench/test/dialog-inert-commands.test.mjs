// Checks the refusal of the commands behind a dialog (docs/spec/plugins.md#dialogs): every command whose declaration in exposure.json
// carries inert true is refused while the window shows a dialog or a modal, after the check of its parameters and before its handler,
// and a command without the mark runs.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { JSDOM } from "jsdom";
import { selectPageWire } from "@soksak/runtime";

const dom = new JSDOM("<body></body>", { url: "https://example.test/" });
globalThis.window = dom.window;
globalThis.document = dom.window.document;

// The trace module reads the host wire when it is imported, so the modules are imported while a case without calls is selected.
const imports = selectPageWire("dialog-inert-commands-imports");
const { createRegistry } = await import("../exposure.js");
await imports.finish();

/** sample returns a value that the schema takes, built from the first type or the first enum value and the required members. */
function sample(schema) {
  if (Array.isArray(schema.enum)) return schema.enum[0];
  const type = Array.isArray(schema.type) ? schema.type[0] : schema.type;
  switch (type) {
    case "object":
      // default: a schema without required requires no member.
      return Object.fromEntries((schema.required ?? []).map((member) => [member, sample(schema.properties[member])]));
    case "array": return [];
    case "string": return "x";
    case "number": case "integer": return 0;
    case "boolean": return false;
    default: return null;
  }
}

const declarations = () => JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")).exposes;

// contract: dialog.inert-commands-refused
test("every command that its declaration marks inert is refused while the window shows a dialog, and runs its handler otherwise", async () => {
  const exposes = declarations();
  const marked = exposes.commands.filter((command) => command.inert === true);
  for (const name of ["core.settings.open", "core.settings-tab.nav", "core.plugins.browse", "core.plugins.show-updates", "core.debug.open", "core.card.menu"]) {
    assert.ok(marked.some((command) => command.name === name), `${name} is marked inert`);
  }
  const made = createRegistry();
  made.declare("core", exposes);
  const ran = [];
  for (const { name } of [...marked, { name: "core.notices.read-all" }]) made.command(name, () => { ran.push(name); return null; });
  let refusal = "the window shows the dialog edit of probe";
  made.configure({ dialogRefusal: () => refusal });
  for (const { name, params } of marked) {
    await assert.rejects(made.run(name, sample(params)), { message: refusal }, name);
  }
  assert.deepEqual(ran, [], "no handler of a marked command ran behind the dialog");
  assert.equal(await made.run("core.notices.read-all", {}), null, "a command without the mark runs behind the dialog");
  await assert.rejects(made.run("core.settings-tab.nav", { unknown: 1 }), { message: "command core.settings-tab.nav: unknown parameter unknown" },
    "the parameters are checked before the refusal");
  refusal = null;
  ran.length = 0;
  for (const { name, params } of marked) await made.run(name, sample(params));
  assert.deepEqual(ran, marked.map(({ name }) => name), "every marked command runs while the window shows no dialog");
});
