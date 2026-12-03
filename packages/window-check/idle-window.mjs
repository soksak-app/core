// The judgement of an idle window (docs/spec/debug.md#files): over a span of display refreshes that the display of the window
// delivered, the application records no work, so the window runs no frame step and receives no notice. The refreshes come from the
// display-link trace of a recording (display-link.json) and the work from the host event logs; both clocks are the Mach clock, and
// alignClocks shows that by measurement before a refresh and a record are compared.

const DECIMAL = /^(0|[1-9][0-9]*)$/;

/** The nanoseconds of a raw Mach time in decimal with the Mach timebase of its observation. */
function machNanoseconds(raw, numerator, denominator, name) {
  if (typeof raw !== "string" || !DECIMAL.test(raw)) throw new Error(`${name} is ${JSON.stringify(raw)}, not a raw Mach time in decimal`);
  if (!Number.isSafeInteger(numerator) || numerator <= 0 || !Number.isSafeInteger(denominator) || denominator <= 0) {
    throw new Error(`${name} has the Mach timebase ${numerator}/${denominator}`);
  }
  return BigInt(raw) * BigInt(numerator) / BigInt(denominator);
}

/** The nanoseconds of a mono_ns value in decimal, as diagnostics.clock answers it. */
export function clockNanoseconds(value, name = "mono_ns") {
  if (typeof value !== "string" || !DECIMAL.test(value) || value === "0") {
    throw new Error(`${name} is ${JSON.stringify(value)}, not positive nanoseconds in decimal`);
  }
  return BigInt(value);
}

/**
 * The refreshes of a display-link trace on the host event clock, with the measurement that puts them there. Each observation holds
 * its callback time on the raw Mach clock (callbackTime) and on the Core Animation media clock (callbackMediaTime), and the timestamp
 * of its refresh on the media clock. The host event clock (mono_ns, diagnostics.clock) is CLOCK_UPTIME_RAW, the Mach clock in
 * nanoseconds, so the alignment requires that every callback lies between the clock reads `before` and `after` that bracket the
 * recording, and that the media clock and the Mach clock of each callback differ by less than one display period. A refresh is then
 * at its media timestamp on the host event clock. Returns `{refreshes: [{ns, periodNs}], skewNs}`, skewNs the largest difference of
 * the two clocks of a callback.
 */
export function alignClocks(link, { before, after }) {
  if (link?.state !== "available") throw new Error(`the display link is ${link?.state}: ${link?.reason}`);
  if (link.omittedObservations !== 0) throw new Error(`the display link omitted ${link.omittedObservations} observations`);
  if (!Array.isArray(link.observations) || link.observations.length === 0) throw new Error("the display link holds no observation");
  if (before >= after) throw new Error(`the clock read before the recording (${before} ns) is not before the read after it (${after} ns)`);
  let skewNs = 0n;
  const refreshes = link.observations.map((observation, index) => {
    const label = `display-link observation ${index + 1}`;
    const callback = machNanoseconds(observation.callbackTime, observation.machTimebaseNumerator, observation.machTimebaseDenominator,
      `${label} callbackTime`);
    if (callback < before || callback > after) {
      throw new Error(`${label} has its callback at ${callback} ns, outside the clock reads ${before} to ${after} ns of the recording`);
    }
    for (const name of ["timestamp", "duration", "callbackMediaTime"]) {
      if (!Number.isFinite(observation[name]) || observation[name] <= 0) throw new Error(`${label} has ${name} ${observation[name]}`);
    }
    const periodNs = BigInt(Math.round(observation.duration * 1e9));
    const media = BigInt(Math.round(observation.callbackMediaTime * 1e9));
    const skew = media > callback ? media - callback : callback - media;
    if (skew >= periodNs) {
      throw new Error(`${label} has its callback at ${media} ns on the media clock and ${callback} ns on the Mach clock, ` +
        `${skew} ns apart, not within its display period of ${periodNs} ns`);
    }
    if (skew > skewNs) skewNs = skew;
    return { ns: BigInt(Math.round(observation.timestamp * 1e9)), periodNs };
  });
  return { refreshes, skewNs };
}

