// The components of docs/spec/components.json are written into each workbench by scripts/generate-components.mjs
// (docs/spec/host-parity.md#components-from-one-spec). These tests hold the tracked blocks to the spec, hold the written components to
// what the hand-written components drew, and hold the reader and the comparison to their refusals and findings.
import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { blocksOf, componentFindings, componentOutputs, readSpec, repositorySpec } from "../generate-components.mjs";
import { cssBlocks } from "../generate-view-ui.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const read = (path) => readFileSync(join(REPOSITORY, path), "utf8");

test("the generated blocks of every workbench are what docs/spec/components.json gives", () => {
  assert.deepEqual(componentFindings(), []);
});

/** A document whose elements keep the fields that the factories write, and print them as the page would. */
function fakeDocument() {
  return {
    createElement(tag) {
      const el = { tag, className: "", type: undefined, dataset: {}, textContent: "" };
      el.toString = () => {
        const attributes = [`class="${el.className}"`];
        if (el.type !== undefined) attributes.push(`type="${el.type}"`);
        for (const [key, value] of Object.entries(el.dataset)) attributes.push(`data-${key}="${value}"`);
        return `<${tag} ${attributes.join(" ")}>${el.textContent}</${tag}>`;
      };
      return el;
    },
  };
}

test("the page factories of statusText and statusButton draw the elements that the hand-written factories drew", async () => {
  const { statusTextElement, statusButtonElement } = await import("../../packages/workbench/components-bars.js");
  const doc = fakeDocument();
  // The elements of the hand-written factories of components-bars.js before F1987, for the calls of statusbar.js.
  assert.equal(String(statusTextElement(doc, "", "core.statusbar.project")), '<span class="statusbar__item" data-expose="core.statusbar.project"></span>');
  assert.equal(String(statusTextElement(doc)), '<span class="statusbar__item"></span>');
  assert.equal(String(statusButtonElement(doc, "+ 새 창", "core.home.status.new")),
    '<button class="statusbar__item" type="button" data-expose="core.home.status.new">+ 새 창</button>');
});

/** The declarations of the rules of app.css whose selector is selector, as property → value. */
function declarationsOf(css, selector) {
  const found = new Map();
  for (const { prelude, body } of cssBlocks(css)) {
    if (!prelude.split(",").map((part) => part.trim()).includes(selector)) continue;
    for (const declaration of body.split(";").filter((text) => text.trim() !== "")) {
      const colon = declaration.indexOf(":");
      found.set(declaration.slice(0, colon).trim(), declaration.slice(colon + 1).trim());
    }
  }
  return found;
}

test("the page rules of statusText and statusButton draw what the bar, the body and the button rules drew", () => {
  const css = read("packages/workbench/app.css");
  const bar = declarationsOf(css, ".statusbar");
  const body = declarationsOf(css, "body");
  // The body sets its line height in the font shorthand: var(--size)/var(--line-height) var(--font).
  const bodyLine = /\/(var\(--[\w-]+\))/.exec(body.get("font"))[1];
  const item = declarationsOf(css, ".statusbar__item");
  for (const rule of [item, declarationsOf(css, "button.statusbar__item")]) {
    assert.equal(rule.get("font-family"), bar.get("font-family"), "an item draws another font than its bar");
    assert.equal(rule.get("font-size"), bar.get("font-size"), "an item draws another size than its bar");
    assert.equal(rule.get("line-height"), bodyLine, "an item draws another line than the page");
  }
  assert.equal(item.get("color"), undefined, "a text item takes the color of its bar");
  // The rules of the button of the bar before F1987: .statusbar button and .statusbar button:hover.
  const button = declarationsOf(css, "button.statusbar__item");
  for (const [property, value] of [["border", "0"], ["background", "none"], ["padding", "0"], ["color", "var(--fg2)"], ["cursor", "pointer"]]) {
    assert.equal(button.get(property), value, `the button of the bar draws ${property} ${button.get(property)}`);
  }
  assert.deepEqual([...declarationsOf(css, "button.statusbar__item:hover")], [["color", "var(--fg)"], ["text-decoration", "underline"]]);
  assert.equal(declarationsOf(css, ".statusbar button").size, 0, "the hand-written rule of the button of the bar stays beside the generated one");
});

/** A spec of one component, changed by change. */
function specWith(change = (component) => component) {
  const spec = JSON.parse(read("docs/spec/components.json"));
  spec.components = [change(structuredClone(spec.components[0]))];
  return spec;
}
const DECLARATION = JSON.parse(read("packages/workbench/workbench.json"));

test("the spec reader refuses an unknown field, a metric that is no chrome metric and a color that is no theme token", () => {
  assert.equal(readSpec(specWith(), DECLARATION).length, 1);
  assert.throws(() => readSpec(specWith((c) => ({ ...c, shadow: 1 })), DECLARATION), /component statusText: the component has the unknown field shadow/);
  assert.throws(() => readSpec(specWith((c) => ({ ...c, look: { ...c.look, size: "statusbar-size" } })), DECLARATION),
    /look size names statusbar-size, which is no chrome metric/);
  assert.throws(() => readSpec(specWith((c) => ({ ...c, look: { ...c.look, color: "fg9" } })), DECLARATION),
    /the look color fg9 is no color parameter and no theme token/);
  assert.throws(() => readSpec(specWith((c) => ({ ...c, behaviors: ["drag"] })), DECLARATION), /has the behavior drag/);
  assert.throws(() => readSpec(specWith((c) => ({ ...c, targets: { ...c.targets, gpuikit: { inherits: ["font"] } } })), DECLARATION),
    /the target gpuikit inherits without a reason/);
});

/** Runs run on a tree that holds the given files under a temporary folder. */
function withTree(files, run) {
  const root = mkdtempSync(join(tmpdir(), "generate-components-test-"));
  try {
    for (const [path, text] of Object.entries(files)) {
      mkdirSync(join(root, dirname(path)), { recursive: true });
      writeFileSync(join(root, path), text);
    }
    run(root);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
}

test("a block that differs from the spec, a missing block and a block of no component are findings, and a write fills each block", () => {
  const components = repositorySpec();
  const { files } = componentOutputs(components);
  const page = "packages/workbench/components-bars.js";
  const changed = { ...files, [page]: files[page].replace('el.className = "statusbar__item"', 'el.className = "statusbar__other"') };
  withTree(changed, (root) => {
    const { findings, files: written } = componentOutputs(components, root);
    assert.ok(findings.some((finding) => /generated block statusText differs from docs\/spec\/components.json/.test(finding)), findings.join("\n"));
    assert.deepEqual(written, files, "a write does not restore the blocks");
  });
  const [path, text] = Object.entries(files)[0];
  const lines = text.split("\n");
  const { start, end } = blocksOf(text, path).get("statusText");
  const without = [...lines.slice(0, start), ...lines.slice(end + 1)].join("\n");
  withTree({ ...files, [path]: `${without}\n// generated:begin oldText\n// generated:end oldText\n` }, (root) => {
    const { findings } = componentOutputs(components, root);
    assert.ok(findings.includes(`${path}: the generated block statusText is missing; mark its place with generated:begin and generated:end lines`), findings.join("\n"));
    assert.ok(findings.includes(`${path}: the generated block oldText names no component of docs/spec/components.json`), findings.join("\n"));
  });
  assert.throws(() => blocksOf("// generated:begin a\n", "x.js"), /x\.js:1: the block a has no end/);
});
