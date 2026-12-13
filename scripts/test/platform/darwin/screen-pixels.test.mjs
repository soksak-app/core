// The color samples of screen-pixels.swift (scripts/platform/darwin/screen-pixels.swift), run on a picture that the test writes.
import assert from "node:assert/strict";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { crc32, deflateSync } from "node:zlib";
import { run } from "../../../measure-room-hosts.mjs";
import { systemCommand } from "../../../platform/platform.js";

/** The bytes of a PNG of width by height whose pixel x, y has the color colorAt(x, y), [r, g, b]. */
function png(width, height, colorAt) {
  const chunk = (type, data) => {
    const body = Buffer.concat([Buffer.from(type, "latin1"), data]);
    const out = Buffer.alloc(body.length + 8);
    out.writeUInt32BE(data.length, 0);
    body.copy(out, 4);
    out.writeUInt32BE(crc32(body), body.length + 4);
    return out;
  };
  const header = Buffer.alloc(13);
  header.writeUInt32BE(width, 0);
  header.writeUInt32BE(height, 4);
  header.set([8, 2, 0, 0, 0], 8);
  const rows = Array.from({ length: height }, (_, y) => [0, ...Array.from({ length: width }, (_unused, x) => colorAt(x, y)).flat()]).flat();
  return Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk("IHDR", header), chunk("sRGB", Buffer.from([0])),
    chunk("IDAT", deflateSync(Buffer.from(rows))), chunk("IEND", Buffer.alloc(0))]);
}

// A status bar has a line at its top only. The most common color of its whole edge is the line or the fill by the count of a few
// pixels, so two equal bars gave two colors; each side has its own color.
test("the sample states the border color of each side of a box", async () => {
  const folder = mkdtempSync(join(tmpdir(), "soksak-screen-pixels-"));
  try {
    const line = [34, 37, 52], fill = [23, 25, 35];
    writeFileSync(join(folder, "bar.png"), png(60, 20, (_x, y) => (y === 4 ? line : fill)));
    writeFileSync(join(folder, "boxes.json"), JSON.stringify([{ x: 0, y: 4, w: 60, h: 12 }]));
    const [program, args] = systemCommand("screenPixels", ["sample", join(folder, "bar.png"), join(folder, "boxes.json")]);
    const answer = await run(program, args);
    assert.equal(answer.status, 0, answer.stderr);
    const sampled = JSON.parse(answer.stdout);
    assert.deepEqual({ fill: sampled.fill, top: sampled.top, right: sampled.right, bottom: sampled.bottom, left: sampled.left },
      { fill, top: line, right: fill, bottom: fill, left: fill });
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
});
