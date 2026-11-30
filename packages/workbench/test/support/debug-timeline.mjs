// Shared helpers of the debug view timeline tests (docs/spec/debug.md#timeline). Each test file of debug-timeline-ui-*.test.mjs runs
// in its own process, so each first log batch of a page takes the clock calls of its case. The page modules are imported only after
// the case of the test is selected (openDebugView), so this module imports them dynamically.
import { openDebugView } from "./debug-document.mjs";

/** The requests of the host call `logQuery` that the page sent, in order. */
export const queriesOf = (wire) => wire.calls.filter((call) => call.name === "logQuery").map((call) => call.payload);
/** The states of the host call `debugFollow` that the page sent, in order. */
export const followsOf = (wire) => wire.calls.filter((call) => call.name === "debugFollow").map((call) => call.payload.following);
/** The requests of the host call `debugSaveText` that the page sent, in order. */
export const savesOf = (wire) => wire.calls.filter((call) => call.name === "debugSaveText").map((call) => call.payload);
// The notice store of the page, read after the wire of the case is selected (openDebugView imports the page modules).
let notices = null;
/** Opens the debug view of the case and keeps the notice store of the page for the error helpers. */
export const open = async (name, options) => {
  const view = await openDebugView(name, options);
  notices = (await import("../../tab-reports.js")).notificationStore();
  return view;
};
/** The message of the error that the view shows through the notice path (docs/spec/notifications.md), or null when none is shown. */
export const shownText = () => notices.textOf("debug");
export const shownWhere = () => (shownText() === null ? null : "debug");
export const settled = () => new Promise((resolve) => setImmediate(resolve));
/** The notice `debug-log-changed` of a file reaches the listener of the page, whose queries end before the next turn. */
export const changed = async (wire, notice) => {
  wire.deliverNotice(notice);
  await settled();
};

/**
 * One row of a `logQuery` reply: the line of the host log file logs/host-a.jsonl (boot a) whose event has the given sequence number. The line
 * offset is the sequence number times 100, as the file of the case writes its lines.
 */
export const hostRow = ({ seq, ts = seq * 10, level = "info", layer = "host", event, fields = {}, window }) => ({
  role: "host", boot: "a", file: "logs/host-a.jsonl", offset: seq * 100,
  event: { ts_us: ts, seq, level, layer, event, fields, ...(window === undefined ? {} : { window }) },
});
/** The cursor that the reply gives after the last row of a page: the clock and the sequence number of that row. */
const cursorOf = (row) => ({ ts_us: row.event.ts_us, role: row.role, boot: row.boot, seq: row.event.seq });
/**
 * The reply of `logQuery` for a page of rows. `more` tells that the query has rows after the page, which the cursor of its last row names;
 * `lines` is the number of log lines that the host scanned, and `tail` is the last sequence number of the host log.
 */
export const logPage = (rows, { more = false, lines, tail, rejected = [] }) => ({
  result: {
    rows, next: more ? cursorOf(rows.at(-1)) : null, tail,
    scanned: { logs: 1, segments: 1, read: 1, lines, rebuilt: 0 }, rejected,
  },
});

/** The sequence numbers from `first` to `last` inclusive, descending when `first` is the larger. */
export const range = (first, last) => Array.from({ length: Math.abs(last - first) + 1 }, (_, i) => first + Math.sign(last - first) * i);
/** The line 3 of the host log of the tests: a slow call of the workbench. */
export const slowRow = () => hostRow({ seq: 3, ts: 30, level: "warn", layer: "workbench", event: "workbench.call.slow", fields: { name: "windows.list" } });
/** The line 2 of the host log of the tests: a window that the host created. */
export const windowRow = () => hostRow({ seq: 2, ts: 20, level: "debug", event: "host.window.created", window: "w1" });
/** The line 1 of the host log of the tests: the opening of the log. */
export const openRow = () => hostRow({ seq: 1, ts: 10, event: "log.open", fields: { schema: 3, boot: "a" } });
/** The first page of the host log of the tests: the lines 1 to 3 of boot a, newest first, with the rejected files that the query names. */
export const startPage = ({ rejected } = {}) => logPage([slowRow(), windowRow(), openRow()], { lines: 3, tail: { "host-a": 3 }, rejected });
/** The lines `host.app.event` of the sequence numbers: the level alternates, the clock is the sequence number times 10. */
export const appRows = (seqs) => seqs.map((seq) => hostRow({ seq, level: seq % 2 === 1 ? "warn" : "debug", event: "host.app.event" }));
/** The lines of a context query around the anchor line: `appRows` of the sequence numbers, each marked as context unless it is the anchor. */
export const aroundRows = (seqs, anchor) => appRows(seqs).map((row) => ({ ...row, context: row.event.seq !== anchor }));
/** The lines `host.fixture.row` of the sequence numbers (the clock is the sequence number plus 99), as the paging tests write them. */
export const fixtureRows = (seqs) => seqs.map((seq) => hostRow({ seq, ts: seq + 99, event: "host.fixture.row", fields: { n: seq - 1 } }));
/**
 * The lines `host.grown.row` of the sequence numbers (the clock is the sequence number plus 990), as the follow tests write them. A line
 * holds its count `n` (the sequence number minus 10) unless `counted` is false.
 */
export const grownRows = (seqs, { counted = true } = {}) => seqs.map((seq) => hostRow({
  seq, ts: seq + 990, event: "host.grown.row", fields: counted ? { n: seq - 10 } : {},
}));

export const WARNING = "저장한 파일에는 입력한 글자가 들어 있을 수 있다.";
export const rowsText = () => [...document.querySelectorAll('[data-expose="core.debug.timeline.row"]')].map((r) => r.textContent);
export const names = () => rowsText().map((text) => text.split(" ")[3]);
