// An idle window does no work (docs/spec/debug.md#files): with no input and no change of state, over IDLE_REFRESHES refreshes that
// the display of the window delivered, the application writes no record, so the window runs no frame step (`host.frame.step`, which
// the mygo host records for each step of its main thread) and draws no frame (`host.frame.record`), and the notices of the event log
// reach no window, whose view does not follow the files. The refreshes are those of the display-link trace of a recording, and the
// span is judged by the refreshes delivered, not by a time: a span with fewer delivered refreshes fails with their number. The span
// is placed on the host event clock by measurement (alignClocks of @soksak/window-check/idle-window.mjs). The check gives no input,
// so it uses neither the pointer nor the focus of a person and does not depend on the frontmost application.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

import { APPS, holdCovered, open } from "@soksak/window-check/app.mjs";
import { currentEventOffsets, readEvents, untilEventLine } from "@soksak/window-check/event-log.mjs";
import { alignClocks, clockNanoseconds, idleSpan } from "@soksak/window-check/idle-window.mjs";
import { fresh, recordCatalog } from "./fixture.mjs";

/** The refreshes that the display delivers in the idle span. */
const IDLE_REFRESHES = 120;
/**
 * WebKit releases the network activity of a page three seconds after its load ends, in a turn of the main thread
 * (NavigationState::didChangeIsLoading of WebKit), and no event tells that the release ran, so the span starts this long after the
 * last `native.document.load_ended` of the window.
 */
const NETWORK_ACTIVITY_RELEASE_NS = 3_000_000_000n;
/**
 * AppKit updates its automatic termination state (-[NSApplication _updateCanQuitQuietlyAndSafely]) in a timer turn of the main
 * thread five seconds after a change of the frame of a window that it has not yet answered, and no event tells that the update
 * ran. The preparation of the check resizes the window and moves it to its check position, so the span starts this long after
 * the preparation ended.
 */
const FRAME_CHANGE_UPDATE_NS = 5_000_000_000n;
/**
 * When a web view closes, WebKit tears down the web content process of its page and runs a termination watchdog in a turn of the
 * main thread thirty seconds later (AuxiliaryProcessProxy::platformStartConnectionTerminationWatchdog of WebKit, dispatchAfter(30_s)),
 * and no event tells that the watchdog ran. The earlier checks and the preparation of this check close web views before the
 * preparation ends, so the span starts this long after the preparation ended.
 */
const WEB_CONTENT_TERMINATION_WATCHDOG_NS = 30_000_000_000n;
/** The longest wait of one recording that waits for the release, below the 10 s bound of a window request. */
const WAIT_STEP_NS = 8_000_000_000n;
/**
 * The policy of the check stores every class at the level debug, so a record of any work in the span is stored, the class frame at
 * the level trace, which stores each turn of the main run loop (`native.main.turn`), so a turn of work that writes no other record is
 * stored too, and the class lifecycle at the level trace, which stores the timers due at the wake of each turn (`native.main.due`),
 * so a turn names the timer that woke it.
 */
const LOG = { lifecycle: "trace", input: "debug", call: "debug", io: "debug", frame: "trace" };
/**
 * The records that the check itself causes in the span. A record enters this list only when a run of the check shows that the check
 * caused it: the span starts at the answer of diagnostics.clock, whose call the host records when it answers, and the recording of the
 * check writes its capture records (native.capture.lifecycle, and the counts of its still requests and of its display-link callbacks),
 * and the main thread counts each turn that ran work of the recording as `stall_watch.capture_turns` and stores it as
 * `native.main.turn` with capture true (docs/spec/logging.md#entrances), so every other turn of the main run loop is work of the
 * application.
 */
const EXCLUSIONS = [
  { name: "the clock request of the check", matches: (event) => event.event === "host.endpoint.call" && event.fields?.name === "diagnostics.clock" },
  { name: "the recording of the check", matches: (event) => event.event === "native.capture.lifecycle" ||
    (event.event === "native.observe.counted" &&
      ["capture.requests", "capture.refreshes", "stall_watch.capture_turns"].includes(event.fields?.source)) ||
    (event.event === "native.main.turn" && event.fields?.capture === true) },
  // The watch describes each turn that the span holds: the timers due at its wake, the stacks read in a turn of a millisecond or
  // more, and the counts of its descriptions and reads. They are records about a turn, which the turn itself counts as work.
  { name: "the records of the watch about a turn", matches: (event) => ["native.main.due", "native.main.sample"].includes(event.event) ||
    (event.event === "native.observe.counted" && ["stall_watch.descriptions", "stall_watch.samples"].includes(event.fields?.source)) },
];

