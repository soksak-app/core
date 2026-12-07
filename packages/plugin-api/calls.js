// The call layer of a plugin process boundary (docs/spec/plugin-processes.md, rule 3). It runs over the send function and
// the onMessage subscription of a transport, so the same code serves a view and a sidecar.
//
// Messages of the call envelope: a request is {id, command, params}, and it carries the member cids when its cause has correlation
// identifiers (causeCids); a reply is {id, result} or {id, error: {code, message}}; a cancel is {id, cancel: true}. The transport
// delivers each message to the subscription. send throws when the message cannot be sent.
//
// A call has no time limit: its reply, its cancel or the end of its peer ends it, and the layer starts no timer
// (docs/spec/plugin-processes.md, rule 3). A live peer that does not reply leaves its call open, and openCalls reports it.
//
// report(event) receives each count and each change of the open calls:
//   {kind: "peer-lost", plugin, command, reason}     a call ended by its peer; reason is one of PEER_LOST_REASONS
//   {kind: "late-reply", plugin, command, delay}     a reply to a call that its cancel ended; delay is in milliseconds
//   {kind: "open-calls", plugin, count, oldestStartedAt}  after each change of the open calls
// The reports are the only output: the caller decides which of them are counted and which are written as events.

/**
 * The number of ended calls whose replies are still recognized as late replies. An older ended call is forgotten, and a reply to
 * it is refused as a reply to no request. The bound keeps memory fixed for a peer that never replies.
 */
export const ENDED_CALLS_KEPT = 256;
/** The reasons that end a call when its peer is lost. */
export const PEER_LOST_REASONS = ["process-ended", "surface-closed", "sidecar-ended"];

