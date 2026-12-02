import assert from "node:assert/strict";
import test from "node:test";

import {
  catchUp, commitCadence, contentAfterChange, contentCadence, contentConvergence, displayPeriod, halfSpeedStates, lateLinks, pageRenderingPeriod, periodAt, dragTrips,
  lastInputLatency, sentAt, stepCommitDelays,
} from "../layout-timing.mjs";

/**
 * A layout transaction begun at `begun` and sent to the render server at `committed` (ms), with the path `commitPath`, carried to the
 * screen by the display refresh at `displayed`.
 */
const layout = (ticket, begun, committed, { flushed = null, commitPath = committed === null ? null : "present", displayed = null } = {}) =>
  ({ ticket, begun, requested: null, presented: null, committed, commitPath, openAtCommit: committed === null ? null : 0, flushed,
    displayed });

/** A content frame of a view drawn at `at` (ms on the host clock) at the size `width` x `height`. */
const frame = (at, width, height = 300) => ({ frameTimeMs: at, width, height, timeRange: { lowerMs: at - 1, upperMs: at + 1 } });

test("the display period is the time of one refresh of the display", () => {
  assert.equal(displayPeriod(120), 1000 / 120);
  assert.equal(displayPeriod(60), 1000 / 60);
  assert.throws(() => displayPeriod(null), /refresh rate/);
  assert.throws(() => displayPeriod(0), /refresh rate/);
});

test("a layout is sent at its commit, or at the flush of the transaction that held its commit", () => {
  assert.equal(sentAt(layout(1, 0, 10)), 10);
  assert.equal(sentAt(layout(1, 0, 10, { flushed: 14 })), 14);
  assert.equal(sentAt(layout(1, 0, 10, { flushed: 9 })), 10);
  assert.equal(sentAt(layout(1, 0, null)), null);
  assert.equal(sentAt(layout(1, 0, 10, { commitPath: "cancel" })), null);
});

test("view-drag commits follow one another within two display refreshes", () => {
  const period = 1000 / 120;
  const shown = (ticket, begun, committed, refresh) => layout(ticket, begun, committed, { displayed: 1000 + refresh * period });
  // The refreshes are on the grid of the display; a commit that came late within its period still counts its refresh.
  const passed = commitCadence([shown(1, 0, 5, 1), shown(2, 8, 13.5, 3), shown(3, 16, 22, 5), shown(4, 17, 30, 5),
    shown(5, 200, 210, 30)], { from: 0, to: 40, period });
  assert.deepEqual(passed.refreshes, [2, 2, 0]);
  assert.equal(passed.limit, 2);
  assert.deepEqual(passed.failures, []);

  const late = commitCadence([shown(1, 0, 5, 1), shown(2, 8, 30, 4)], { from: 0, to: 40, period });
  assert.deepEqual(late.failures,
    [`the commit displayed at ${1000 + 4 * period} ms followed the commit before it after 3 display refreshes, more than 2`]);

  assert.deepEqual(commitCadence([shown(1, 0, 5, 1), layout(2, 8, 13)], { from: 0, to: 40, period }).failures,
    ["the commit of ticket 2 has no display refresh"]);
  assert.deepEqual(commitCadence([shown(1, 0, 5, 1)], { from: 0, to: 40, period }).failures,
    ["the drag committed 1 layouts from 0 to 40 ms, fewer than 2"]);
  // A cancelled layout and a layout that did not commit sent nothing to the screen.
  assert.equal(commitCadence([shown(1, 0, 5, 1), layout(2, 8, 9, { commitPath: "cancel" }), layout(3, 9, null), shown(4, 16, 22, 3)],
    { from: 0, to: 40, period }).count, 2);
});

