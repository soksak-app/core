// The callers of the toast stack draw no element of their own (F1987-25.30): mountNoticeView of the page, drawErrorToasts of mygo and
// error_toasts of gpuikit compose the generated parts of docs/spec/components/toast.json and give them the model, the commands, the
// focus and the measured sizes of the layout, which is placement and not drawing. So the inventory names none of them as a place where
// toastStack is drawn, and coverage counts the part as drawn from the spec where its blocks are.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { symbolLength, symbolLine } from "../component-coverage.mjs";

const REPOSITORY = fileURLToPath(new URL("../../", import.meta.url));
const read = (file) => readFileSync(join(REPOSITORY, file), "utf8");
/** The text of symbol in file, as the coverage tool finds it. */
const body = (file, symbol) => {
  const text = read(file);
  const start = symbolLine(text, file, symbol);
  assert.ok(start >= 0, `${file} defines ${symbol}`);
  return text.split("\n").slice(start, start + symbolLength(text, file, start)).join("\n");
};

test("the callers of the toast stack draw no element of their own", () => {
  const page = body("packages/workbench/notice-view.js", "mountNoticeView");
  for (const made of page.matchAll(/(\w+)\(document\.createElement\("div"\)\)/g)) assert.match(made[1], /^toast\w*Element$/, made[0]);
  assert.doesNotMatch(page, /\.style\.|className\s*=|classList\.add/, "the page caller sets no look");
  const mygo = body("packages/workbench-mygo/src/errors_screen.go", "drawErrorToasts");
  assert.doesNotMatch(mygo, /ui\.(Row|Column|Box|Text|Stack)\(/, "the mygo caller draws no element");
  const gpuikit = body("packages/workbench-gpuikit/src/screens.rs", "error_toasts");
  assert.doesNotMatch(gpuikit, /\bdiv\(\)/, "the gpuikit caller draws no element");
});

test("the inventory names no caller of the toast stack as a place where it is drawn", () => {
  const inventory = JSON.parse(read("docs/spec/component-inventory.json"));
  const stack = inventory.parts.find((part) => part.name === "toastStack");
  const symbols = ["page", "mygo", "gpuikit"].flatMap((host) => stack[host].map((place) => place.symbol));
  for (const caller of ["mountNoticeView", "drawErrorToasts", "error_toasts"]) assert.ok(!symbols.includes(caller), caller);
});
