// The page side of the event writer (docs/spec/logging.md#writers). An event is queued without waiting; the events of
// one turn travel to the host in one call, and one call is in flight at a time so the host receives them in order.
import { boundedJson, byteLength, cutBytes } from "./bounded-json.js";

const LEVELS = new Set(["error", "warn", "info", "debug", "trace"]);
const DEFAULT_MAX_EVENTS = 4096;
const DEFAULT_MAX_BYTES = 4 * 1024 * 1024;
// The interval in milliseconds between two reports of the counts of the gate (docs/spec/logging.md#policy).
const GATED_REPORT_MS = 1000;
// The most queued events that one batch call carries (docs/spec/logging.md#bounds). The rest stays queued and the next call sends it.
const BATCH_EVENTS = 256;

// The fields of an event over this many bytes of JSON text are replaced by their head, which keeps the first HEAD_BYTES bytes of
// the text, and the event says `truncated` (docs/spec/logging.md#bounds).
const FIELDS_LIMIT = 65536;
const HEAD_BYTES = 4096;
// The bytes that the time, the level and the keys of an event add to its name and fields in the charge of the queue.
const EVENT_OVERHEAD_BYTES = 64;

// The number of clock requests that anchor the clock of the page to the clocks of the host.
const ANCHOR_SAMPLES = 5;

// The most readings that the measurement of the resolution of the clock of the page takes. The readings of
// `performance.now()` advance in steps of the clock of the engine, and the first step that a bounded run of readings
// observes is the resolution, so a time of the page differs from the clock of the host by half the shortest round trip
// plus that step (docs/spec/logging.md#writers).
const STEP_READINGS = 100_000;

