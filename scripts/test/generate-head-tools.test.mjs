// The stages of the tools of a head come from the spec (F1987-60.02): the page folds the tool row into ⋯ by data-tools and keeps the
// kept tools beside it, for the card head and the group head alike.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { readSpec, TARGETS } from "../generate-components.mjs";

const DECLARATION = JSON.parse(readFileSync(new URL("../../packages/workbench/workbench.json", import.meta.url), "utf8"));
const CARD = JSON.parse(readFileSync(new URL("../../docs/spec/components/card.json", import.meta.url), "utf8"));
const page = TARGETS.find((each) => each.target === "page" && each.comment === "css").write;
const head = (tools) => {
  const raw = structuredClone(CARD.components.find((each) => each.name === "cardHead"));
  if (tools === undefined) delete raw.look.tools;
  else raw.look.tools = tools;
  return raw;
};
const read = (raw) => readSpec({ components: [raw] }, DECLARATION)[0];

test("the page writes the stages of the tools of the card head and the group head", () => {
  const css = page(read(head(CARD.components.find((each) => each.name === "cardHead").look.tools))).split("\n");
  for (const rule of [
    ":is(.chrome,.group__head) > .chrome__more{display:none;margin-left:auto}",
    ":is(.chrome,.group__head):is([data-tools=menu],[data-tools=all]) > .chrome__more{display:inline-flex;margin-left:0}",
    ":is(.chrome,.group__head)[data-tools=all] .chrome__acts{display:none}",
    ":is(.chrome,.group__head)[data-tools=menu] .chrome__acts > :not([data-do=fullscreen]):not([data-do=leader]){display:none}",
    ":is(.chrome,.group__head)[data-tools=menu]:not([data-mark=leader]) .chrome__acts > [data-do=leader]{display:none}",
    ".chrome__badge{margin-left:auto}",
  ]) assert.ok(css.includes(rule), rule);
  assert.ok(!page(read(head(undefined))).includes("chrome__more"));
});

test("the reader refuses tools of a head without classes or with a lead that is not kept", () => {
  const tools = CARD.components.find((each) => each.name === "cardHead").look.tools;
  assert.throws(() => read(head({ ...tools, more: "" })), /the look tools more is the class of a part/);
  assert.throws(() => read(head({ ...tools, lead: "close" })), /the look tools lead close is no kept tool/);
});

test("no hand rule folds the tools of a head", () => {
  const css = readFileSync(new URL("../../packages/workbench/app.css", import.meta.url), "utf8");
  const block = css.slice(css.indexOf("/* generated:begin cardHead"), css.indexOf("/* generated:end cardHead */"));
  assert.doesNotMatch(css.replace(block, ""), /^(:is\(\.chrome,\.group__head\)|\.chrome__badge\{)/m);
});