test("the round trips of a native drag run from the first to the last step of each, and a page drag is one", () => {
  assert.deepEqual(dragTrips({ ticks: [1, 2, 3, 10, 11] }), [{ from: 1, to: 11 }]);
  assert.deepEqual(dragTrips({ ticks: [1, 2, 3, 10, 11], tripSteps: [3, 2] }), [{ from: 1, to: 3 }, { from: 10, to: 11 }]);
  assert.throws(() => dragTrips({ ticks: [1, 2, 3], tripSteps: [2, 2] }), /are not the 3 step times of the drag/);
  assert.throws(() => dragTrips({ ticks: [1, 2, 3], tripSteps: [3, 0] }), /are not the 3 step times of the drag/);
  assert.throws(() => dragTrips({ ticks: [] }), /has no step times/);
});

test("view-drag commits follow within two display refreshes inside each round trip, and none spans the press between two", () => {
  const period = 10;
  const shown = (ticket, begun, committed, refresh) => layout(ticket, begun, committed, { displayed: 1000 + refresh * period });
  const layouts = [shown(1, 0, 5, 1), shown(2, 8, 13, 3), shown(3, 60, 65, 8), shown(4, 68, 73, 10)];
  const trips = [{ from: 0, to: 10 }, { from: 60, to: 70 }];
  const passed = commitCadence(layouts, { from: 0, to: 70, period, trips });
  assert.deepEqual(passed.refreshes, [2, 2]);
  assert.equal(passed.count, 4);
  assert.deepEqual(passed.failures, []);
  // Inside a round trip the same gap fails.
  assert.deepEqual(commitCadence(layouts, { from: 0, to: 70, period }).failures,
    [`the commit displayed at ${1000 + 8 * period} ms followed the commit before it after 5 display refreshes, more than 2`]);
  // A round trip with fewer than two commits fails on its own.
  assert.deepEqual(commitCadence(layouts.slice(0, 3), { from: 0, to: 70, period, trips }).failures,
    ["the drag committed 1 layouts from 60 to 70 ms, fewer than 2"]);
});

test("a divider drag commits each step within four display periods, with a median of 2.5 and a 90th percentile of 3", () => {
  const period = 10;
  const passed = stepCommitDelays([layout(1, 0, 20), layout(2, 10, 35), layout(3, 20, 40), layout(4, 30, 40, { commitPath: "cancel" })],
    { from: 0, to: 30, period });
  assert.deepEqual(passed.delays, [2, 2.5, 2]);
  assert.deepEqual([passed.median, passed.p90, passed.longest], [2, 2.5, 2.5]);
  assert.deepEqual(passed.failures, []);

  const slow = stepCommitDelays([layout(1, 0, 45), layout(2, 10, 41), layout(3, 20, 51)], { from: 0, to: 30, period });
  assert.deepEqual(slow.failures, [
    "the layout of ticket 1 committed 4.5 display periods after it began, more than 4",
    "the median delay is 3.1 display periods, more than 2.5",
    "the 90th percentile delay is 4.5 display periods, more than 3",
  ]);

  assert.deepEqual(stepCommitDelays([layout(1, 0, 20), layout(2, 10, null)], { from: 0, to: 30, period }).failures,
    ["the layout of ticket 2 began at 10 ms and did not commit"]);
  assert.deepEqual(stepCommitDelays([layout(1, 50, 60)], { from: 0, to: 30, period }).failures,
    ["no layout began from 0 to 30 ms"]);
});

