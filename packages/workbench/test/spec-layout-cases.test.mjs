// The page replay of the shared placement cases of a spec surface (docs/spec/cases/spec-layout.json, F2183): the page renderer draws each
// case with the generated factories into the generated root of a spec surface, as spec-host.js mounts it, seated in the slot of a content
// card of the case size, and each named node must stand at the rect of its case within the tolerance. JSDOM has no layout, so the modules
// of the page run in Google Chrome in headless mode, served from the repository on a loopback port with app.css, the chrome metrics, the
// scale and the default theme tokens on the root; the layout engine places the drawn tree as the spec host places it (spec-place.js), and
// the page writes the rect of each named element into the document it dumps. mygo and gpuikit replay the same file. This test spawns
// Chrome and cargo.
import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { extname, join, normalize } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { JSDOM } from "jsdom";
import { layoutWasm } from "../../../scripts/layout-wasm.mjs";

const REPOSITORY = fileURLToPath(new URL("../../../", import.meta.url));
const CASES = JSON.parse(readFileSync(join(REPOSITORY, "docs/spec/cases/spec-layout.json"), "utf8"));
const DRAWN = JSON.parse(readFileSync(join(REPOSITORY, "docs/spec/cases/spec-layout-drawn.json"), "utf8"));
const BROWSER = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";
// The profile of the browser lives in the build folder of the repository, which git ignores.
const PROFILE = join(REPOSITORY, "build/spec-layout/profile");
const TYPES = { ".js": "text/javascript", ".json": "application/json", ".css": "text/css", ".html": "text/html", ".wasm": "application/wasm" };

