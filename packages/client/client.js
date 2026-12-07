// Local endpoint client: reads endpoint.json, connects, and handles JSON-RPC requests and notifications. connect opens the socket
// of the endpoint itself; connectThroughSok sends every message through one `sok session` process (docs/spec/cli.md#session).
import { spawn } from "node:child_process";
import { readFile } from "node:fs/promises";
import { connect as connectSocket } from "node:net";
import { join } from "node:path";
import { isDeepStrictEqual } from "node:util";
import { encodeFrame, FrameReader } from "./frame.js";
import { transport as platformTransport } from "./platform/platform.js";

/** Turns an endpoint error response into an Error that has a code. */
export class EndpointError extends Error {
  constructor({ code, message, data }) {
    super(message);
    this.name = "EndpointError";
    this.code = code;
    if (data !== undefined) this.data = data;
  }
}

// Checks whether a process with the pid exists. EPERM means that a process of another user exists.
function running(pid) {
  try {
    process.kill(pid, 0);
    return true;
  } catch (error) {
    return error.code === "EPERM";
  }
}

/** Reads and validates <configDir>/endpoint.json. */
export async function readEndpoint(configDir) {
  const file = join(configDir, "endpoint.json");
  let text;
  try {
    text = await readFile(file, "utf8");
  } catch (error) {
    if (error.code === "ENOENT") throw new Error(`${file} does not exist; the application is not running`);
    throw error;
  }
  let endpoint;
  try {
    endpoint = JSON.parse(text);
  } catch (error) {
    throw new Error(`${file} is not valid JSON: ${error.message}`);
  }
  if (!endpoint || typeof endpoint.address !== "string" || !Number.isInteger(endpoint.pid)) {
    throw new Error(`${file} has no address or pid`);
  }
  if (endpoint.transport !== platformTransport) {
    throw new Error(`${file} has transport ${endpoint.transport}; this platform uses ${platformTransport}`);
  }
  if (!running(endpoint.pid)) {
    throw new Error(`${file} names process ${endpoint.pid}, which is not running`);
  }
  return endpoint;
}

/** Connects to the endpoint of the configuration directory and returns the client. */
export async function connect({ configDir }) {
  if (!configDir) throw new Error("configDir is required");
  const endpoint = await readEndpoint(configDir);
  const socket = await new Promise((resolve, reject) => {
    // The path of net.connect accepts both a Unix socket path and a named pipe name.
    const s = connectSocket({ path: endpoint.address });
    s.once("connect", () => {
      s.off("error", reject);
      resolve(s);
    });
    s.once("error", (error) => reject(new Error(`cannot connect to ${endpoint.address}: ${error.message}`)));
  });
  return new Client(socketChannel(socket), endpoint);
}

/**
 * Connects to the endpoint of the configuration directory through the command line `sok` at the path sok: one `sok session`
 * process holds the connection, and the client writes each request as one line of its standard input and reads each answer and
 * notification as one line of its standard output (docs/spec/cli.md#session). The client has the methods of a client of connect;
 * `stopped` resolves when the process of sok has ended.
 */
export async function connectThroughSok({ configDir, sok }) {
  if (!configDir) throw new Error("configDir is required");
  const endpoint = await readEndpoint(configDir);
  if (!sok) throw new Error("sok is required");
  const child = spawn(sok, ["session", "--config-dir", configDir], { stdio: ["pipe", "pipe", "pipe"] });
  await new Promise((resolve, reject) => {
    child.once("spawn", resolve);
    child.once("error", (error) => reject(new Error(`cannot start ${sok}: ${error.message}`)));
  });
  const channel = sokChannel(child);
  // The first line of the session tells that its connection is open, and names the process that it reached.
  const connected = await channel.connected;
  if (connected.pid !== endpoint.pid) {
    channel.destroy();
    await channel.stopped;
    throw new Error(`sok session connected to process ${connected.pid}, not to process ${endpoint.pid} of ${join(configDir, "endpoint.json")}`);
  }
  return new Client(channel, endpoint);
}