test("the layout of the last input of a drag follows the layout pipeline", () => {
  const period = 10;
  // Ticket 2 was in flight at the last input and presented at 104; ticket 3, the layout of the last input, began at the next animation
  // frame and was sent 5 display periods after that presentation.
  const inFlight = { ...layout(2, 92, 112), presented: 104 };
  assert.deepEqual(lastInputLatency([layout(1, 0, 10), inFlight, layout(3, 114, 154)], { lastInput: 100, period }),
    { inFlight: 2, from: 104, ticket: 3, begun: 114, sent: 154, delay: 50, limit: 50, failures: [] });
  // With no layout in flight the pipeline starts at the input.
  assert.deepEqual(lastInputLatency([layout(1, 0, 10), layout(2, 108, 140)], { lastInput: 100, period }),
    { inFlight: null, from: 100, ticket: 2, begun: 108, sent: 140, delay: 40, limit: 50, failures: [] });
  // A last input that began no layout keeps the layout in flight, or the one sent before the input.
  assert.deepEqual(lastInputLatency([layout(1, 0, 10), layout(2, 92, 115)], { lastInput: 100, period }).failures, []);
  assert.deepEqual(lastInputLatency([layout(1, 0, 10)], { lastInput: 100, period }).failures, []);
  // A cancelled layout was replaced and is not the layout of the last input.
  const replaced = [layout(1, 101, 105, { commitPath: "cancel" }), layout(2, 106, 130)];
  assert.equal(lastInputLatency(replaced, { lastInput: 100, period }).ticket, 2);

  assert.deepEqual(lastInputLatency([layout(1, 0, 10), layout(2, 112, 151)], { lastInput: 100, period }).failures,
    ["the layout of the last input was sent 51 ms after the last input, more than 50 ms"]);
  assert.deepEqual(lastInputLatency([inFlight, layout(3, 116, 155)], { lastInput: 100, period }).failures,
    ["the layout of the last input was sent 51 ms after the presentation of ticket 2 in flight at the last input, more than 50 ms"]);
  assert.deepEqual(lastInputLatency([layout(1, 0, 10), layout(2, 101, 145)], { lastInput: 100, period }).failures,
    ["the layout of ticket 2 was sent 4.4 display periods after it began, more than 4"]);
  assert.deepEqual(lastInputLatency([layout(1, 0, 10), layout(2, 60, 105)], { lastInput: 100, period }).failures,
    ["the layout of ticket 2 was sent 4.5 display periods after it began, more than 4"]);
  assert.deepEqual(lastInputLatency([layout(1, 0, 10), layout(2, 101, null)], { lastInput: 100, period }).failures,
    ["the layout of ticket 2 began at 101 ms and was not sent"]);
  assert.deepEqual(lastInputLatency([layout(1, 0, null)], { lastInput: 100, period }).failures,
    ["the drag sent no layout", "the layout of ticket 1 began at 0 ms and was not sent"]);
});

test("a maximise or restore catches up with the window within 150 ms of its first resize", () => {
  const at = (width, height = 800) => ({ width, height });
  const laid = (ticket, begun, committed, viewport) => ({ ...layout(ticket, begun, committed), viewport });
  const layouts = [laid(1, 5, 20, at(1000)), laid(2, 60, 80, at(1200)), laid(3, 101, 130, at(1360)), laid(4, 140, 400, at(1360))];
  const resize = (time, width, height = 800) => ({ at: time, width, height });
  const gesture = [resize(0, 1000), resize(50, 1200), resize(100, 1360)];
  assert.deepEqual(catchUp(layouts, gesture), { took: 130, limit: 150, ticket: 3, size: at(1360), failures: [] });
  // The page can lay out the final size before the host reads it from the window: the layout at the final size began before the
  // last resize event, which recorded the content size later (the order of a wailsv3 maximise).
  const early = [laid(220, 1.2, 37, at(1800, 1081))];
  assert.deepEqual(catchUp(early, [resize(0, 1200, 760), resize(0.2, 1200, 760), resize(7.1, 1800, 1081)]),
    { took: 37, limit: 150, ticket: 220, size: at(1800, 1081), failures: [] });
  // A layout without a viewport, or one not sent, is not at the window size.
  assert.deepEqual(catchUp([laid(1, 101, 120, null), laid(2, 102, null, at(1360)), laid(3, 103, 125, at(1360))], gesture),
    { took: 125, limit: 150, ticket: 3, size: at(1360), failures: [] });
  assert.deepEqual(catchUp(layouts.slice(0, 2).concat(laid(3, 101, 160, at(1360))), gesture).failures,
    ["the layout at the window size was sent 160 ms after the first resize, more than 150 ms"]);
  assert.deepEqual(catchUp(layouts.slice(0, 2), gesture).failures, ["no layout was laid out at the window size 1360 x 800"]);
  assert.deepEqual(catchUp(layouts, [resize(0, 1000), { at: 50, width: null, height: null }]).failures,
    ["the window resize at 50 ms recorded no content size"]);
  assert.deepEqual(catchUp(layouts, []).failures, ["the gesture has no window resize"]);
});

