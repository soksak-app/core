import assert from "node:assert/strict";
import test from "node:test";

import { causeOf, colorDelta, compareScreens, inkRows, markdownReport, parseArguments, regionRows, surfacesOf, unreadBoxes, elementInkRows } from "../measure-host-screens.mjs";

const box = (x, y, w, h) => ({ x, y, w, h });
const colors = (fill, border = fill, ink = null) => ({ fill, border, ink });

test("the color delta is the largest channel difference, and no color on either side is no delta", () => {
  assert.equal(colorDelta([10, 20, 30], [12, 20, 25]), 5);
  assert.equal(colorDelta([10, 20, 30], [10, 20, 30]), 0);
  assert.equal(colorDelta(null, [1, 2, 3]), null);
});

test("an element whose fill differs by more than 2 of 255 is a color finding, and 2 is not", () => {
  const comparison = compareScreens({
    tauriv2: { rows: [{ key: "core.statusbar", kind: "element", box: box(0, 736, 1200, 24), colors: colors([23, 25, 35]) }] },
    wailsv3: { rows: [{ key: "core.statusbar", kind: "element", box: box(0, 736, 1200, 24), colors: colors([25, 25, 35]) }] },
    mygo: { rows: [{ key: "core.statusbar", kind: "element", box: box(0, 736, 1200, 24), colors: colors([26, 25, 35]) }] },
  }, "tauriv2");
  const [row] = comparison.rows;
  assert.equal(row.cells.wailsv3.marked, false);
  assert.equal(row.cells.mygo.marked, true);
  assert.deepEqual(row.cells.mygo.colorDelta, { fill: 3, border: 3 });
  assert.equal(row.cells.mygo.cause, "color/token");
  assert.equal(comparison.findings, 1);
});

test("a moved or resized element is position/size, a missing one missing/extra, and a host-only one extra", () => {
  const comparison = compareScreens({
    tauriv2: { rows: [{ key: "a", kind: "element", box: box(0, 0, 10, 10) }, { key: "b", kind: "element", box: box(0, 20, 10, 10) }], missing: {} },
    gpuikit: { rows: [{ key: "a", kind: "element", box: box(0, 0, 10, 11) }, { key: "c", kind: "element", box: box(5, 5, 5, 5) }], missing: { b: "not registered" } },
  }, "tauriv2");
  const cause = Object.fromEntries(comparison.rows.map((row) => [row.key, row.cells.gpuikit.cause]));
  assert.deepEqual(cause, { a: "position/size", b: "missing/extra", c: "missing/extra" });
  assert.equal(comparison.rows.find((row) => row.key === "c").cells.tauriv2.marked, true);
});

test("a text whose ink moves with the element that holds it is position/size, and one that moves inside it is font/metric", () => {
  const measured = (holder, ink) => ({ rows: [
    { key: "core.statusbar", kind: "element", box: holder },
    { key: "text: 홈", kind: "text", text: "홈", box: ink },
  ] });
  const comparison = compareScreens({
    tauriv2: measured(box(0, 736, 1200, 24), box(10, 742, 12, 11)),
    wailsv3: measured(box(0, 738, 1200, 24), box(10, 744, 12, 11)),
    mygo: measured(box(0, 736, 1200, 24), box(10, 743.5, 12, 11)),
    gpuikit: measured(box(0, 736, 1200, 24), box(10, 742, 12.8, 11)),
  }, "tauriv2");
  const text = comparison.rows.find((row) => row.key === "text: 홈");
  assert.equal(text.cells.wailsv3.cause, "position/size");
  assert.equal(text.cells.wailsv3.holder, "core.statusbar");
  assert.equal(text.cells.mygo.cause, "font/metric");
  assert.equal(text.cells.gpuikit.cause, "font/metric");
});