// The document of the cases: it draws each case as the page draws a spec surface and writes the rects of its named elements. Its modules
// resolve as in the page, with a runtime of no native host (test/fixtures/spec-layout-runtime).
const PAGE = `<!doctype html><html lang="ko"><head><meta charset="utf-8"><link rel="stylesheet" href="/packages/workbench/app.css">
<script type="importmap">{"imports": {"@soksak/plugin-api": "/packages/plugin-api/index.js", "@soksak/plugin-api/": "/packages/plugin-api/", "@soksak/runtime": "/packages/workbench/test/fixtures/spec-layout-runtime/index.js", "@soksak/workbench/": "/packages/workbench/"}}</script>
<script>addEventListener("unhandledrejection", (e) => { document.documentElement.dataset.failed = String(e.reason?.stack ?? e.reason); });
addEventListener("error", (e) => { document.documentElement.dataset.failed = String(e.message) + " at " + e.filename + ":" + e.lineno; });</script></head><body>
<script type="module">
import { installChromeMetrics } from "/packages/workbench/chrome-metrics.js";
import { cardBodyElement, cardFrameElement, cardHeadElement, cardSpecSurfaceElement, cardStatusElement } from "/packages/workbench/components-card.js";
import { SpecDispatcher, SpecSurface } from "/packages/workbench/spec-surface.js";
import { specLayoutEngine, specLengths, specPlace } from "/packages/workbench/spec-place.js";
import { generatedSpecKinds } from "/packages/workbench/spec-kinds.js";
import { defaultTokens } from "/packages/workbench/theme-tokens.js";
import cases from "/docs/spec/cases/spec-layout.json" with { type: "json" };
const root = document.documentElement;
installChromeMetrics(root);
for (const [name, value] of Object.entries(defaultTokens())) root.style.setProperty(name, value);
const dispatcher = new SpecDispatcher("page", () => {}, generatedSpecKinds());
const solver = await specLayoutEngine("/build/spec-layout/layout.wasm");
const placing = [];
const engines = [];
const cards = cases.cases.map((each, i) => {
  const ctx = { report: () => {}, press: () => {}, select: () => {}, draft: () => {}, commit: () => {}, key: () => false, boxes: new Map() };
  const surface = new SpecSurface("probe", "tab-1", each.spec);
  surface.offer("ui.state", { surface: "tab-1", revision: 1, state: {}, lists: {} }, () => {});
  surface.frame();
  // The card of the case: a content card as cardArticle builds it (head, body slot, status line), of no head and no status height and
  // no border, so its slot is the case size.
  const card = cardFrameElement(document);
  card.style.cssText = "left:0;top:" + i * 1000 + "px;width:" + each.size.w + "px;height:" + each.size.h + "px;border:0;--head-h:0px;--foot-h:0px";
  const slot = cardBodyElement(document);
  const surfaceRoot = cardSpecSurfaceElement(document);
  surfaceRoot.replaceChildren(...dispatcher.draw(document, "tab-1", surface.tree(), ctx));
  slot.append(surfaceRoot);
  card.append(cardHeadElement(document), slot, cardStatusElement(document));
  document.body.append(card);
  // The engine places the drawn tree as the spec host places it (spec-host.js), once the fields fit their text.
  placing.push(() => {
    const { answer } = specPlace(solver, surfaceRoot, surface.tree(), ctx.boxes);
    if (answer.error !== undefined) throw new Error(each.name + ": " + answer.error);
    engines[i] = { rects: answer.rects, boxes: ctx.boxes, root: surfaceRoot };
  });
  return card;
});
// The fields fit their height to their text once they are laid out, as an input of the person fits them.
// A headless page draws no frame while it is hidden, so two layouts stand in for the two frames.
for (const field of document.querySelectorAll("textarea")) field.dispatchEvent(new Event("input"));
document.body.getBoundingClientRect();
for (const run of placing) run();
const out = cards.map((card) => {
  const slot = card.querySelector(".slot").getBoundingClientRect();
  const rects = {};
  for (const el of card.querySelectorAll("[data-expose]")) {
    const r = el.getBoundingClientRect();
    rects[el.dataset.expose] ??= { x: r.x - slot.x, y: r.y - slot.y, w: r.width, h: r.height };
  }
  // Every drawn node of the surface stands in an absolute box of the engine; a box that the engine did not place is a finding.
  for (const el of card.querySelectorAll("[data-layout-kind]")) {
    if (el.style.position !== "absolute") rects["!unplaced " + el.dataset.layoutKind] = { x: 0, y: 0, w: 0, h: 0 };
  }
  return rects;
});
document.body.dataset.rects = JSON.stringify(out);
// The lengths of the page itself: the card of a case sets its head and status heights to 0 for its slot.
document.body.dataset.lengths = JSON.stringify(specLengths(solver, root));
// The rect of the engine and the laid-out box of each placed path of each case, relative to the root of the surface.
document.body.dataset.placed = JSON.stringify(engines.map(({ rects, boxes, root }) => {
  const at = root.getBoundingClientRect();
  return Object.fromEntries(Object.entries(rects).map(([path, r]) => {
    const el = boxes.get(path);
    const b = el?.getBoundingClientRect();
    return [path, { engine: [r.x, r.y, r.w, r.h], page: b === undefined ? null : [b.x - at.x, b.y - at.y, b.width, b.height], kind: el?.dataset.layoutKind ?? null }];
  }));
}));
</script></body></html>`;

/** Serves PAGE at / and the files of the repository below it on a loopback port, and returns the server once it listens. */
async function serve() {
  const server = createServer((request, response) => {
    const path = decodeURIComponent(new URL(request.url, "http://127.0.0.1").pathname);
    if (path === "/") {
      response.writeHead(200, { "content-type": TYPES[".html"] });
      response.end(PAGE);
      return;
    }
    const file = normalize(join(REPOSITORY, path));
    if (!file.startsWith(REPOSITORY) || !existsSync(file)) {
      response.writeHead(404);
      response.end();
      return;
    }
    // default: a file of another extension is served as bytes.
    response.writeHead(200, { "content-type": TYPES[extname(file)] ?? "application/octet-stream" });
    response.end(readFileSync(file));
  });
  await new Promise((done) => server.listen(0, "127.0.0.1", done));
  return server;
}