test("the rendering period of a page is the display period up to 60 Hz and the whole fraction nearest to 60 Hz above it", () => {
  assert.equal(pageRenderingPeriod(60), 1000 / 60);
  assert.equal(pageRenderingPeriod(50), 20);
  assert.equal(pageRenderingPeriod(120), 1000 * 2 / 120);
  assert.equal(pageRenderingPeriod(144), 1000 * 2 / 144);
  // 90 Hz is 1.5 times 60 Hz; a fractional part of 0.5 rounds down, so a page renders every refresh.
  assert.equal(pageRenderingPeriod(90), 1000 / 90);
  // 100 Hz is 1.67 times 60 Hz, nearer to two refreshes than to one, so a page renders every second refresh.
  assert.equal(pageRenderingPeriod(100), 20);
  assert.throws(() => pageRenderingPeriod(0), /the refresh rate 0 of the display is not a positive number/);
});

test("the content frames of a view drag follow one another within 1.5 rendering periods", () => {
  const each = (ticks, period) => ({ ticks, periods: ticks.map(() => period) });
  const frames = [frame(0, 100), frame(100, 110), frame(116, 120), frame(140, 130), frame(500, 130)];
  assert.deepEqual(contentCadence(frames, { from: 100, to: 170, ...each([100, 116, 132], 16) }),
    { count: 3, intervals: [16, 24], periods: [16, 16], failures: [] });
  // One missed update in fewer than eight intervals is more than one in eight.
  assert.deepEqual(contentCadence([frame(100, 110), frame(133, 120)], { from: 100, to: 170, ...each([100, 116], 16.5) }).failures,
    ["1 of 1 content intervals were longer than 1.5 rendering periods of their moment, more than 0, one in eight rounded down"]);
  // One missed update among eight intervals is a single slip of one period, which passes.
  const slipped = [100, 116, 132, 165, 181, 197, 213, 229, 245].map((at, index) => frame(at, 110 + index));
  const steps = [100, 116, 132, 148, 164, 180, 196, 212, 228, 244];
  assert.deepEqual(contentCadence(slipped, { from: 100, to: 250, ...each(steps, 16) }).failures, []);
  // Two missed updates in a row fail, though each interval is within 2.5 periods.
  const twice = [100, 116, 149, 182, 198, 214, 230, 246, 262, 278, 294, 310, 326, 342, 358, 374, 390, 406].map((at, index) => frame(at, 110 + index));
  assert.deepEqual(contentCadence(twice, { from: 100, to: 410, ...each([100, 116, 132, 148], 16) }).failures,
    ["the content frames at 149 ms and 182 ms followed the frames before them after 33 ms and 33 ms, two missed rendering updates in a row"]);
  // An interval over 2.5 periods misses more than one update.
  const long = [100, 116, 158, 174, 190, 206, 222, 238, 254].map((at, index) => frame(at, 110 + index));
  assert.deepEqual(contentCadence(long, { from: 100, to: 260, ...each(steps, 16) }).failures,
    ["the content frame at 158 ms followed the frame before it after 42 ms, more than 2.5 rendering periods of 16 ms"]);
  // At 120 Hz the same rule follows the shorter period.
  assert.deepEqual(contentCadence([frame(100, 110), frame(117, 120)], { from: 100, to: 170, ...each([100, 108], 8.25) }).failures,
    ["1 of 1 content intervals were longer than 1.5 rendering periods of their moment, more than 0, one in eight rounded down"]);
  assert.deepEqual(contentCadence([frame(100, 110)], { from: 100, to: 170, ...each([100, 116, 132], 16) }).failures,
    ["the view drew 1 content frames during the drag, fewer than 2"]);
  // A drag that gave no new size within 1.5 periods gave the view nothing to draw.
  assert.deepEqual(contentCadence(frames, { from: 100, to: 170, ...each([100, 130], 16) }).failures,
    ["the step of the drag at 130 ms followed the step before it after 30 ms, more than 1.5 rendering periods of 16 ms"]);
  assert.throws(() => contentCadence(frames, { from: 100, to: 170, ticks: [100, 116] }),
    /the rendering periods undefined are not one positive number for each of the 2 steps/);
  assert.throws(() => contentCadence(frames, { from: 100, to: 170, ticks: [100, 116], periods: [16] }),
    /the rendering periods \[16\] are not one positive number for each of the 2 steps/);
});