// A correlation identifier is not empty and holds no quote, no backslash and no control character, as the host requires.
const CID = /^[^"\\\u0000-\u001f\u007f]+$/;

/**
 * The fields as the queue stores them and the bytes that they charge. The fields are serialized only up to FIELDS_LIMIT bytes, so
 * the cost does not depend on their size; fields over the bound become `{head, truncated: true}`. Fields that JSON cannot
 * serialize (a cycle, a BigInt) are an error of the caller.
 */
function boundFields(fields) {
  const { text, truncated } = boundedJson(fields, FIELDS_LIMIT);
  if (text === undefined) return { stored: {}, bytes: 2 };
  // The event stores the value of its fields at the time it was emitted: the text is read back, so a later change of the object or
  // a getter that reads later state does not reach the batch.
  if (!truncated) return { stored: JSON.parse(text), bytes: byteLength(text) };
  const { text: head } = cutBytes(text, HEAD_BYTES);
  return { stored: { head, truncated: true }, bytes: HEAD_BYTES + 32 };
}

// The events of a writer that pass every gate, by the part of their name after the layer: `<layer>.start` marks the start of a
// document and is emitted by its first module, before the policy of the setting reaches the gate, and a reader finds the reload of
// a document by it (docs/spec/logging.md#policy); `<layer>.fixture.step` marks each step of a window check's fixture at the level
// that the diagnostic test marks use; `<layer>.session.open` and `<layer>.session.end` are the only record of when an owned session
// began and why it ended, so a policy that stores no lifecycle info still says which reason ended a session.
const UNGATED = ["start", "fixture.step", "session.open", "session.end"];

/** Whether a value is a non-empty string. */
const named = (value) => typeof value === "string" && value !== "";

/**
 * The clock of a page as data and a timer: `now()` is the reading in milliseconds that every instant of the batcher is taken from,
 * and `after(callback, ms)` runs the callback once when `ms` milliseconds of that clock have passed. A runtime module exports the
 * platform clock as `clock` (docs/spec/plugins.md#runtime-module), and a test runtime exports a clock whose instants the test gives.
 */
export const platformClock = {
  now: () => performance.now(),
  // timer port: the timer of the platform clock; the batcher states the reason of each timer at its call.
  after: (callback, ms) => setTimeout(callback, ms),
};

/**
 * Whether the counts of the gate are due: a count is held (`counted`) and the interval has passed since the reading `gatedAt` of the
 * last report. The decision is a function of the two readings, so the batch that carries a count follows from the instants that the
 * page passes and not from the time that the code takes.
 */
export function gatedDue({ counted, gatedAt, at, interval = GATED_REPORT_MS }) {
  return counted && at - gatedAt >= interval;
}

/**
 * The milliseconds until the counts of the gate are reported by a timer, or null when no timer is armed. A batch in flight holds
 * no timer: its end sends a count that is due or waits for the rest of the interval, which starts at `gatedAt`, the reading of the
 * last report. `at` is the reading now, and `interval` is the interval in milliseconds.
 */
export function gatedWait({ counted, sending, gatedAt, at, interval = GATED_REPORT_MS }) {
  if (!counted || sending) return null;
  return Math.max(0, interval - (at - gatedAt));
}

/**
 * The page has no wall clock or monotonic clock in microseconds: `Date.now()` has a resolution of a millisecond, and
 * `performance.now()` counts from the start of the document at the resolution that the engine allows. An event stores the
 * reading of `performance.now()` when it is queued. Before the first batch leaves, the page reads the clocks of the host with
 * the request `{action: "clock"}` several times, keeps the answer whose round trip was the shortest, and takes the middle of
 * that round trip as the moment of the answer. Every event then has the wall clock `ts_us` and the monotonic clock `mono_ns` of
 * the host at its own reading, so the layers of one input compare (docs/spec/logging.md#limits).
 */
/**
 * `writer` is `{layer, member, identity}`: the layer of the records of the batcher and of its ungated events, and the member that
 * names the document on every event of a batch with its identity (docs/spec/logging.md#event). The workbench gives
 * `{layer: "workbench", member: "start", identity}` and a view page `{layer: "page", member: "page", identity}`.
 */
export function createEventBatcher({ call, report, maxEvents = DEFAULT_MAX_EVENTS, maxBytes = DEFAULT_MAX_BYTES,
  now = platformClock.now, timer = platformClock.after, gatedReportMs = GATED_REPORT_MS,
  classify = () => undefined, gate = null, writer }) {
  if (!named(writer?.layer) || !named(writer?.member) || !named(writer?.identity)) {
    throw new TypeError(`createEventBatcher requires the writer {layer, member, identity} of the document as non-empty strings, found ${JSON.stringify(writer)}`);
  }
  const { layer, member, identity } = writer;
  const ungated = new Set(UNGATED.map((name) => `${layer}.${name}`));
  // The names of the records that the batcher writes about itself, in the layer of its writer.
  const own = { dropped: `${layer}.log.dropped`, gated: `${layer}.log.gated`, clock: `${layer}.log.clock` };
  // A record of the batcher at the reading `at` of the clock of the page; `scripts/event-sources.json` declares it as an emit site.
  const ownRecord = (at, level, event, fields) => ({ at, level, event, fields });
  let queue = [];
  let queueBytes = 0;
  // The refused events by the bound that refused them: {count, bytes} for each reason.
  let lost = new Map();
  // The events that a closed gate refused, by class and level: {class, level, count}; the next batch reports them.
  let gated = new Map();
  // The counts of the gate leave when a second has passed since the earlier report, and at a flush; a report with each batch
  // stored more events than a narrow policy removed (docs/spec/logging.md#policy). No event marks the end of the second,
  // so one timer waits for it while counts are held.
  let gatedAt = now();
  let gatedTimer = false;
  const gatedIsDue = (at) => gatedDue({ counted: gated.size > 0, gatedAt, at, interval: gatedReportMs });
  let scheduled = false;
  let sending = null;
  let anchor = null;

  // The resolution of the clock of the page in microseconds: the first step that a bounded run of readings observes,
  // and 1 when no reading of the run advanced (a floor, never zero, so the stated bound stays a bound).
  const resolutionOfClock = () => {
    const started = now();
    for (let reading = 0; reading < STEP_READINGS; reading += 1) {
      const stepped = now();
      if (stepped !== started) return Math.max(1, Math.round((stepped - started) * 1000));
    }
    return 1;
  };

  const anchored = async () => {
    if (anchor) return anchor;
    let best = null;
    for (let sample = 0; sample < ANCHOR_SAMPLES; sample += 1) {
      const started = now();
      const answer = await call({ action: "clock" });
      const ended = now();
      if (!Number.isInteger(answer?.ts_us) || !Number.isInteger(answer?.mono_ns) || answer.ts_us <= 0 || answer.mono_ns <= 0) {
        throw new Error(`the host answered the clock request with ${JSON.stringify(answer)}`);
      }
      if (best === null || ended - started < best.trip) {
        best = { trip: ended - started, at: (started + ended) / 2, ts_us: answer.ts_us, mono_ns: answer.mono_ns };
      }
    }
    anchor = { ...best, resolution_us: resolutionOfClock() };
    return anchor;
  };

  const send = async (force = false) => {
    scheduled = false;
    // One reading decides the report of the counts and stamps its records, so the batch follows from that instant.
    const reportedAt = now();
    const reportGated = gated.size > 0 && (force || gatedIsDue(reportedAt));
    if (sending || (queue.length === 0 && lost.size === 0 && !reportGated)) return;
    // A batch carries at most BATCH_EVENTS queued events. The rest stays queued, and the chain after this call sends it at once.
    const events = queue.slice(0, BATCH_EVENTS);
    queue = queue.slice(BATCH_EVENTS);
    // The queued events of this batch, and their bytes, are the ones a refusal loses; the records that the batch adds below are not counted.
    const queued = events.length;
    const queuedBytes = events.reduce((sum, entry) => sum + entry.payload, 0);
    let carried = new Map();
    let refused = false;
    // The statement of the anchor that this batch carries: a refused batch loses it, so it is counted with the queued events.
    let clockStated = 0;
    // The bytes of the clock statement of this batch, which a refusal counts with the queued events.
    let clockPayload = 0;
    for (const entry of events) queueBytes -= entry.charge;
    // The waits end with the batch that carries their record, so each record names its own waiter.
    const mine = events.filter((entry) => entry.waiter !== undefined).map((entry) => entry.waiter);
    {
      // The refused events had no place in the queue; each loss is stored in front of the events that follow it.
      for (const [reason, { count, bytes }] of [...lost].reverse()) {
        // events: page.log.dropped, workbench.log.dropped
        events.unshift(ownRecord(now(), "warn", own.dropped, { count, bytes, reason }));
      }
      // The counts of this batch are kept until it is relayed, so that a refusal can carry them again.
      carried = lost;
      lost = new Map();
      // The events that the gate refused are reported with the exact count for each class and level; the report passes every gate.
      if (reportGated) {
        for (const entry of [...gated.values()].reverse()) {
          // events: page.log.gated, workbench.log.gated
          events.unshift(ownRecord(reportedAt, "info", own.gated, { class: entry.class, level: entry.level, count: entry.count }));
        }
        gated = new Map();
        gatedAt = reportedAt;
      }
    }
    sending = (async () => {
      try {
        const base = await anchored();
        // The first batch states the round trip of the anchor: a time of the page differs from the clock of the host by at most
        // half of it, which a reader needs to order the events of the page among those of the host.
        if (!base.stated) {
          base.stated = true;
          clockStated = 1;
          // events: page.log.clock, workbench.log.clock
          const clockFields = { trip_us: Math.round(base.trip * 1000), resolution_us: base.resolution_us };
          events.unshift(ownRecord(base.at, "info", own.clock, clockFields));
          clockPayload = boundFields(clockFields).bytes + byteLength(own.clock);
        }
        // Every event names the document that wrote it in the member of its writer (docs/spec/logging.md#event).
        const stamped = events.map(({ at, cids, charge, payload, waiter, ...rest }) => ({
          ts_us: Math.round(base.ts_us + (at - base.at) * 1000),
          mono_ns: Math.round(base.mono_ns + (at - base.at) * 1e6),
          [member]: identity,
          ...rest,
          ...(cids === undefined ? {} : { cids }),
        }));
        await call({ action: "batch", events: stamped });
      } catch (error) {
        report(new Error(`page event batch of ${events.length} events failed: ${error.message}`, { cause: error }));
        refused = true;
        // The counts that this batch carried are kept for the next batch, and the refused queued events are added to them. A refusal does
        // not send again at once: the next send starts from a new event or from the next interval, so the sends stay bounded.
        const lostEvents = queued + clockStated;
        const reasons = lostEvents > 0 ? [...carried, ["the host refused the batch", { count: lostEvents, bytes: queuedBytes + clockPayload }]] : carried;
        for (const [reason, { count, bytes }] of reasons) {
          // default: a reason that no earlier batch lost starts with zero counts, so its counts accumulate from this batch.
          const held = lost.get(reason) ?? { count: 0, bytes: 0 };
          lost.set(reason, { count: held.count + count, bytes: held.bytes + bytes });
        }
      }
    })();
    await sending;
    sending = null;
    for (const end of mine) end();
    // After a refusal the counts wait for the next batch, which an event or the next interval starts, so a refusal sends nothing again at once.
    if (queue.length > 0 || (lost.size > 0 && !refused) || gatedIsDue(now())) await send();
    awaitGated();
  };

  // A batch in flight holds no timer: the end of that batch sends a count that is due or waits for the rest of the interval.
  const awaitGated = () => {
    const wait = gatedWait({ counted: gated.size > 0, sending: sending !== null, gatedAt, at: now(), interval: gatedReportMs });
    if (gatedTimer || wait === null) return;
    gatedTimer = true;
    // `timer(callback, ms)` arms the report of the counts; the platform timer is the default.
    // timer after a gated count: the counts of the gate leave once per interval, and no event marks the end of that interval.
    timer(() => {
      gatedTimer = false;
      send().then(awaitGated, report);
    }, wait);
  };

  const schedule = () => {
    if (scheduled) return;
    scheduled = true;
    queueMicrotask(send);
  };

  // The identifiers of an event: a list that the host accepts, or none. A list that it would refuse is reported and left out
  // of the event, so one wrong identifier does not make the host refuse the whole batch.
  const checkedCids = (event, cids) => {
    if (cids === undefined) return undefined;
    if (!Array.isArray(cids) || !cids.every((cid) => typeof cid === "string" && CID.test(cid))) {
      report(new TypeError(`the cids of ${event} are not an array of non-empty strings without a quote, a backslash or a control character: ${JSON.stringify(cids)}`));
      return undefined;
    }
    return cids.length === 0 ? undefined : cids;
  };

  const refuse = (reason, payload) => {
    // default: the first refusal for a reason starts its count at zero.
    const held = lost.get(reason) ?? { count: 0, bytes: 0 };
    lost.set(reason, { count: held.count + 1, bytes: held.bytes + payload });
    schedule();
    return false;
  };

  // The question of a producer before it builds the fields of an event: whether an event of the class and the level is stored. A closed
  // gate counts the event, which the producer then does not build.
  const open = (klass, level) => {
    if (gate === null || gate.enabled(klass, level)) return true;
    // default: the first refusal of a class and a level starts its count at zero.
    const held = gated.get(`${klass}/${level}`) ?? { class: klass, level, count: 0 };
    gated.set(`${klass}/${level}`, { ...held, count: held.count + 1 });
    awaitGated();
    return false;
  };

  // Whether an event of the level and the name is stored now, as the writers judge it (PassesEveryGate of sok, passes_every_gate of
  // soksak_sok::event_log): an event without a class, an event that passes every gate, the clock of the batcher among them, and an
  // event that the policy stores. It counts nothing, so a producer asks it before it reads fields that it computes for the event.
  const admits = (level, event) => {
    if (!LEVELS.has(level)) throw new TypeError(`event level ${JSON.stringify(level)} is not one of ${[...LEVELS].join(", ")}`);
    const klass = classify(event);
    return klass === undefined || ungated.has(event) || event === own.clock || gate === null || gate.enabled(klass, level);
  };

  // `fields` is the object of the event or a function that builds it; the function runs only for an event that the gate stores.
  const emit = (level, event, fields = {}, cids = undefined) => {
    if (!LEVELS.has(level)) throw new TypeError(`event level ${JSON.stringify(level)} is not one of ${[...LEVELS].join(", ")}`);
    const klass = classify(event);
    if (klass !== undefined && !ungated.has(event) && !open(klass, level)) return false;
    const { stored, bytes } = boundFields(typeof fields === "function" ? fields() : fields);
    const charge = bytes + event.length + EVENT_OVERHEAD_BYTES;
    // The bound counts the charge, and a refused event counts its payload: the bytes of its fields and its name (docs/spec/logging.md#bounds).
    const payload = bytes + byteLength(event);
    if (queue.length >= maxEvents) return refuse("the page queue was full", payload);
    if (queueBytes + charge > maxBytes) return refuse(`the page queue reached ${maxBytes} bytes`, payload);
    const checked = checkedCids(event, cids);
    queue.push({ at: now(), level, event, fields: stored, charge, payload, ...(checked === undefined ? {} : { cids: checked }) });
    queueBytes += charge;
    schedule();
    return true;
  };

  // Queues an event like `emit`, and returns a promise that ends when the batch that carries the event was relayed, or at once
  // when the queue refused the event. The failure of the relay is reported through `report`, not through this promise.
  const emitAndWait = (level, event, fields = {}, cids = undefined) => new Promise((resolve) => {
    if (!emit(level, event, fields, cids)) {
      resolve();
      return;
    }
    queue[queue.length - 1].waiter = resolve;
  });

  const flush = async () => {
    while (sending) await sending;
    await send(true);
    while (sending) await sending;
  };

  return { emit, emitAndWait, flush, gate: open, admits };
}
