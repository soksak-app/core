// How Chrome puts a measured text width on its layout grid (docs/spec/spec-layout.md#leaves, F2183): each text is laid out in a box of
// max-content width and its width is compared with the advance that canvas measureText gives for the same font, the width that the
// shaper gave before layout. The box is on the LayoutUnit grid, 1/64 of a CSS pixel; the test states the rounding that every host takes
// for a measured leaf (up, to the next 1/64). This test spawns Chrome.
import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import { existsSync, mkdirSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { JSDOM } from "jsdom";

const REPOSITORY = fileURLToPath(new URL("../../../", import.meta.url));
const BROWSER = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";
const PROFILE = join(REPOSITORY, "build/spec-layout/profile");

const TEXTS = ["head", "line", "foot", "send", "전송", "아직 대화가 없습니다.", "Mono 01", "i", "W", "a long caption of a room"];
const PAGE = `<!doctype html><html><body style="margin:0"><script>
const font = "13px -apple-system, sans-serif";
const ctx = document.createElement("canvas").getContext("2d");
ctx.font = font;
const out = ${JSON.stringify(TEXTS)}.map((text) => {
  const span = document.createElement("span");
  span.style.cssText = "position:absolute;white-space:nowrap;width:max-content;font:" + font;
  span.textContent = text;
  document.body.append(span);
  return { text, box: span.getBoundingClientRect().width, advance: ctx.measureText(text).width };
});
document.body.dataset.out = JSON.stringify(out);
</script></body></html>`;

async function measured() {
  assert.ok(existsSync(BROWSER), `the layout grid is read in ${BROWSER}, which is not installed`);
  mkdirSync(PROFILE, { recursive: true });
  const address = `data:text/html;base64,${Buffer.from(PAGE).toString("base64")}`;
  const dumped = await new Promise((done, fail) => execFile(BROWSER, ["--headless=new", "--disable-gpu", "--no-first-run",
    `--user-data-dir=${PROFILE}`, "--virtual-time-budget=2000", "--dump-dom", address],
  { encoding: "utf8", maxBuffer: 1 << 24 }, (error, stdout) => (error ? fail(error) : done(stdout))));
  const attribute = /data-out="([^"]*)"/.exec(dumped);
  assert.ok(attribute, "the browser wrote no widths");
  const { window } = new JSDOM(`<p title="${attribute[1]}"></p>`);
  return JSON.parse(window.document.querySelector("p").title);
}

test("Chrome lays a measured text width out at the next 1/64 of a pixel up", async () => {
  const failures = [];
  const all = await measured();
  // The rule is told apart from rounding to the nearest 1/64 only by a text whose advance lies in the lower half of a 1/64 step.
  assert.ok(all.some(({ advance }) => Math.ceil(advance * 64 - 1e-6) !== Math.round(advance * 64)), "no text tells rounding up from rounding to the nearest");
  for (const { text, box, advance } of all) {
    if (box * 64 !== Math.round(box * 64)) failures.push(`${text}: the box ${box} is not on the 1/64 grid`);
    const up = Math.ceil(advance * 64 - 1e-6) / 64;
    if (box !== up) failures.push(`${text}: the box is ${box}, the advance ${advance} up to 1/64 is ${up}, to the nearest ${Math.round(advance * 64) / 64}`);
  }
  assert.deepEqual(failures, []);
});