test("causeOf names the class of a cell from its marks", () => {
  assert.equal(causeOf({ marked: false }), null);
  assert.equal(causeOf({ marked: true, missing: true }), "missing/extra");
  assert.equal(causeOf({ marked: true, unmatched: true }), "missing/extra");
  assert.equal(causeOf({ marked: true, delta: { y: 2 }, kind: "element" }), "position/size");
  assert.equal(causeOf({ marked: true, delta: null, colorDelta: { ink: 9 }, kind: "text" }), "color/token");
});

test("the ink box of a recognized line becomes its text row in points, and a line without ink keeps its recognized box", () => {
  const rows = inkRows([
    { text: "멤버", x: 100, y: 200, w: 40, h: 24 },
    { text: "·", x: 0, y: 0, w: 4, h: 4 },
    { text: "빈칸", x: 300, y: 200, w: 40, h: 24 },
  ], [
    { fill: [0, 0, 0], border: [0, 0, 0], ink: [200, 200, 200], inkBox: { x: 102, y: 204, w: 35, h: 17 } },
    { fill: [0, 0, 0], border: [0, 0, 0], ink: null, inkBox: null },
    { fill: [0, 0, 0], border: [0, 0, 0], ink: null, inkBox: null },
  ], 2);
  assert.deepEqual(rows.map((row) => [row.key, row.box, row.ocr, row.ink]), [
    ["text: 멤버", box(51, 102, 17.5, 8.5), box(50, 100, 20, 12), true],
    ["text: 빈칸", box(150, 100, 20, 12), box(150, 100, 20, 12), false],
  ]);
  assert.deepEqual(rows[0].colors, { fill: [0, 0, 0], border: null, ink: [200, 200, 200] });
});

test("a differing region names the smallest reference element that holds its center and the marked row it overlaps, else rendering", () => {
  const comparison = compareScreens({
    tauriv2: { rows: [
      { key: "core.plane", kind: "element", box: box(12, 81, 1176, 643) },
      { key: "core.card #1", kind: "element", box: box(214, 81, 752, 643) },
      { key: "core.statusbar", kind: "element", box: box(0, 736, 1200, 24), colors: colors([20, 20, 20]) },
    ] },
    mygo: { rows: [
      { key: "core.plane", kind: "element", box: box(12, 81, 1176, 643) },
      { key: "core.card #1", kind: "element", box: box(214, 81, 752, 643) },
      { key: "core.statusbar", kind: "element", box: box(0, 736, 1200, 24), colors: colors([30, 20, 20]) },
    ] },
  }, "tauriv2");
  const rows = regionRows("mygo", [{ x: 600, y: 300, w: 20, h: 10, max: 4, pixels: 30 }, { x: 0, y: 1480, w: 2400, h: 40, max: 10, pixels: 9000 }], 2, comparison);
  assert.deepEqual(rows.map((row) => [row.box, row.max, row.within, row.cause]), [
    [box(300, 150, 10, 5), 4, "core.card #1", "rendering"],
    [box(0, 740, 1200, 20), 10, "core.statusbar", "color/token (core.statusbar)"],
  ]);
});