/**
 * The judgement of an idle span from `from` to `to` (nanoseconds on the host event clock): the refreshes that the display delivered
 * in the span and the records written in it, other than the records that an exclusion names. events are the events of the event logs
 * (readEvents of event-log.mjs), each with its mono_ns; exclusions are `{name, matches(event)}`, each a record that the check itself
 * causes. Returns `{refreshes, work, excluded, records}`: the number of refreshes, the records of work counted by `<layer> <event>`
 * (with the callback of a step), the records that each exclusion took, and each record of work in order with its nanoseconds after
 * `from` and its fields, so a failure names the work that it counts. An event without a canonical mono_ns is an error that names it.
 */
export function idleSpan({ refreshes, events, from, to, exclusions = [] }) {
  if (from >= to) throw new Error(`the idle span from ${from} ns to ${to} ns is empty`);
  const delivered = refreshes.filter(({ ns }) => ns > from && ns <= to).length;
  const work = {};
  const records = [];
  const excluded = Object.fromEntries(exclusions.map(({ name }) => [name, 0]));
  for (const event of events) {
    if (!Number.isSafeInteger(event.mono_ns) || event.mono_ns <= 0) {
      throw new Error(`the ${event.event} record at seq ${event.seq} has mono_ns ${JSON.stringify(event.mono_ns)}`);
    }
    const at = BigInt(event.mono_ns);
    if (at <= from || at > to) continue;
    const exclusion = exclusions.find(({ matches }) => matches(event));
    if (exclusion !== undefined) {
      excluded[exclusion.name] += 1;
      continue;
    }
    const callback = event.event === "host.frame.step" ? ` ${event.fields?.callback}` : "";
    const key = `${event.layer} ${event.event}${callback}`;
    work[key] = (work[key] ?? 0) + 1;
    records.push({ afterNs: Number(at - from), record: key, fields: event.fields ?? {} });
  }
  return { refreshes: delivered, work, excluded, records };
}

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
/**
 * HIToolbox watches each event that the window server delivers to the application: when the main thread has not taken it within its
 * timeout, the block of DetectUnresponsiveMainThread runs in a turn of the main thread and calls CGSConnectionSetSpinning, so the
 * window server shows the spinning cursor. A press of a person that a global event monitor receives before the span arms that watch,
 * and its turn in the span is no work of the application; the watch names it among the timers due at the wake of the turn
 * (`native.main.due`).
 */
const SPINNING_WATCH = "DetectUnresponsiveMainThread";

/**
 * The records of `events` that make the span from `from` to the clock answer `after` (nanoseconds on the host event clock) one with
 * turns of other processes, the system or the input of a person: a record of OUTSIDE from the start of the span minus its delay to
 * `after`, a delivery of a PERSON source after the start of the span, and a turn in the span that the spinning watch of HIToolbox
 * woke. A span with one is measured again.
 */
export function outsideEvents({ events, from, after }) {
  return events.filter((event) => {
    if (!Number.isSafeInteger(event.mono_ns) || event.mono_ns <= 0) {
      throw new Error(`the ${event.event} record at seq ${event.seq} has mono_ns ${JSON.stringify(event.mono_ns)}`);
    }
    const at = BigInt(event.mono_ns);
    if (OUTSIDE.some(({ event: name, delayNs }) => event.event === name && at + delayNs > from && at <= after)) return true;
    if (event.event === "native.observe.delivered" && PERSON.includes(event.fields?.source) && at > from) return true;
    if (event.event !== "native.main.due" || !event.fields?.timers?.some((timer) => timer.includes(SPINNING_WATCH))) return false;
    const entry = clockNanoseconds(event.fields.entry_ns, "native.main.due entry_ns");
    return entry > from && entry <= after;
  });
}