// A correlation identifier that a log line can hold (docs/spec/logging.md#correlation-identifier): non-empty, without a quote, a backslash or a control character.
const CID = /^[^"\\\u0000-\u001f\u007f]+$/;

/**
 * Returns the correlation identifiers that a request carries for its cause: undefined for none (an omitted or an empty list), or the
 * list. Throws a TypeError when the value is not a list of identifiers a line can hold.
 */
export function causeCids(cids) {
  if (cids === undefined) return undefined;
  if (!Array.isArray(cids) || !cids.every((cid) => typeof cid === "string" && CID.test(cid))) {
    throw new TypeError("command cids must be an array of non-empty strings without a quote, a backslash or a control character");
  }
  return cids.length === 0 ? undefined : cids;
}

/**
 * Whether value is the caller of a command request (docs/spec/exposure.md#the-caller-of-a-command): {kind: "surface", surface} with a
 * non-empty surface, {kind: "core"} or {kind: "outside"}, with no other member.
 */
export function isCommandCaller(value) {
  if (value === null || typeof value !== "object" || Array.isArray(value)) return false;
  const keys = Object.keys(value);
  if (value.kind === "surface") return keys.length === 2 && typeof value.surface === "string" && value.surface !== "";
  return (value.kind === "core" || value.kind === "outside") && keys.length === 1;
}

/** Returns the caller of a command request, or throws a TypeError when value is not one (isCommandCaller). */
export function commandCaller(value) {
  if (!isCommandCaller(value)) {
    throw new TypeError('a command caller must be {kind: "surface", surface} with a non-empty surface, {kind: "core"} or {kind: "outside"}');
  }
  return value;
}

function callError(message, fields) {
  return Object.assign(new Error(message), fields);
}

/**
 * Creates the call layer of one peer.
 *
 *     plugin      the plugin id that every report names
 *     send        send(message): sends one message to the peer synchronously; throws when it cannot
 *     onMessage   onMessage(listener): delivers each message from the peer to listener; returns the unsubscribe function
 *     report      report(event): receives the counts and the changes of the open calls
 *     now         now(): the wall clock in milliseconds that marks the start of a call and the arrival of a late reply
 *
 * Returns {request, peerLost, openCalls, close}.
 */
export function createCalls({ plugin, send, onMessage, report, now = () => Date.now() }) {
  if (typeof plugin !== "string" || plugin === "") throw new TypeError("createCalls requires the plugin id");
  if (typeof send !== "function" || typeof onMessage !== "function" || typeof report !== "function") {
    throw new TypeError("createCalls requires the send, onMessage and report functions");
  }
  // Open calls by id, in the order of their start. Map keeps insertion order, so the first entry is the oldest call.
  const open = new Map();
  // Ended calls by id, for the late replies, bounded by ENDED_CALLS_KEPT.
  const ended = new Map();
  let lastId = 0;

  const changed = () => {
    const { count, oldestStartedAt } = openCalls();
    report({ kind: "open-calls", plugin, count, oldestStartedAt });
  };

  /** Removes a call from the open calls and its abort listener. The caller settles the promise. */
  function end(id) {
    const call = open.get(id);
    open.delete(id);
    call.detach();
    ended.set(id, { command: call.command, sent: call.sent });
    if (ended.size > ENDED_CALLS_KEPT) ended.delete(ended.keys().next().value);
    return call;
  }

  function cancel(id) {
    const call = end(id);
    changed();
    try {
      send({ id, cancel: true });
      call.reject(callError("cancelled", { reason: "cancelled" }));
    } catch (error) {
      call.reject(callError(`cancelled; the cancel message was not sent: ${error.message}`, { reason: "cancelled", cause: error }));
    }
  }

  function receive(message) {
    if (!message || typeof message !== "object" || !Number.isInteger(message.id)) {
      throw new TypeError("call message is not a reply with an integer id");
    }
    if (!("result" in message) && !("error" in message)) {
      throw new TypeError(`call reply ${message.id} has neither a result nor an error`);
    }
    if (!open.has(message.id)) {
      const late = ended.get(message.id);
      if (!late) throw new Error(`call reply ${message.id} has no matching request`);
      report({ kind: "late-reply", plugin, command: late.command, delay: now() - late.sent });
      return;
    }
    if ("error" in message && typeof message.error?.message !== "string") {
      throw new Error(`call reply ${message.id} has an error without a message`);
    }
    const call = end(message.id);
    changed();
    if ("error" in message) {
      call.reject(callError(message.error.message, { code: message.error.code }));
    } else {
      call.resolve(message.result);
    }
  }

  const stopReceiving = onMessage(receive);

  /**
   * Sends a command and returns a promise of its reply.
   *
   *     signal    an AbortSignal. When it aborts, the cancel message is sent and the promise rejects with reason cancelled.
   *     cids      the correlation identifiers of the cause of the request (causeCids); the envelope carries them when there are some.
   *     caller    the caller of a command request of a view (commandCaller); the envelope carries it when it is given.
   */
  function request(command, params, options = {}) {
    if (typeof command !== "string" || command === "") throw new TypeError("request requires a command name");
    if (Object.hasOwn(options, "timeout")) throw new TypeError("timeout is not an option of a call: a call ends by its reply, its cancel or the end of its peer");
    const { signal, cids, caller } = options;
    if (signal?.aborted) return Promise.reject(callError("cancelled", { reason: "cancelled" }));
    const id = ++lastId;
    const sent = now();
    return new Promise((resolve, reject) => {
      const call = { command, resolve, reject, sent, started: sent, detach: () => {} };
      open.set(id, call);
      if (signal) {
        const onAbort = () => cancel(id);
        signal.addEventListener("abort", onAbort, { once: true });
        call.detach = () => signal.removeEventListener("abort", onAbort);
      }
      try {
        send({ id, command, params, ...(caller === undefined ? {} : { caller }), ...(cids === undefined ? {} : { cids }) });
      } catch (error) {
        end(id);
        changed();
        reject(error);
        return;
      }
      changed();
    });
  }

  /** Ends every open call because its peer is gone. The reason is one of PEER_LOST_REASONS. */
  function peerLost(reason) {
    if (!PEER_LOST_REASONS.includes(reason)) {
      throw new RangeError(`peer lost reason must be one of ${PEER_LOST_REASONS.join(", ")}, got ${reason}`);
    }
    const calls = [...open.keys()].map((id) => end(id));
    for (const call of calls) {
      report({ kind: "peer-lost", plugin, command: call.command, reason });
      call.reject(callError(`command ${call.command} ended: ${reason}`, { reason }));
    }
    changed();
  }

  /** The open calls: the count and the start time of the oldest one, or null when there is none. */
  function openCalls() {
    const oldest = open.values().next().value;
    return { count: open.size, oldestStartedAt: oldest ? oldest.started : null };
  }

  /** Stops receiving messages from the peer. The caller ends the open calls with peerLost first. */
  function close() {
    stopReceiving();
  }

  return { request, peerLost, openCalls, close };
}