test("each content interval of a drag is judged by the rendering period at its moment, also when the display changes", () => {
  // The window moves from a 60 Hz display to a 120 Hz display at 148 ms: the steps before it are paced by 16.7 ms, the steps after it
  // by 8.33 ms, and the page renders at 16.7 ms on both (pageRenderingPeriod).
  const ticks = [100, 116.7, 133.3, 150, 158.3, 166.7, 175, 183.3, 191.7, 200];
  const periods = ticks.map((tick) => (tick < 148 ? pageRenderingPeriod(60) : pageRenderingPeriod(120)));
  const steady = [100, 116.7, 133.3, 150, 166.7, 183.3, 200].map((at, index) => frame(at, 110 + index));
  assert.deepEqual(contentCadence(steady, { from: 100, to: 200, ticks, periods }).failures, []);
  // A display of 240 Hz renders the page at 16.7 ms too; a display of 50 Hz at 20 ms, so after a change to it an interval of 20 ms is
  // one update, which an interval of 16.7 ms would judge as a slip.
  const slower = ticks.map((tick) => (tick < 148 ? pageRenderingPeriod(60) : pageRenderingPeriod(50)));
  const fiftyHz = [100, 116.7, 133.3, 150, 170, 190, 210].map((at, index) => frame(at, 110 + index));
  assert.deepEqual(contentCadence(fiftyHz, { from: 100, to: 210, ticks: [...ticks.slice(0, 4), 170, 190, 210],
    periods: [...slower.slice(0, 4), 20, 20, 20] }).failures, []);
  assert.equal(periodAt(ticks, periods, 90), periods[0], "a time before the first step has the period of the first step");
  assert.equal(periodAt(ticks, periods, 160), pageRenderingPeriod(120));
});

test("the view draws its final size within 3 rendering periods after the drag when that size differs from the last size of the drag", () => {
  // At 60 Hz the page renders every 16.7 ms, so the limit is 50 ms; at 50 Hz every 20 ms, so the limit is 60 ms.
  const period = pageRenderingPeriod(60);
  assert.deepEqual(contentConvergence([frame(90, 100), frame(110, 120), frame(130, 140)], { end: 100, period }),
    { applicable: true, took: 31, limit: 3 * period, failures: [] });
  assert.deepEqual(contentConvergence([frame(90, 100), frame(152, 140)], { end: 100, period }).failures,
    [`the view drew its final size 53 ms after the drag, more than 3 rendering periods of ${period} ms`]);
  assert.deepEqual(contentConvergence([frame(90, 100), frame(152, 140)], { end: 100, period: pageRenderingPeriod(50) }).failures, []);
  assert.deepEqual(contentConvergence([frame(90, 140), frame(150, 140)], { end: 100, period }),
    { applicable: false, took: null, limit: 3 * period, failures: [] });
  assert.deepEqual(contentConvergence([frame(120, 140)], { end: 100, period }).failures, ["the view drew no content frame during the drag"]);
  assert.throws(() => contentConvergence([frame(90, 100)], { end: 100 }), /the rendering period undefined is not a positive number/);
});

