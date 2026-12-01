// The runtime for workbench tests. It has no native host unless a test selects the page-wire case that answers the calls of the page.
import { hostWindows } from "@soksak/workbench/host-windows.js";
import { after, afterEach, beforeEach } from "node:test";
import { closeOpenRecordings, closeOpenWires, openPageWire, openWireMark } from "./page-wire.js";

// A test closes the cases that it opened and did not finish, so a failed test cannot block the next recording. A case that a file
// opens outside a test is kept open until the test that holds it finishes it.
// The page shows times in the local time zone, such as the file times of the debug view. The cases record them in one declared
// zone, so the result of a test does not depend on the zone of the machine that runs it.
process.env.TZ = "Asia/Seoul";

let mark = 0;
beforeEach(() => {
  mark = openWireMark();
});
afterEach(() => closeOpenWires(mark));
import { createPageClock } from "./page-clock.js";

export let host = null;
// The clock that the event batcher of the page reads; a test moves it with `clock.advance(ms)`.
export const clock = createPageClock();
export const page = null;

export const openStore = () => {
  throw new Error("workbench tests do not open a store");
};

// The window interface of the native runtime over the selected case, as the runtime module of a native application exports it.
export let windows = null;

/**
 * Starts the page stores (startPageStores) and marks the end of the page start on the wire, so a recording splits the start from the own
 * steps of the case. Resolves with the promise of the project initialisation that startPageStores returns. pageStart is the
 * startPageStores of the page modules that start: a test that starts a new window passes the copy that it loaded for the window, and the
 * default is the installed page start.
 */
export function startPage(wire, storage, projects, options, { startPageStores: pageStart } = {}) {
  const start = startPageStores_(wire, storage, projects, options, pageStart);
  registerStart(start.then(() => {}, () => {}));
  return start;
}

async function startPageStores_(wire, storage, projects, options, pageStart) {
  // The page start imports @soksak/runtime, which is this module: it loads once this module has finished evaluating, so it is imported here.
  const startPageStores = pageStart ?? (await import("@soksak/workbench/page-start.js")).startPageStores;
  const initialising = await startPageStores(storage, projects, options);
  wire.markStart();
  return initialising;
}

/** Whether a page-wire case of the test is the host now, so that a helper of the test plays on it instead of selecting another case. */
export function pageWireOpen() {
  return host !== null;
}

// Every case that a file selected. A refusal that a test passes over is kept by its wire, so the file fails when the check after the
// file finds it, even when every test of the file passed.
const selected = [];
// The starts that a file registers at its top level (registerStart). The after hook waits for them, so a start that is still pending when the
// tests end finishes before its cases are closed.
const pendingStarts = [];
export function registerStart(start) {
  pendingStarts.push(start);
}
// The finishes of the starts that a file opens outside a test (registerFinish). They run before the recordings of the file close, so a page
// call that a finish flushes is still sent through an open case.
const pendingFinishes = [];
export function registerFinish(finish) {
  pendingFinishes.push(finish);
}

after(async () => {
  await Promise.all(pendingStarts);
  for (const finish of pendingFinishes) await finish();
  await closeOpenRecordings();
  const problems = selected.flatMap((wire) => wire.failed());
  if (problems.length > 0) throw new Error(problems.join("\n"));
});

/**
 * Makes the page-wire case of the name the host of the workbench until the returned finish is called. The test selects the case before
 * it imports or calls a module that reads host, and finish checks that every step of the case was played. release settles the oldest
 * held reply, and deliverNotice delivers the next notice of the case to the listeners of the page.
 */
export function selectPageWire(name) {
  const wire = openPageWire(name);
  selected.push(wire);
  // The drawing notices of the page: the ticket of each preparation that the page named as drawn, in order.
  const drawn = [];
  const mine = { call: wire.call, on: wire.on, drawn: (ticket) => { drawn.push(ticket); } };
  host = mine;
  windows = hostWindows(host);
  return {
    call: mine.call,
    on: mine.on,
    seedWorkspace: wire.seedWorkspace,
    declareReply: wire.declareReply,
    declareSettingsReply: wire.declareSettingsReply,
    declareNextSnapshotReply: wire.declareNextSnapshotReply,
    writeStoredWorkspace: wire.writeStoredWorkspace,
    calls: wire.calls,
    drawn,
    unsubscribed: wire.unsubscribed,
    markStart: wire.markStart,
    release: wire.release,
    holdNext: wire.holdNext,
    change: wire.change,
    close: wire.close,
    deliverNotice: wire.deliverNotice,
    markStart: wire.markStart,
    async finish() {
      try {
        await wire.finish();
      } finally {
        // A finish that ends after another case was selected leaves that case's host in place.
        if (host === mine) {
          host = null;
          windows = null;
        }
      }
    },
  };
}
