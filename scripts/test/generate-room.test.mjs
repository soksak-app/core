// The room family of the components spec (F1987-6.81 and after, docs/spec/host-parity.md#targets-of-the-generator): the views of the
// clubhouse plugin draw the parts of docs/spec/components/room.json through the plugin kit (ui-room.js, ui-room-style.js), and no
// workbench draws them. This test runs only the page writers of scripts/generate-components.mjs and reads the files of the repository; it
// starts no process and does not reach the writer of the plugin binding.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { blocksOf, readSpec, TARGETS } from "../generate-components.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const read = (path) => readFileSync(join(REPOSITORY, path), "utf8");
const DECLARATION = JSON.parse(read("packages/workbench/workbench.json"));
const write = (target, comment) => TARGETS.find((each) => each.target === target && each.comment === comment).write;
const pageJs = write("page", "js");
const pageCss = write("page", "css");
const mygo = write("mygo", "go");
const gpuikit = write("gpuikit", "rust");
const one = (component) => readSpec({ components: [component] }, DECLARATION)[0];

/** A dot of state whose tone none draws an inset ring of the width bw in muted and no fill. */
const ringDot = (change = {}) => ({
  name: "sampleRingDot",
  family: "room",
  summary: "a sample dot of a member state",
  element: null,
  role: null,
  params: [{ name: "state", kind: "tone", tones: { work: "rail", none: { ring: "muted" } }, default: "edge" }],
  parts: { kind: "dot" },
  look: { diameter: "u-3", fill: "state" },
  states: [],
  behaviors: [],
  targets: { page: { class: "sample-ring-dot" } },
  ...change,
});

// A value of a tone of a dot may draw an inset ring of the width bw in a theme token in place of a fill, as the dot of a member without
// an open session (F1987-6.81).
test("the reader takes a ring tone of a dot and refuses a ring of no token and a ring on a box", () => {
  assert.doesNotThrow(() => one(ringDot()));
  assert.doesNotThrow(() => one(ringDot({ params: [{ name: "state", kind: "tone", tones: { work: "rail" }, default: { ring: "muted" } }] })));
  for (const [component, refusal] of [
    [ringDot({ params: [{ name: "state", kind: "tone", tones: { none: { ring: "mute" } }, default: "edge" }] }), /the tone none of state is a ring of mute, which is no theme token/],
    [ringDot({ params: [{ name: "state", kind: "tone", tones: { none: { ring: "muted", fill: "rail" } }, default: "edge" }] }), /the tone none of state has the unknown field fill/],
    [ringDot({ params: [{ name: "state", kind: "tone", tones: { work: "rail" }, default: { ring: "mute" } }] }), /the parameter state defaults to a ring of mute, which is no theme token/],
    [{ ...ringDot(), parts: { kind: "text", text: "text" }, params: [...ringDot().params, { name: "text", kind: "text" }],
      look: { scale: "text-small-at-base", fill: "state", padding: ["u-1"], radius: "r-3" } }, /the tone parameter state draws a ring, which only a dot draws/],
  ]) {
    assert.throws(() => one(component), refusal);
  }
});

test("a ring tone of a dot on the page is an inset shadow of the width bw and no background", () => {
  assert.equal(pageCss(one(ringDot())), [
    ".sample-ring-dot{flex:none;width:var(--u-3);height:var(--u-3);border-radius:var(--circle);background:var(--edge)}",
    '.sample-ring-dot[data-state="work"]{background:var(--rail)}',
    '.sample-ring-dot[data-state="none"]{background:none;box-shadow:inset 0 0 0 var(--bw) var(--muted)}',
  ].join("\n"));
  const ringDefault = one(ringDot({ params: [{ name: "state", kind: "tone", tones: { work: "rail" }, default: { ring: "muted" } }] }));
  assert.match(pageCss(ringDefault), /^\.sample-ring-dot\{flex:none;width:var\(--u-3\);height:var\(--u-3\);border-radius:var\(--circle\);background:none;box-shadow:inset 0 0 0 var\(--bw\) var\(--muted\)\}\n\.sample-ring-dot\[data-state="work"\]\{background:var\(--rail\);box-shadow:none\}$/);
});

// mygo and gpuikit draw no part of the room; their writers name the ring as not written rather than draw a fill in its place.
test("the writers of mygo and gpuikit refuse a ring tone, which they do not draw yet", () => {
  for (const writer of [mygo, gpuikit]) assert.throws(() => writer(one(ringDot())), /sampleRingDot: the (mygo|gpuikit) writer of a ring tone is not written yet \(F1987-6\.81\)/);
});

// ---- the room spec in the files of the page ------------------------------------------------------------------------------------------

/** The components of the room spec, read when a test asks, so a missing spec fails the tests of the room only. */
const roomComponents = () => readSpec({ components: JSON.parse(read("docs/spec/components/room.json")).components }, DECLARATION);
const byName = (name) => roomComponents().find((component) => component.name === name);
/** The text between the markers of the block name of the file path, without the markers. */
const blockText = (path, name) => {
  const text = read(path);
  const block = blocksOf(text, path).get(name);
  assert.ok(block !== undefined, `${path} has the block ${name}`);
  return text.split("\n").slice(block.start + 1, block.end).join("\n");
};

test("every component of the room spec stands in its blocks of components-room.js and room.css as the page writers give it", () => {
  for (const component of roomComponents()) {
    assert.equal(blockText("packages/workbench/components-room.js", component.name), pageJs(component));
    assert.equal(blockText("packages/workbench/room.css", component.name), pageCss(component));
  }
});

test("the state dot of a member is a dot u-3: work rail, wait warn, idle edge, none a ring of muted", () => {
  const dot = byName("roomStateDot");
  assert.deepEqual(dot.look, { diameter: "u-3", fill: "state" });
  assert.deepEqual(dot.params, [{ name: "state", kind: "tone", tones: { work: "rail", wait: "warn", idle: "edge", none: { ring: "muted" } }, default: "edge" }]);
  assert.equal(dot.targets.page.class, "room-dot");
});