test("the report has a table of rows and a table of regions per host and counts the marks of each class per host", () => {
  const comparison = compareScreens({
    tauriv2: { rows: [{ key: "a", kind: "element", box: box(0, 0, 10, 10) }] },
    mygo: { rows: [{ key: "a", kind: "element", box: box(0, 1, 10, 10) }] },
  }, "tauriv2");
  const text = markdownReport("home", comparison, { mygo: [{ box: box(0, 0, 1, 1), max: 3, pixels: 2, within: "a", cause: "rendering" }] });
  assert.match(text, /^# home/);
  assert.match(text, /\| a \| element \| 0 0 10 10 \| ! 0 1 10 10 \(y\+1\) position\/size \|/);
  assert.match(text, /\| mygo \| 0 0 1 1 \| 3 \| 2 \| a \| rendering \|/);
  assert.match(text, /\| mygo \| 1 \| 0 \| 0 \| 0 \| 1 \| 2 \|/);
});

test("the command line names the screen, the folder and three arguments per host", () => {
  const options = parseArguments(["--out", "o", "--screen", "home", "tauriv2", "c1", "a1", "mygo", "c2", "a2"]);
  assert.equal(options.screen, "home");
  assert.deepEqual(options.hosts.map((h) => h.host), ["tauriv2", "mygo"]);
  assert.throws(() => parseArguments(["--out", "o", "tauriv2", "c", "a"]), /--screen/);
});

test("a host may name its own window as host@window, and the others take --window", () => {
  const options = parseArguments(["--out", "o", "--screen", "home", "--window", "main", "tauriv2@project-a", "c1", "a1", "mygo", "c2", "a2"]);
  assert.deepEqual(options.hosts.map((h) => [h.host, h.window]), [["tauriv2", "project-a"], ["mygo", "main"]]);
  assert.throws(() => parseArguments(["--out", "o", "--screen", "s", "tauriv2@", "c", "a"]), /window/);
});

test("the surfaces of a screen are the active tabs and layers of core.grid and the mounted sections, and a home screen without a grid has only its sections", () => {
  const grid = { cards: [{ tabs: [{ tab: "tab-a", active: true }, { tab: "tab-b", active: false }] }], layers: [{ tab: "tab-l" }] };
  const sidebars = [{ sections: [{ mounted: true, surfaceId: "s/one" }, { mounted: false, surfaceId: "s/two" }] }];
  assert.deepEqual(surfacesOf(grid, sidebars), ["tab-a", "tab-l", "s/one"]);
  assert.deepEqual(surfacesOf(null, sidebars), ["s/one"]);
  assert.deepEqual(surfacesOf(null, null), []);
});

test("a text that a host reads differently at the same place is one row with the text of the host", () => {
  const comparison = compareScreens({
    tauriv2: { rows: [{ key: "text: 폴더열기", kind: "text", text: "폴더 열기", ocr: box(416, 193, 46, 12), box: box(416.5, 193.5, 45.5, 11.5) }] },
    gpuikit: { rows: [{ key: "text: ㄴ폴더열기", kind: "text", text: "ㄴ 폴더 열기", ocr: box(396, 193, 67, 13), box: box(396, 194, 66.5, 12.5) }] },
  }, "tauriv2");
  assert.deepEqual(comparison.rows.map((row) => row.key), ["text: 폴더열기"]);
  assert.equal(comparison.rows[0].cells.gpuikit.read, "ㄴ 폴더 열기");
  assert.equal(comparison.rows[0].cells.gpuikit.cause, "font/metric");
});

test("a text that a host did not read is looked up by its ink at the place of the reference, unless the host read another text there", () => {
  const reference = [
    { key: "text: 새창", kind: "text", text: "새 창", ocr: box(1151, 744, 39, 10), box: box(1151, 744, 39, 10) },
    { key: "text: 설정", kind: "text", text: "설정", ocr: box(545, 297, 18, 10), box: box(545.5, 297, 17.5, 10) },
  ];
  const host = [{ key: "text: 무", kind: "text", text: "무", ocr: box(540, 295, 30, 14), box: box(540, 295, 30, 14) }];
  assert.deepEqual(unreadBoxes(reference, host), [{ key: "text: 새창", box: box(1151, 744, 39, 10) }]);
});

test("a text of a host pairs with the nearest reference text of the same letters, so a misread occurrence does not shift the others", () => {
  const comparison = compareScreens({
    tauriv2: { rows: [
      { key: "text: hostdiff", kind: "text", text: "hostdiff", ocr: box(186, 12, 70, 10), box: box(186.5, 12, 69.5, 9.5) },
      { key: "text: hostdiff #2", kind: "text", text: "hostdiff", ocr: box(25, 118, 58, 10), box: box(25.5, 118, 57.5, 10) },
    ] },
    mygo: { rows: [
      { key: "text: hostdiff", kind: "text", text: "hostdiff", ocr: box(25, 118, 58, 10), box: box(25.5, 118, 57.5, 10) },
      { key: "text: hostdlff", kind: "text", text: "hostdlff", ocr: box(186, 13, 70, 10), box: box(186.5, 13.5, 69.5, 9.5) },
    ] },
  }, "tauriv2");
  assert.deepEqual(comparison.rows.map((row) => row.key), ["text: hostdiff", "text: hostdiff #2"]);
  assert.deepEqual(comparison.rows[0].cells.mygo.delta, { y: 1.5 });
  assert.equal(comparison.rows[0].cells.mygo.read, "hostdlff");
  assert.equal(comparison.rows[1].cells.mygo.marked, false);
});

test("--again compares the stored rows of the screen without asking the hosts", () => {
  assert.equal(parseArguments(["--out", "o", "--screen", "s", "--again", "tauriv2", "c", "a"]).again, true);
  assert.equal(parseArguments(["--out", "o", "--screen", "s", "tauriv2", "c", "a"]).again, false);
});

test("a host text with one letter more or less pairs with the reference text near it, and the same letters far away do not pair", () => {
  const comparison = compareScreens({
    tauriv2: { rows: [
      { key: "text: hostdiff", kind: "text", text: "hostdiff", ocr: box(186, 12, 70, 10), box: box(186.5, 12, 69.5, 9.5) },
      { key: "text: 카드1", kind: "text", text: "카드 1", ocr: box(100, 744, 32, 10), box: box(100, 744, 32, 10) },
    ] },
    gpuikit: { rows: [
      { key: "text: hostdiffx", kind: "text", text: "hostdiff ×", ocr: box(186, 12, 70, 10), box: box(186.5, 12, 69.5, 9.5) },
      { key: "text: 카드1", kind: "text", text: "카드 1", ocr: box(600, 300, 32, 10), box: box(600, 300, 32, 10) },
    ] },
  }, "tauriv2");
  assert.deepEqual(comparison.rows.map((row) => row.key), ["text: hostdiff", "text: 카드1", "text: 카드1 #2"]);
  assert.equal(comparison.rows[0].cells.gpuikit.marked, false);
  assert.equal(comparison.rows[1].cells.gpuikit.missing, true);
});

test("each element with ink gets an ink row of its ink box in points, and an ink row that moved within its element is font/metric", () => {
  const rows = elementInkRows([{ key: "core.statusbar.project", kind: "element", box: box(33.5, 741, 54.4, 15) }],
    [{ fill: [0, 0, 0], border: [0, 0, 0], ink: [200, 200, 200], inkBox: { x: 70, y: 1487, w: 104, h: 20 } }], 2);
  assert.deepEqual(rows, [{ key: "ink: core.statusbar.project", kind: "ink", of: "core.statusbar.project", box: box(35, 743.5, 52, 10), colors: { fill: null, border: null, ink: [200, 200, 200] } }]);
  const comparison = compareScreens({
    tauriv2: { rows: [{ key: "e", kind: "element", box: box(0, 0, 50, 20) }, { key: "ink: e", kind: "ink", of: "e", box: box(2, 5, 40, 10) }] },
    mygo: { rows: [{ key: "e", kind: "element", box: box(0, 0, 50, 20) }, { key: "ink: e", kind: "ink", of: "e", box: box(2, 6, 40, 10) }] },
    gpuikit: { rows: [{ key: "e", kind: "element", box: box(0, 3, 50, 20) }, { key: "ink: e", kind: "ink", of: "e", box: box(2, 8, 40, 10) }] },
  }, "tauriv2");
  const ink = comparison.rows.find((row) => row.key === "ink: e");
  assert.equal(ink.holder, "e");
  assert.equal(ink.cells.mygo.cause, "font/metric");
  assert.equal(ink.cells.gpuikit.cause, "position/size");
});
