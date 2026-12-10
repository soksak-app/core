// A progress bar keeps the space outside it that the spec gives, on every host, as the bar of a notice entry stands below its text
// (F1987-60.01).
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { readSpec, TARGETS } from "../generate-components.mjs";

const DECLARATION = JSON.parse(readFileSync(new URL("../../packages/workbench/workbench.json", import.meta.url), "utf8"));
const NOTICE = JSON.parse(readFileSync(new URL("../../docs/spec/components/notice.json", import.meta.url), "utf8"));
const write = (target, comment) => TARGETS.find((each) => each.target === target && each.comment === comment).write;
const bar = (margin) => {
  const raw = structuredClone(NOTICE.components.find((each) => each.name === "noticeProgressBar"));
  if (margin === undefined) delete raw.look.margin;
  else raw.look.margin = margin;
  return raw;
};
const read = (raw) => readSpec({ components: [raw] }, DECLARATION)[0];

test("the page, mygo and gpuikit write the margin of a progress bar", () => {
  const part = read(bar(["notice-act-top", "u-0", "u-0", "u-0"]));
  assert.match(write("page", "css")(part), /\.notice-center__progress\{display:flex;margin:var\(--notice-act-top\) 0 0 0;/);
  assert.match(write("mygo", "go")(part), /\.Margin\(float32\(s\.options\.Declared\.ChromeNumber\("notice-act-top", "px"\)\), 0, 0, 0\)/);
  assert.match(write("gpuikit", "rust")(part), /\.mt\(self\.look\.length\("notice-act-top"\)\)/);
  assert.doesNotMatch(write("page", "css")(read(bar(undefined))), /margin/);
});

test("the reader refuses a margin of a progress bar that is no list of steps or chrome metrics", () => {
  assert.throws(() => read(bar([])), /the look margin of a progress bar holds one to four sides/);
  assert.throws(() => read(bar(["nothing"])), /the look margin side nothing is no step u- of the scale and no chrome metric/);
});

test("no hand rule places the bar of a notice entry", () => {
  const css = readFileSync(new URL("../../packages/workbench/app.css", import.meta.url), "utf8");
  assert.doesNotMatch(css, /\.notice-center__body > \.notice-center__progress/);
});
