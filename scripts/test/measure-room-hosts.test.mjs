import assert from "node:assert/strict";
import test from "node:test";

import { compareHosts, markdownTable, parseArguments, rectBox, sameText, textKey, textRows } from "../measure-room-hosts.mjs";

const box = (x, y, w, h) => ({ x, y, w, h });

test("a cell that differs from the reference by more than 0.5 point is a finding, and 0.5 point is not", () => {
  const comparison = compareHosts({
    tauriv2: { rows: [{ key: "send", kind: "element", box: box(443, 670, 46.8, 29) }] },
    wailsv3: { rows: [{ key: "send", kind: "element", box: box(443.5, 670, 46.8, 29) }] },
    mygo: { rows: [{ key: "send", kind: "element", box: box(443, 110, 46.8, 29) }] },
  }, "tauriv2");
  const [row] = comparison.rows;
  assert.equal(row.cells.tauriv2.differs, false);
  assert.equal(row.cells.wailsv3.differs, false);
  assert.equal(row.cells.mygo.differs, true);
  assert.deepEqual(row.cells.mygo.delta, { y: -560 });
  assert.equal(comparison.findings, 1);
});

test("an element that a host does not draw is a missing cell with the reason of that host, and an element only another host draws is marked", () => {
  const comparison = compareHosts({
    tauriv2: { rows: [{ key: "input", kind: "element", box: box(215, 670, 220, 29) }], missing: {} },
    gpuikit: { rows: [{ key: "pill", kind: "element", box: box(1, 2, 3, 4) }], missing: { input: "surface tab-csqu4i has not registered element" } },
  }, "tauriv2");
  assert.deepEqual(comparison.rows.map((row) => row.key), ["input", "pill"]);
  assert.deepEqual(comparison.rows[0].cells.gpuikit, { box: null, differs: false, missing: true, reason: "surface tab-csqu4i has not registered element" });
  assert.equal(comparison.rows[1].cells.tauriv2.missing, true);
  assert.equal(comparison.rows[1].cells.tauriv2.reason, "not drawn");
  assert.equal(comparison.rows[1].cells.gpuikit.differs, true);
  assert.equal(comparison.findings, 3);
});

test("a host that could not be measured is missing in every row with its failure", () => {
  const comparison = compareHosts({
    tauriv2: { rows: [{ key: "card", kind: "card", box: box(214, 81, 752, 643) }] },
    gpuikit: { rows: [], missing: {}, failed: "host not measured" },
  }, "tauriv2");
  assert.equal(comparison.rows[0].cells.gpuikit.reason, "host not measured");
  assert.equal(comparison.findings, 1);
});

test("same boxes on every host give no finding", () => {
  const rows = [{ key: "card", kind: "card", box: box(214, 81, 752, 643) }, { key: "text: 멤버", kind: "text", box: box(790, 120, 30, 14) }];
  assert.equal(compareHosts({ tauriv2: { rows }, mygo: { rows }, wailsv3: { rows } }, "tauriv2").findings, 0);
});

test("text rows keep the lines inside the card in points, in reading order, and number repeated texts", () => {
  const lines = [
    { text: "보내기", x: 900, y: 1350, w: 80, h: 30 },
    { text: "멤버", x: 2000, y: 240, w: 60, h: 28 },
    { text: "SPACE1", x: 30, y: 90, w: 80, h: 20 },
    { text: "보내기", x: 1000, y: 1352, w: 80, h: 30 },
    { text: " ", x: 500, y: 500, w: 10, h: 10 },
    { text: "[]", x: 600, y: 500, w: 10, h: 10 },
  ];
  assert.deepEqual(textRows(lines, box(214, 81, 752, 643), 2), [
    { key: "text: 보내기", kind: "text", text: "보내기", box: box(450, 675, 40, 15) },
    { key: "text: 보내기 #2", kind: "text", text: "보내기", box: box(500, 676, 40, 15) },
  ]);
  assert.deepEqual(textRows(lines, box(980, 110, 200, 600), 2).map((row) => row.key), ["text: 멤버"]);
});

test("the key of a text is its letters and digits, so spaces and marks that the recognition reads differently give one row", () => {
  assert.equal(textKey("오른쪽 사이드바• 방"), textKey("오른쪽 사이드바 • 방"));
  assert.equal(textKey("멤버 0"), "멤버0");
  assert.notEqual(textKey("멤버 0"), textKey("멤버"));
  assert.equal(textKey("[]"), "");
});

