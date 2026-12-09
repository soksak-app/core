// The context flag (F1987-6.87, docs/spec/host-parity.md#components-from-one-spec): a part reads a flag of its holder, as the mention of
// the room takes the text color of the bubble of its owner. Nothing is inherited implicitly: the flag is a parameter of the same name in
// the signature of every host, page included, the caller passes the flag of the holder, and a plan renderer passes it down itself. This
// test runs only the page, mygo and gpuikit writers of scripts/generate-components.mjs on sample components and reads the declaration; it
// starts no process and does not reach the writer of the plugin binding.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { readSpec, TARGETS } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const DECLARATION = JSON.parse(readFileSync(join(REPOSITORY, "packages/workbench/workbench.json"), "utf8"));
const write = (target, comment) => TARGETS.find((each) => each.target === target && each.comment === comment).write;
const one = (component) => readSpec({ components: [component] }, DECLARATION)[0];

/** A mention text of the family room whose flag parameter is owner and whose owner modifier is modifier. */
const mention = (owner, modifiers = [{ modifier: "owner", look: { color: "fg" } }], states = []) => ({
  name: "sampleMention", family: "room", summary: "a mention", element: null, role: null,
  params: [{ name: "text", kind: "text" }, owner], parts: { kind: "text", text: "text" },
  look: { scale: "text-small-at-base", color: "muted" }, modifiers, states, behaviors: [], targets: { page: { class: "sample-mention" } },
});

test("the reader takes context on a flag that a modifier reads and refuses it elsewhere", () => {
  assert.equal(one(mention({ name: "owner", kind: "flag", context: true })).params[1].context, true);
  // A context of a name is one that a holder of a spec surface provides (F1987-6.97); any other value is refused.
  assert.equal(one(mention({ name: "owner", kind: "flag", context: "owner" })).params[1].context, "owner");
  assert.throws(() => one(mention({ name: "owner", kind: "flag", context: 3 })), /the flag parameter owner has the context 3, which is neither true nor a context name/);
  assert.throws(() => one(mention({ name: "owner", kind: "choice", values: ["a", "b"], context: true }, [{ modifier: "owner", value: "a", look: { color: "fg" } }])),
    /the parameter owner has the unknown field context/);
});

test("every host takes the context flag in its signature and draws its modifier", () => {
  const part = one(mention({ name: "owner", kind: "flag", context: true }));
  assert.match(write("page", "js")(part), /\{ text, owner = false \}/);
  assert.match(write("page", "css")(part), /\.sample-mention--owner\{color:var\(--fg\)\}/);
  assert.match(write("mygo", "go")(part), /text string, owner bool\)/);
  assert.match(write("gpuikit", "rust")(part), /\.when\(self\.owner, \|text\| text\.text_color\(self\.look\.palette\.fg\)\)/);
});

test("each host names the context flag as the flag of the holder that the caller passes", () => {
  const part = one(mention({ name: "owner", kind: "flag", context: true }));
  for (const text of [write("page", "js")(part), write("mygo", "go")(part), write("gpuikit", "rust")(part)]) {
    assert.match(text, /owner is the flag of its holder, which the caller passes/);
  }
});