/**
 * Other processes and the system make AppKit run turns of the main thread that are no work of the application, and the native library
 * records what causes each (docs/spec/logging.md#entrances): a change of the screen parameters, which a change of the Dock or of a
 * display makes (`native.screen.changed`), a notification of the workspace, which Launch Services posts when any process starts, ends
 * or changes its name (`native.workspace.notified`), a change of the keyboard input source of the system, which a person or another
 * application makes and which AppKit answers by updating the key equivalents of the menus for the new layout
 * (`native.input.source_changed`), each answered in the turns around the record, a change of the extensions of the system, which
 * WebKit answers one second later with the queries of the sharing services (ServicesController of WebKit), whose turns ended 1.07 s
 * after the change in a System Trace of the check, so a record up to two seconds before the span marks it (`native.services.changed`), and a move of a window that the window server reports
 * (`native.window.server_moved`), which AppKit answers two seconds later. A span with such a turn, a record from the
 * start of the span minus its delay to the answer of the clock after its stop, is measured again, at most SPAN_ATTEMPTS times.
 */
const OUTSIDE = [
  { event: "native.screen.changed", delayNs: 0n },
  { event: "native.workspace.notified", delayNs: 0n },
  { event: "native.input.source_changed", delayNs: 0n },
  { event: "native.services.changed", delayNs: 2_000_000_000n },
  { event: "native.window.server_moved", delayNs: 2_000_000_000n },
];
/**
 * A person who uses the computer while the check runs presses buttons in other applications, and AppKit runs a turn of the main thread
 * for each press that a global event monitor of the native library receives (docs/spec/logging.md#entrances). The library records
 * those deliveries in a summary of its counted source that it writes at a later flush, so a summary after the start of the span, up to
 * the last record that the measurement read, makes the span one with input and it is measured again.
 */
const PERSON = ["mouse_buttons.global", "webview_geometry.press_release_elsewhere"];
const SPAN_ATTEMPTS = 3;

const clock = async (s) => clockNanoseconds((await s.request("diagnostics.clock")).mono_ns, "diagnostics.clock mono_ns");

