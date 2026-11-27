// The settings font list draws JetBrains Mono and D2Coding from the fonts bundled with the workbench (docs/spec/settings.md#pages).
// A headless Chrome loads the page of the probe from a local server, and reads the faces that the page loaded and the advance of one
// glyph of each font. A face that is not loaded means the font row draws a fallback, so the test fails.
import { test } from "node:test";
import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import { createServer } from "node:http";
import { readFileSync, existsSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";

const execFileAsync = promisify(execFile);
const workbench = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const chrome = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";

// serve runs a static server of the workbench folder and returns its address.
function serve() {
  const server = createServer((request, response) => {
    const path = new URL(request.url, "http://localhost").pathname;
    const file = join(workbench, decodeURIComponent(path));
    if (!file.startsWith(workbench) || !existsSync(file)) {
      response.writeHead(404).end();
      return;
    }
    const type = file.endsWith(".css") ? "text/css" : file.endsWith(".woff2") ? "font/woff2" : file.endsWith(".html") ? "text/html" : "application/octet-stream";
    response.writeHead(200, { "content-type": type }).end(readFileSync(file));
  });
  return new Promise((ready) => server.listen(0, "127.0.0.1", () => ready(server)));
}

test("the settings fonts are the bundled faces, loaded and drawn at their advance", async () => {
  assert.ok(existsSync(chrome), `headless Chrome is required at ${chrome}`);
  const server = await serve();
  try {
    const { port } = server.address();
    const { stdout } = await execFileAsync(chrome, [
      "--headless=new", "--no-sandbox", "--disable-gpu", "--virtual-time-budget=15000", "--dump-dom",
      `http://127.0.0.1:${port}/test/font-probe.html`,
    ], { timeout: 120000, maxBuffer: 16 * 1024 * 1024 });
    const match = /<pre id="result">([\s\S]*?)<\/pre>/.exec(stdout);
    assert.ok(match, "the probe wrote no result");
    const result = JSON.parse(match[1]);
    assert.equal(result.error, null);
    assert.deepEqual(result.faces.filter(([, status]) => status === "loaded").map(([family]) => family).sort(), ["D2Coding", "JetBrains Mono"],
      `the faces loaded by the page are ${JSON.stringify(result.faces)}`);
    // The advance of M in JetBrains Mono and of A in D2Coding is 600 and 500 of 1000 units (100 px font size).
    assert.ok(Math.abs(result.widths.jetbrainsM - 60) < 0.01, `the advance of M is ${result.widths.jetbrainsM}, want 60`);
    assert.ok(Math.abs(result.widths.d2codingA - 50) < 0.01, `the advance of A is ${result.widths.d2codingA}, want 50`);
  } finally {
    server.close();
  }
});