test("a card layout change shows the content at the new size within 3 rendering periods", () => {
  const period = pageRenderingPeriod(60);
  assert.deepEqual(contentAfterChange([frame(0, 100), frame(30, 100), frame(50, 180), frame(60, 180)], { began: 20, changedAt: 20, period }),
    { took: 31, limit: 3 * period, failures: [] });
  assert.deepEqual(contentAfterChange([frame(0, 100), frame(72, 180)], { began: 20, changedAt: 20, period }).failures,
    [`the view drew its new size 53 ms after the change, more than 3 rendering periods of ${period} ms`]);
  assert.deepEqual(contentAfterChange([frame(0, 100), frame(40, 100)], { began: 20, changedAt: 20, period }).failures,
    ["the view drew no new size after the change"]);
  assert.deepEqual(contentAfterChange([frame(40, 180)], { began: 20, changedAt: 20, period }).failures,
    ["the view drew no content frame before the change"]);
  assert.throws(() => contentAfterChange([frame(0, 100)], { began: 20, changedAt: 20, period: 0 }), /the rendering period 0 is not a positive number/);
});

test("a content frame of a card change drawn before its first layout was sent belongs to the change", () => {
  // The change began at 20 and its first layout was sent at 50; the view drew the new size at 40, before the sending.
  const period = pageRenderingPeriod(60);
  const frames = [frame(0, 100), frame(40, 180)];
  assert.deepEqual(contentAfterChange(frames, { began: 20, changedAt: 50, period }), { took: -9, limit: 3 * period, failures: [] });
  // That frame is not a frame of the drag that ended at 10: the drag kept its last size.
  assert.deepEqual(contentConvergence(frames.filter(({ timeRange }) => timeRange.upperMs < 20), { end: 10, period }),
    { applicable: false, took: null, limit: 3 * period, failures: [] });
});

test("each late step and content interval of a drag names the link of the chain from the display refresh that took the time", () => {
  const periods = [16, 16, 16];
  const steps = (refreshes, ticks, turns = []) => lateLinks({ ticks, periods, refreshes, layouts: [], resizes: [], contentFrames: [],
    turns, from: 100, to: 200, halfSpeed: [] }).map(({ late, link }) => `${late} ${link}`);
  // The refresh that paced the step came two periods after the refresh before it, and no turn of the main thread covered the
  // refresh between: the display link delivered no refresh.
  assert.deepEqual(steps([[116, 100.5], [132, 116.5], [166, 150.2]], [100.6, 116.6, 150.3]), ["step refresh"]);
  // A turn of the main thread longer than a period held the callback of the refresh between.
  assert.deepEqual(steps([[116, 100.5], [132, 116.5], [166, 150.2]], [100.6, 116.6, 150.3], [{ entry: 118, ret: 145 }]),
    ["step main-turn"]);
  // The refresh came on time and its callback ran more than half a period after it.
  assert.deepEqual(steps([[116, 100.5], [132, 116.5], [148, 141]], [100.6, 116.6, 141.2]), ["step callback"]);
  // The callback ran on time and the step was sent more than half a period after it.
  assert.deepEqual(steps([[116, 100.5], [132, 116.5], [148, 132.5]], [100.6, 116.6, 142]), ["step send"]);
  assert.deepEqual(steps([[116, 100.5], [132, 116.5], [148, 132.5]], [100.6, 116.6, 132.7]), []);

  const onTime = { ticks: [100.6, 116.6, 132.6], periods, refreshes: [[116, 100.5], [132, 116.5], [148, 132.5]], turns: [], from: 100,
    to: 200, halfSpeed: [] };
  const frames = [frame(110, 100), frame(127, 110), frame(160, 120)];
  // The steps and the transaction were on time and the document of the view resized late: the page rendered late.
  assert.deepEqual(lateLinks({ ...onTime, contentFrames: frames, layouts: [layout(1, 133, 158)], resizes: [157] })
    .map(({ late, link }) => `${late} ${link}`), ["content page-resize"]);
  // The document resized on time and the transaction committed late.
  assert.deepEqual(lateLinks({ ...onTime, contentFrames: frames, layouts: [layout(1, 133, 158)], resizes: [135] })
    .map(({ late, link }) => `${late} ${link}`), ["content transaction"]);
  // The transaction resized the document and committed on time, and the page drew no frame of that size within the interval.
  assert.deepEqual(lateLinks({ ...onTime, contentFrames: frames, layouts: [layout(1, 133, 140)], resizes: [135] })
    .map(({ late, link }) => `${late} ${link}`), ["content page-frame"]);
  assert.deepEqual(lateLinks({ ...onTime, contentFrames: frames, layouts: [], resizes: [] })
    .map(({ late, link }) => `${late} ${link}`), ["content unexplained"]);
  // A content interval that holds a late step follows that step.
  assert.deepEqual(lateLinks({ ...onTime, ticks: [100.6, 116.6, 150.3], refreshes: [[116, 100.5], [132, 116.5], [166, 150.2]],
    contentFrames: frames, layouts: [], resizes: [] }).map(({ late, link }) => `${late} ${link}`), ["step refresh", "content step"]);
  assert.throws(() => lateLinks({ ...onTime, refreshes: [[116, 100.5]], contentFrames: [], layouts: [], resizes: [] }),
    /the drag has 3 steps and 1 refreshes/);
});