for (const app of Object.values(APPS)) {
  test(`${app.name}: an idle window writes no record over ${IDLE_REFRESHES} delivered display refreshes`, { timeout: 120000 }, async (t) => {
    const s = await open(t, app);
    const started = currentEventOffsets(app.configDir);
    // The recording holds the covered drawing of the window (holdCovered), which changes the activity state of its web views and
    // makes them and AppKit run; the check holds it before it loads the start tab, so that work ends before the loads, whose end the
    // span waits for, and the recording joins the hold.
    const releaseHold = await holdCovered(s);
    s.cleanup(releaseHold);
    const reads = ["host.frame.step", "host.frame.record", "workbench.tab.session.stored", "native.document.load_ended"];
    const { surface } = await fresh(s, { log: LOG, measure: true, reads });
    const prepared = await clock(s);
    // The document of the start tab commits its navigation, and core stores the session of the tab one second later
    // (docs/spec/projects.md#persistence); the window is idle only after that store, so the span starts after it.
    await untilEventLine(app.configDir, started, (line) => line.includes("workbench.tab.session.stored") && line.includes(`"tab":"${surface}"`),
      { catalog: recordCatalog(app), records: ["workbench.tab.session.stored"], ended: s.client.ended });
    // The span starts after WebKit released the network activity of every page of the window that loaded, and after AppKit
    // updated its automatic termination state for the frame changes of the preparation.
    await s.flushLog();
    const loads = readEvents(app.configDir, started).events.filter((event) => event.event === "native.document.load_ended");
    const release = [prepared + FRAME_CHANGE_UPDATE_NS, prepared + WEB_CONTENT_TERMINATION_WATCHDOG_NS, ...loads.map((event) => BigInt(event.mono_ns) + NETWORK_ACTIVITY_RELEASE_NS)]
      .reduce((latest, end) => (end > latest ? end : latest));
    // No event tells that these turns ran, so the check waits for the display: a recording that stops after the still that the
    // host requested after the release ends after it, on the host clock (diagnostics.capture.stop with after). A window request
    // without a result for 10 s is an error record (docs/spec/endpoint.md), so each recording waits at most WAIT_STEP_NS.
    for (let now = await clock(s); release > now; now = await clock(s)) {
      const until = release - now > WAIT_STEP_NS ? now + WAIT_STEP_NS : release;
      const waiting = await s.record({ gap: 1000, seconds: Math.ceil(Number(until - now) / 1e9) + 2 });
      assert.notEqual(waiting.frames, null, "the recording that waits for the release did not start");
      assert.notEqual(await waiting.stop({ after: Number(until) / 1e6 }), null, "the recording that waits for the release did not stop");
    }
    const measure = async () => {
      const window = await s.get("host.window");
      if (!(Number.isFinite(window.refreshRate) && window.refreshRate > 0)) {
        throw new Error(`host.window.refreshRate is ${JSON.stringify(window.refreshRate)}`);
      }
      // The recording plans twice the refreshes of the span at the rate of the display now; a display that delivers fewer fails the
      // count below, whatever its rate.
      const planMs = Math.ceil(2 * IDLE_REFRESHES * 1000 / window.refreshRate);
      const before = await clock(s);
      const recording = await s.record({ gap: 1000, seconds: Math.ceil(planMs / 1000) + 2 });
      assert.notEqual(recording.frames, null, "the recording did not start");
      const offsets = currentEventOffsets(app.configDir);
      const notices = (await s.get("host.log")).notices;
      // A summary of a counted source holds the deliveries since the summary before it, so the flush stores the deliveries before the
      // span and a summary in the span counts only deliveries in the span (docs/spec/logging.md#entrances).
      await s.flushLog();
      const from = await clock(s);
      const to = from + BigInt(planMs) * 1_000_000n;
      // The stop waits on the host for the still at the end of the span, on the capture clock: the Mach clock in milliseconds.
      const stop = await recording.stop({ after: Number(to) / 1e6 });
      assert.notEqual(stop, null, "the recording did not stop");
      const after = await clock(s);
      await s.flushLog();
      const { events } = readEvents(app.configDir, offsets);
      const { refreshes, skewNs } = alignClocks(JSON.parse(readFileSync(stop.displayLink, "utf8")), { before, after });
      const span = idleSpan({ refreshes, events, from, to, exclusions: EXCLUSIONS });
      const published = (await s.get("host.log")).notices - notices;
      t.diagnostic(`${app.name}: ${span.refreshes} refreshes in ${planMs} ms at ${window.refreshRate} Hz, clock skew ${skewNs} ns, ` +
        `frame steps ${window.frames === null ? "not recorded by this host" : "recorded"}, ${published} notices published from the ` +
        `start to the end of the measurement, work ${JSON.stringify(span.work)}, excluded ${JSON.stringify(span.excluded)}`);
      assert.ok(span.refreshes >= IDLE_REFRESHES,
        `the display delivered ${span.refreshes} refreshes in the span, fewer than the ${IDLE_REFRESHES} the check judges`);
      for (const { afterNs, record, fields } of span.records) {
        t.diagnostic(`idle record +${(afterNs / 1e6).toFixed(3)} ms ${record} ${JSON.stringify(fields)}`);
      }
      // The timers due at the wake of each turn of the span name what woke it, and the samples name what ran in a long one.
      for (const event of events) {
        if (!["native.main.due", "native.main.sample"].includes(event.event)) continue;
        const entry = BigInt(event.fields.entry_ns);
        if (entry < from || entry > to) continue;
        t.diagnostic(`turn +${(Number(entry - from) / 1e6).toFixed(3)} ms ${event.event} ${JSON.stringify(event.fields)}`);
      }
      const outside = events.filter((event) => OUTSIDE.some(({ event: name, delayNs }) => event.event === name &&
        BigInt(event.mono_ns) + delayNs > from && BigInt(event.mono_ns) <= after) ||
        (event.event === "native.observe.delivered" && PERSON.includes(event.fields?.source) && BigInt(event.mono_ns) > from));
      return { span, outside };
    };
    let span;
    for (let attempt = 1; ; attempt++) {
      const result = await measure();
      span = result.span;
      if (result.outside.length === 0) break;
      t.diagnostic(`${app.name}: span ${attempt} holds turns of other processes, the system or the input of a person ` +
        `(${result.outside.map((event) => `${event.event} ${JSON.stringify(event.fields)}`).join(", ")}), so the span is measured again`);
      assert.ok(attempt < SPAN_ATTEMPTS, `each of ${SPAN_ATTEMPTS} idle spans holds turns of other processes, the system or the input of a person`);
    }
    await releaseHold();
    assert.deepEqual(span.work, {}, `${app.name} wrote records in an idle span of ${span.refreshes} refreshes`);
  });
}