/** The rect of each named element of each case, laid out by the browser, by case index and element name. */
async function laidOut() {
  assert.ok(existsSync(BROWSER), `the page cases lay out in ${BROWSER}, which is not installed`);
  mkdirSync(PROFILE, { recursive: true });
  // The page serves the module of the engine that cargo builds (scripts/layout-wasm.mjs), as an app stages it beside spec-place.js.
  copyFileSync(layoutWasm(), join(REPOSITORY, "build/spec-layout/layout.wasm"));
  const server = await serve();
  try {
    const address = `http://127.0.0.1:${server.address().port}/`;
    const dumped = await new Promise((done, fail) => execFile(BROWSER, ["--headless=new", "--disable-gpu", "--no-first-run", "--hide-scrollbars",
      `--user-data-dir=${PROFILE}`, "--window-size=1200,1000", "--virtual-time-budget=5000", "--dump-dom", address],
    { encoding: "utf8", maxBuffer: 1 << 26 }, (error, stdout) => (error ? fail(error) : done(stdout))));
    const attribute = /data-rects="([^"]*)"/.exec(dumped);
    assert.ok(attribute, `the browser wrote no rects: ${/data-failed="([^"]*)"/.exec(dumped)?.[1] ?? "no error"}`);
    const placed = /data-placed="([^"]*)"/.exec(dumped);
    const lengths = /data-lengths="([^"]*)"/.exec(dumped);
    const { window } = new JSDOM(`<p title="${attribute[1]}"></p><i title="${placed?.[1] ?? "[]"}"></i><b title="${lengths?.[1] ?? "{}"}"></b>`);
    return { lengths: JSON.parse(window.document.querySelector("b").title), rects: JSON.parse(window.document.querySelector("p").title), placed: JSON.parse(window.document.querySelector("i").title) };
  } finally {
    server.close();
  }
}

const KEYS = { x: (r) => r.x, y: (r) => r.y, w: (r) => r.w, h: (r) => r.h, right: (r) => r.x + r.w, bottom: (r) => r.y + r.h, centerX: (r) => r.x + r.w / 2 };

test("page: the spec layout cases place each named node", async () => {
  const { rects: all, placed, lengths } = await laidOut();
  // Every host gives the engine the same length of each token of the kinds table.
  assert.deepEqual(lengths, DRAWN.lengths);
  const failures = [];
  CASES.cases.forEach((each, i) => {
    const rects = all[i];
    // Each placed box stands at the rect of the engine, exactly; the rects of each case go to build/spec-layout/page-<case>.txt.
    const lines = [];
    for (const [path, { engine, page, kind }] of Object.entries(placed[i] ?? {}).sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0))) {
      lines.push(`${JSON.stringify(path)} engine ${engine.join(" ")}${page === null ? "" : ` page ${page.join(" ")} ${kind}`}`);
      // Chrome keeps a layout position and size in LayoutUnit, 1/64 of a CSS pixel, which it takes down from a finer one: the box of the
      // page is the rect of the engine on that grid, exactly.
      if (page !== null && page.some((value, at) => value !== Math.floor(engine[at] * 64) / 64)) {
        failures.push(`${each.name}: ${path} (${kind}) stands at ${page.join(" ")}, the engine gives ${engine.join(" ")}`);
      }
    }
    writeFileSync(join(REPOSITORY, "build/spec-layout", `page-${each.name.replaceAll(" ", "-").replaceAll(":", "").replaceAll("/", "-")}.txt`), `${lines.join("\n")}\n`);
    for (const name of Object.keys(rects).filter((name) => name.startsWith("!unplaced "))) failures.push(`${each.name}: a ${name.slice(10)} box is not placed by the engine`);
    for (const [name, want] of Object.entries(each.rects)) {
      const rect = rects[name];
      if (rect === undefined) {
        failures.push(`${each.name}: ${name} is not drawn`);
        continue;
      }
      for (const [key, value] of Object.entries(want)) {
        const other = typeof value === "number" ? null : rects[value.node];
        if (typeof value !== "number" && other === undefined) {
          failures.push(`${each.name}: ${name} ${key}: ${value.node} is not drawn`);
          continue;
        }
        // default: a reference of no plus adds nothing.
        const expected = typeof value === "number" ? value : KEYS[value.key](other) + (value.plus ?? 0);
        const got = KEYS[key](rect);
        if (Math.abs(got - expected) > CASES.tolerance) failures.push(`${each.name}: ${name} ${key} = ${got}, want ${expected} (rect ${JSON.stringify(rect)})`);
      }
    }
  });
  assert.deepEqual(failures, []);
});