test("the records of the half-speed inputs of WebKit become the states of each input on the drag clock", () => {
  const record = (event, ms, fields) => ({ event, mono_ns: ms * 1e6, fields });
  assert.deepEqual(halfSpeedStates([
    record("native.window_server.modifications", 10, { stopped: true }),
    record("native.power.state", 20, { lowPower: false, thermal: "serious" }),
    record("native.window.occlusion", 30, { window: 7, visible: false }),
    record("native.main.turn", 40, {}),
  ]), [
    { at: 10, input: "window modifications stopped", on: true },
    { at: 20, input: "low power mode", on: false },
    { at: 20, input: "thermal mitigation", on: true },
    { at: 30, input: "window 7 occluded", on: true },
  ]);
  assert.throws(() => halfSpeedStates([record("native.power.state", 20, { lowPower: false, thermal: "hot" })]),
    /native.power.state at 20 ms has the thermal state "hot"/);
});

test("each late content interval states the half-speed inputs of WebKit in force and the inputs without a record", () => {
  const onTime = { ticks: [100.6, 116.6, 132.6], periods: [16, 16, 16], refreshes: [[116, 100.5], [132, 116.5], [148, 132.5]], turns: [],
    from: 100, to: 200, contentFrames: [frame(110, 100), frame(127, 110), frame(160, 120)], layouts: [layout(1, 133, 140)], resizes: [135] };
  const content = (halfSpeed) => lateLinks({ ...onTime, halfSpeed }).map(({ halfSpeed: inForce, unknown }) => ({ inForce, unknown }));
  const known = [
    { at: 50, input: "window modifications stopped", on: false },
    { at: 50, input: "low power mode", on: false },
    { at: 50, input: "thermal mitigation", on: false },
    { at: 50, input: "the window of the check occluded", on: false },
  ];
  // No input was in force: the page rendered late for a cause other than the throttling of WebKit.
  assert.deepEqual(content(known), [{ inForce: [], unknown: [] }]);
  // The window modifications stopped before the interval, and a window was occluded inside it.
  assert.deepEqual(content([...known, { at: 120, input: "window modifications stopped", on: true },
    { at: 140, input: "window 7 occluded", on: true }]), [{ inForce: ["window modifications stopped", "window 7 occluded"], unknown: [] }]);
  // A state that ended before the interval is not in force.
  assert.deepEqual(content([...known, { at: 60, input: "low power mode", on: true }, { at: 70, input: "low power mode", on: false }]),
    [{ inForce: [], unknown: [] }]);
  // An input with no record before or in the interval is unknown, not off.
  assert.deepEqual(content(known.slice(1)), [{ inForce: [], unknown: ["window modifications stopped"] }]);
  assert.match(lateLinks({ ...onTime, halfSpeed: [...known, { at: 120, input: "low power mode", on: true }] })[0].detail,
    /half-speed inputs in force: low power mode$/);
});