// The channel of a client on the socket of the endpoint: one frame per message.
function socketChannel(socket) {
  const reader = new FrameReader();
  return {
    stopped: null,
    send: (message) => socket.write(encodeFrame(message)),
    // The end writes the frames that the client wrote before the close, then destroys the socket. A destroy alone discards the
    // writes that are still queued, which on Windows are the writes to a named pipe that libuv has not completed.
    destroy: () => socket.end(() => socket.destroy()),
    start(receive, fail) {
      socket.on("data", (chunk) => {
        try {
          for (const message of reader.push(chunk)) receive(message);
        } catch (error) {
          fail(new Error(`invalid frame from endpoint: ${error.message}`));
        }
      });
      socket.on("error", (error) => fail(new Error(`endpoint connection failed: ${error.message}`)));
      socket.on("close", () => fail(new Error("endpoint connection closed")));
    },
  };
}

// The channel of a client through a `sok session` process: one line per message. The first line is the notification
// session.connected, which resolves `connected`; a line that arrives before the client starts the channel waits for it. The end of
// its standard input closes the connection, and the end of the process is the end of the connection, with the error that sok
// wrote to its standard error.
function sokChannel(child) {
  let stderr = "";
  let pending = "";
  let receive = null;
  let fail = null;
  const waiting = [];
  let ended = null;
  let connect;
  const connected = new Promise((resolve, reject) => (connect = { resolve, reject }));
  const stopped = new Promise((resolve) => child.once("close", () => resolve()));
  const deliver = (message) => {
    if (connect !== null) {
      const first = connect;
      connect = null;
      if (message?.method === "session.connected" && Number.isInteger(message.params?.pid)) first.resolve(message.params);
      else first.reject(new Error(`sok session wrote ${JSON.stringify(message)} before session.connected`));
      return;
    }
    if (receive) receive(message);
    else waiting.push(message);
  };
  const end = (error) => {
    if (connect !== null) {
      connect.reject(error);
      connect = null;
    }
    if (fail) fail(error);
    // default: before start, the first end is kept for the client and a later end of the same process adds nothing.
    else ended ??= error;
  };
  child.stdout.setEncoding("utf8");
  child.stdout.on("data", (chunk) => {
    pending += chunk;
    for (let at = pending.indexOf("\n"); at >= 0; at = pending.indexOf("\n")) {
      const line = pending.slice(0, at);
      pending = pending.slice(at + 1);
      if (line === "") continue;
      let message;
      try {
        message = JSON.parse(line);
      } catch (error) {
        end(new Error(`invalid line from sok session: ${error.message}`));
        return;
      }
      deliver(message);
    }
  });
  child.stderr.setEncoding("utf8");
  child.stderr.on("data", (chunk) => (stderr += chunk));
  // A write after the end of the process fails with EPIPE; the end of the process reports the reason.
  child.stdin.on("error", () => {});
  child.on("error", (error) => end(new Error(`sok session failed: ${error.message}`)));
  child.once("close", (code, signal) => {
    const reason = stderr.trim().split("\n")[0]?.replace(/^sok: /, "");
    if (code === 0) end(new Error("endpoint connection closed"));
    // default: a sok that wrote no reason ends with its signal, or with its status when no signal ended it.
    else end(new Error(reason || `sok session ended with ${signal ?? `status ${code}`}`));
  });
  return {
    connected,
    stopped,
    send: (message) => child.stdin.write(`${JSON.stringify(message)}\n`),
    destroy: () => child.stdin.end(),
    start(onMessage, onFail) {
      receive = onMessage;
      fail = onFail;
      for (const message of waiting.splice(0)) onMessage(message);
      if (ended) onFail(ended);
    },
  };
}

class Client {
  #channel;
  #nextId = 1;
  #pending = new Map();
  #listeners = new Map();
  // The number of status.watch uses per window, name and surface. The host records one watch per connection, so the last use calls unwatch when it ends.
  #watches = new Map();
  #subscriptions = new Map();
  #closed = null;
  #ended;
  #end;