test("a text that the recognition reads with one other character on a host is the same row, and a text of another length is another row", () => {
  assert.equal(sameText("대화멈추기", "대화멈주기"), true);
  assert.equal(sameText("멤버0", "멤버"), false);
  assert.equal(sameText("전송", "전승"), false);
  const comparison = compareHosts({
    tauriv2: { rows: [{ key: "text: 대화멈추기", kind: "text", text: "대화 멈추기", box: box(582.5, 126.9, 62.9, 14.6) }, { key: "text: 멤버", kind: "text", text: "멤버", box: box(779.7, 113.3, 20.9, 10.7) }] },
    mygo: { rows: [{ key: "text: 대화멈주기", kind: "text", text: "대화 멈주기", box: box(582.4, 126.3, 63.2, 15.9) }, { key: "text: 멤버0", kind: "text", text: "멤버 0", box: box(779.7, 113.3, 31.4, 10.7) }] },
  }, "tauriv2");
  assert.deepEqual(comparison.rows.map((row) => row.key), ["text: 대화멈추기", "text: 멤버", "text: 멤버0"]);
  assert.equal(comparison.rows[0].cells.mygo.read, "대화 멈주기");
  assert.equal(comparison.rows[0].cells.mygo.differs, true);
  assert.match(markdownTable(comparison), /\| ! 582\.4 126\.3 63\.2 15\.9 read "대화 멈주기" \(x-0\.1 y-0\.6 w\+0\.3 h\+1\.3\) \|/);
});

test("a rect of sok element rect becomes a box rounded to 0.1 point", () => {
  assert.deepEqual(rectBox({ x: 560.05615, y: 110, width: 85.31797, height: 29, zoom: 1 }), box(560.1, 110, 85.3, 29));
  // An element of a native modal answers its place in the document of the modal, with the place of that document in the window.
  assert.deepEqual(rectBox({ document: { x: 649.5, y: 111.5 }, x: 5, y: 29, width: 163.5, height: 29, zoom: 1 }), box(654.5, 140.5, 163.5, 29));
});

test("the markdown table puts the reference first and marks differences and missing cells", () => {
  const comparison = compareHosts({
    mygo: { rows: [{ key: "send", kind: "element", box: box(443, 110, 46.8, 29) }], missing: {} },
    tauriv2: { rows: [{ key: "send", kind: "element", box: box(443, 670, 46.8, 29) }, { key: "stop", kind: "element", box: box(1, 1, 1, 1) }], missing: {} },
  }, "tauriv2");
  assert.equal(markdownTable(comparison, { gpuikit: "no card" }), [
    "Reference tauriv2; a cell marked ! differs by more than 0.5 pt or is missing. Findings: 2.",
    "",
    "| row | kind | tauriv2 | mygo |",
    "|---|---|---|---|",
    "| send | element | 443 670 46.8 29 | ! 443 110 46.8 29 (y-560) |",
    "| stop | element | 1 1 1 1 | ! missing (not drawn) |",
    "",
    "Hosts that could not be measured:",
    "",
    "- gpuikit: no card",
    "",
  ].join("\n"));
});

// A core tool names no plugin outside core and the fixtures (check-boundaries.mjs), so the plugin of the tab is an argument.
test("the command line takes the output folder, the plugin and three arguments per host, and needs the reference host", () => {
  const parsed = parseArguments(["--out", "o", "--plugin", "p", "tauriv2", "c1", "a1", "mygo", "c2", "a2"]);
  assert.equal(parsed.plugin, "p");
  assert.deepEqual(parsed.hosts, [
    { host: "tauriv2", config: "c1", app: "a1" }, { host: "mygo", config: "c2", app: "a2" },
  ]);
  assert.throws(() => parseArguments(["--plugin", "p", "tauriv2", "c", "a"]), /--out <folder> is required/);
  assert.throws(() => parseArguments(["--out", "o", "tauriv2", "c", "a"]), /--plugin <id> is required/);
  assert.throws(() => parseArguments(["--out", "o", "--plugin", "p", "tauriv2", "c"]), /three arguments/);
  assert.throws(() => parseArguments(["--out", "o", "--plugin", "p", "mygo", "c", "a"]), /reference host tauriv2 is not measured/);
  assert.throws(() => parseArguments(["--out", "o", "--plugin", "p", "electron", "c", "a"]), /unknown host electron/);
});