  constructor(channel, endpoint) {
    this.endpoint = endpoint;
    this.#ended = new Promise((resolve) => (this.#end = resolve));
    this.#channel = channel;
    channel.start((message) => this.#receive(message), (error) => this.#fail(error));
  }

  /** Sends a request and returns the result. An error response rejects with an EndpointError. */
  request(method, params) {
    if (this.#closed) return Promise.reject(this.#closed);
    const id = this.#nextId++;
    const message = { jsonrpc: "2.0", id, method };
    if (params !== undefined) message.params = params;
    return new Promise((resolve, reject) => {
      this.#pending.set(id, { resolve, reject });
      this.#channel.send(message);
    });
  }

  /** Registers a notification listener and returns the function that removes it. */
  on(method, fn) {
    let set = this.#listeners.get(method);
    if (!set) this.#listeners.set(method, (set = new Set()));
    set.add(fn);
    return () => set.delete(fn);
  }

  /**
   * Watches a value with status.watch and resolves with the first value that satisfies the predicate.
   * It also checks the current value. The predicate returns true or false; any other answer rejects the watch with an error that names
   * the status and the type of the answer. The watch has no time limit: the satisfying value, a failed answer of status.watch or
   * status.get, an error of the predicate or the close of the connection ends it, in the turn of that event, and status.unwatch
   * follows, so the caller does not wait for the answer of the unwatch (status.watch in docs/spec/exposure.md).
   * surface names the surface that a surface page registered under that name.
   */
  watch(window, name, predicate, options = {}) {
    if (Object.hasOwn(options, "timeout")) {
      return Promise.reject(new TypeError("watch takes no timeout: a watch ends by its value, a failed answer, an error of its predicate or the close of the connection"));
    }
    const { surface } = options;
    // default: surface is an optional option; without it the page status is watched, so the surface part of the key is null.
    const key = JSON.stringify([window, name, surface ?? null]);
    const target = surface === undefined ? { window, name } : { window, name, surface };
    return new Promise((resolve, reject) => {
      let done = false;
      const finish = (error, value) => {
        if (done) return;
        done = true;
        off();
        offEnded();
        offClose();
        if (error) reject(error);
        else resolve(value);
        this.#release(key, target, entry);
      };
      const check = (value) => {
        let ok;
        try {
          ok = predicate(value);
        } catch (error) {
          finish(error);
          return;
        }
        // The predicate answers whether the value satisfies it; watch resolves with the value, so an answer that is a part of the value
        // or another truthy value is a mistake of the caller.
        if (typeof ok !== "boolean") {
          finish(new Error(`the predicate of ${name} returned ${ok === null ? "null" : typeof ok}, not a boolean`));
          return;
        }
        if (ok) finish(null, value);
      };
      // Registers before the status.watch is sent: the host sends the current value right after the reply of the first watch
      // (status.watch in docs/spec/exposure.md), and a notification read in the same turn as the reply comes before the turn
      // that status.get waits for.
      const off = this.on("status.changed", (params) => {
        if (params?.window === window && params?.name === name && params?.surface === surface) check(params.value);
      });
      // The host ends the watch when its producer ends and removes it without an unwatch (docs/spec/exposure.md); #receive
      // removed the entry of the key already, so finish releases nothing.
      const offEnded = this.on("status.ended", (params) => {
        if (params?.window !== window || params?.name !== name || params?.surface !== surface) return;
        const error = new Error(`status ${name} ended: ${params.reason}`);
        error.code = "ENDED";
        finish(error);
      });
      const offClose = this.#onClose((error) => finish(error));
      const entry = this.#acquire(key, target);
      entry.ready
        .then(() => (done ? undefined : this.request("status.get", target)))
        .then((value) => {
          if (!done) check(value);
        })
        .catch((error) => finish(error));
    });
  }

  /** Closes the connection. Pending requests are rejected. */
  close() {
    this.#fail(new Error("endpoint connection closed"));
  }

  get closed() {
    return this.#closed !== null;
  }

  /** A promise that resolves with the Error of the closing cause when the connection ends. */
  get ended() {
    return this.#ended;
  }

  /**
   * A promise that resolves when the connection has ended at its source: for a client of connectThroughSok, when the process of
   * sok has ended after it closed the connection; for a client of connect, when the connection ended.
   */
  get stopped() {
    // default: a socket channel has no process, so its connection has stopped when it ended.
    return this.#channel.stopped ?? this.#ended.then(() => {});
  }

  #closeListeners = new Set();

  #onClose(fn) {
    if (this.#closed) {
      queueMicrotask(() => fn(this.#closed));
      return () => {};
    }
    this.#closeListeners.add(fn);
    return () => this.#closeListeners.delete(fn);
  }

  /**
   * Chains the subscription requests of one target in the order they were sent. The unsubscription and the next subscription
   * must be sent and applied in this order (docs/spec/endpoint.md).
   */
  #subscribe(key, send) {
    // default: without an earlier subscription request of the same key, there is nothing to wait for.
    const previous = this.#subscriptions.get(key) ?? Promise.resolve();
    const sent = previous.then(send);
    const settled = sent.then(() => {}, () => {});
    this.#subscriptions.set(key, settled);
    settled.then(() => {
      if (this.#subscriptions.get(key) === settled) this.#subscriptions.delete(key);
    });
    return sent;
  }

  #acquire(key, target) {
    const entry = this.#watches.get(key);
    if (entry) {
      entry.count += 1;
      return entry;
    }
    const created = { count: 1, ready: this.#subscribe(key, () => this.request("status.watch", target)) };
    this.#watches.set(key, created);
    created.ready.catch(() => {
      if (this.#watches.get(key) === created) this.#watches.delete(key);
    });
    return created;
  }

  /**
   * Ends one use of entry. The last use sends status.unwatch after the answer of the subscription, in the order of the subscription
   * requests of the target. A use ends only after the answer of its subscription has arrived, because the host writes no
   * notification of the target before that answer, so a failed subscription, whose failure removed its entry, is not
   * unsubscribed. An entry that is no longer the watch of its key ended at the host already: its failure removed it, or
   * status.ended did, and a later watch of the key holds a new entry that this use does not
   * count in. The host ends the subscription of the connection before it asks the page, so a refusal of the unwatch, with any
   * code, ends the watch as well (status.watch in docs/spec/exposure.md): it ends nothing else, the connection stays open, and
   * the caller of the watch has its result already.
   */
  #release(key, target, entry) {
    if (this.#watches.get(key) !== entry) return;
    entry.count -= 1;
    if (entry.count > 0) return;
    this.#watches.delete(key);
    if (this.#closed) return;
    const released = this.#subscribe(key, () => this.request("status.unwatch", target));
    released.then(undefined, (error) => {
      // A refusal of the host, with any code, ended the watch on the host, and the connection stays open.
      if (error instanceof EndpointError) return;
      // An unwatch that the close of the connection ended has nothing left to end: the close ended every watch.
      if (this.#closed) return;
      this.#fail(new Error(`status.unwatch failed: ${error.message}`));
    });
  }

  #receive(message) {
    if (message?.id !== undefined && message.id !== null && !("method" in message)) {
      const entry = this.#pending.get(message.id);
      if (!entry) return;
      this.#pending.delete(message.id);
      if (message.error) entry.reject(new EndpointError(message.error));
      else entry.resolve(message.result);
      return;
    }
    if (typeof message?.method === "string") {
      if (message.method === "status.ended") {
        // status.ended carries {window, name, surface?, reason} (docs/spec/exposure.md#methods), so a notification without
        // params is an invalid frame.
        const { window, name, surface } = message.params;
        // default: a watch of the page status has no surface, and the surface part of its key is null.
        this.#watches.delete(JSON.stringify([window, name, surface ?? null]));
      }
      // default: a notification without a registered listener has nowhere to be delivered.
      for (const fn of [...(this.#listeners.get(message.method) ?? [])]) fn(message.params);
    }
  }

  #fail(error) {
    if (this.#closed) return;
    this.#closed = error;
    this.#channel.destroy();
    for (const { reject } of this.#pending.values()) reject(error);
    this.#pending.clear();
    for (const fn of [...this.#closeListeners]) fn(error);
    this.#closeListeners.clear();
    this.#end(error);
  }
}

/** Compares whether two JSON values are equal. Used to write the predicate of watch. */
export function equals(a, b) {
  return isDeepStrictEqual(a, b);
}
