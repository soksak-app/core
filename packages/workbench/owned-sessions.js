// The owned sessions of the main page (docs/spec/plugins.md#owned-sessions, docs/spec/persistent-services.md#owned-session-messages).
// A surface of any plugin opens a session of a plugin with the member sessions, which the persistent sidecar of that plugin holds. The page keeps one
// entry per open session: its plugin, its owner surface, the tab that shows it, and its sidecar. The entries are the status
// core.sessions; the sidecar holds the sessions themselves.
import { plugin, hasPlugin, plugins } from "./registry.js";
import { sendViewSidecar, sidecarSessions, windowSidecar, report } from "./host.js";
import { sourceOrigin } from "./source-origins.js";
import { emitEvent } from "./page-log.js";
import { onTabsClosed } from "./closed-tabs.js";
import { hideError, showError } from "./shown-errors.js";
import { all as allProjects, waitForInitialProjectContext } from "./projects.js";
import { isServiceSurface } from "./exposure.js";
import { serviceSurfaceId, serviceSurfacePlugin } from "./services.js";
import { nameOfWindow } from "./window-name.js";

/**
 * Sends body to the sidecar for the owner surface: through the view that the host mounted on the surface, with its source generation,
 * and through the window for a surface without a mounted view, whose send the host refuses for a mounted surface
 * (docs/spec/persistent-services.md#owned-session-messages).
 */
function ownerSend(sidecar, owner, body) {
  // The page reads the reply of every owned session request, so each request waits for it with a correlation identifier of its own.
  const cids = [crypto.randomUUID()];
  const generation = sourceOrigin(undefined, owner);
  if (generation !== undefined) return sendViewSidecar({ source: owner, generation, sidecar, surface: owner, body, cids, answer: true });
  const port = windowSidecar(sidecar);
  if (!port) return Promise.reject(new Error(`owned session sidecar unavailable: ${sidecar}`));
  return port.ask(owner, body, cids);
}

/** The open sessions of this page, keyed by session identifier, in the order that they opened. */
const sessions = new Map();

/** The listener of each owner surface that has an open session: its stop function, once the host answered, and whether it was dropped. */
const listens = new Map();

const SIZE_REFUSAL = "size width, height and scale must be positive numbers";
const isPositive = (value) => typeof value === "number" && Number.isFinite(value) && value > 0;

/** Whether a size is {width, height, scale} with positive numbers, the points of the card and the backing scale (docs/spec/plugins.md#owned-sessions). */
const isSize = (size) => size !== null && typeof size === "object" && isPositive(size.width) && isPositive(size.height) && isPositive(size.scale);

/** The members of a size, as the request body states them; no other member is sent to the sidecar. */
const sizeBody = ({ width, height, scale }) => ({ width, height, scale });

const sameSize = (a, b) => Boolean(a && b) && a.width === b.width && a.height === b.height && a.scale === b.scale;

function requireSession(session) {
  const entry = sessions.get(session);
  if (!entry) throw new Error(`session ${session} is not open`);
  return entry;
}

/** The failure that a sidecar reply states, or null: a refusal that states its rule and reason, as the input guard of the sidecar does,
 * keeps them in the text, so the person reads why the request was refused. */
export function ownedReplyFailure(where, reply) {
  if (reply?.error === undefined) return null;
  const parts = [reply.error, reply.rule, reply.reason].filter((part) => part !== undefined && part !== "");
  return new Error(`${where}: ${parts.join(": ")}`);
}

/** The reply of a sidecar request that names the session: a failed reply states its error, and any other reply must name the session. */
function sessionReply(where, reply, session) {
  const failure = ownedReplyFailure(where, reply);
  if (failure) throw failure;
  if (reply?.session !== session) throw new Error(`${where}: the sidecar reply names no session ${session}`);
  return reply;
}

const PROGRAM_STATES = ["idle", "working", "blocked"];

/**
 * Checks the env of core.session.open before any request: each item is {name, value} with a name that is a non-empty text without = or NUL,
 * a value that is a string without NUL, and a name that no earlier item gives. A refusal names the variable and never its value
 * (docs/spec/plugins.md#owned-sessions).
 */
function checkEnv(env) {
  const names = new Set();
  env.forEach((item, index) => {
    const name = item?.name;
    if (item === null || typeof item !== "object" || Array.isArray(item) || typeof name !== "string" || name === "" || /[=\0]/.test(name)) {
      throw new Error(`core.session.open env[${index}] name must be a non-empty text without = or NUL`);
    }
    const unknown = Object.keys(item).filter((key) => key !== "name" && key !== "value").sort();
    if (unknown.length > 0) throw new Error(`core.session.open env[${index}] has unknown member ${unknown[0]}`);
    if (typeof item.value !== "string") throw new Error(`core.session.open env ${name} value must be a string`);
    if (item.value.includes("\0")) throw new Error(`core.session.open env ${name} value must not contain NUL`);
    if (names.has(name)) throw new Error(`core.session.open env ${name} is given twice`);
    names.add(name);
  });
}

const INPUT_REFUSAL = "core.session.open input must be {steer, sendNow?} with non-empty texts";

/** The input of a session whose open declares none: send types Enter after the paste, and the session declares no sendNow. */
const defaultInput = () => ({ steer: "\r" });

/**
 * Checks the input of core.session.open before any request: {steer, sendNow?}, each a non-empty text of the input bytes that send and
 * sendnow type after the paste, and no other member (docs/spec/plugins.md#owned-sessions). Returns the input as the open message sends it.
 */
function checkInput(input) {
  const text = (value) => typeof value === "string" && value !== "";
  if (input === null || typeof input !== "object" || Array.isArray(input)) throw new Error(INPUT_REFUSAL);
  if (Object.keys(input).some((key) => key !== "steer" && key !== "sendNow")) throw new Error(INPUT_REFUSAL);
  if (!text(input.steer) || ("sendNow" in input && !text(input.sendNow))) throw new Error(INPUT_REFUSAL);
  return "sendNow" in input ? { steer: input.steer, sendNow: input.sendNow } : { steer: input.steer };
}

/** The status core.sessions: each open session with its plugin, owner surface, showing tab (or null), program state (or null), params and input. */
export const ownedSessionsState = () => [...sessions.values()].map(({ session, plugin: id, owner, shownBy, program, params, input }) =>
  ({ session, plugin: id, owner, shownBy, program, params, input: { ...input } }));

/**
 * core.session.open: the caller surface opens a session of the named plugin with the size and the params. The page names the session with a
 * creation identifier, so the sidecar returns the same session for a repeated request. Resolves with {session}.
 */
export async function openOwnedSession({ plugin: id, params, size, env, deferred, input }, surface) {
  if (env !== undefined) checkEnv(env);
  const declared = input === undefined ? null : checkInput(input);
  if (!hasPlugin(id)) throw new Error(`plugin ${id} is not loaded`);
  const sidecar = plugin(id).sessions;
  if (!sidecar) throw new Error(`plugin ${id} declares no sessions`);
  if (surface === undefined) throw new Error("core.session.open requires the surface of its caller");
  if (!isSize(size)) throw new Error(SIZE_REFUSAL);
  const creation = crypto.randomUUID();
  // default: an open without params sends null, the value of an absent parameter set. env, deferred and input are sent only when the request gives them.
  const body = { operation: "open", session: { creation }, plugin: id, size: sizeBody(size), params: params ?? null };
  if (env !== undefined) body.env = env;
  if (deferred === true) body.deferred = true;
  if (declared !== null) body.input = declared;
  const reply = await ownerSend(sidecar, surface, body);
  const failure = ownedReplyFailure("core.session.open", reply);
  if (failure) throw failure;
  if (typeof reply?.session !== "string" || reply.session === "" || reply.creation !== creation) {
    throw new Error(`core.session.open: the sidecar reply names no session of creation ${creation}`);
  }
  // default: an open without params records null, the value that the sidecar received.
  sessions.set(reply.session, { session: reply.session, plugin: id, owner: surface, shownBy: null, program: null, params: params ?? null,
    input: declared === null ? defaultInput() : declared, sidecar, size: sizeBody(size), pending: null, deferred: deferred === true, started: deferred !== true, ...screenState() });
  listenOwner(surface, windowSidecar(sidecar));
  emitEvent("info", "workbench.session.open", { session: reply.session, plugin: id, owner: surface, size: sizeBody(size) });
  return { session: reply.session };
}

/**
 * core.session.start: the owner starts the process of a session that it opened deferred, once. A failed start may be asked again.
 * Resolves with {session}.
 */
export async function startOwnedSession({ session }, surface) {
  const entry = requireSession(session);
  if (surface === undefined) throw new Error("core.session.start requires the surface of its caller");
  if (surface !== entry.owner) throw new Error(`surface ${surface} does not own session ${session}`);
  if (!entry.deferred) throw new Error("session is not deferred");
  if (entry.started) throw new Error("session already started");
  // The start is marked before its request, so a second start while this one waits is refused as already started.
  entry.started = true;
  try {
    sessionReply("core.session.start", await ownerSend(entry.sidecar, entry.owner, { operation: "start", session }), session);
  } catch (error) {
    entry.started = false;
    throw error;
  }
  return { session };
}

const SECRETS_REFUSAL = "core.session.secrets secrets must be a non-empty array of {name, plugin, key}";

/**
 * Checks the secrets of core.session.secrets before any request: a non-empty array of {name, plugin, key}, each name a variable name of
 * the session environment that no earlier item gives, and plugin and key non-empty texts. A refusal names the variable and never a value.
 */
function checkSecrets(secrets) {
  if (!Array.isArray(secrets) || secrets.length === 0) throw new Error(SECRETS_REFUSAL);
  const names = new Set();
  secrets.forEach((item, index) => {
    const name = item?.name;
    if (item === null || typeof item !== "object" || Array.isArray(item) || typeof name !== "string" || name === "" || /[=\0]/.test(name)) {
      throw new Error(`core.session.secrets secrets[${index}] name must be a non-empty text without = or NUL`);
    }
    const unknown = Object.keys(item).filter((key) => key !== "name" && key !== "plugin" && key !== "key" && key !== "account").sort();
    if (unknown.length > 0) throw new Error(`core.session.secrets secrets[${index}] has unknown member ${unknown[0]}`);
    const text = (value) => typeof value === "string" && value !== "";
    // An item names a secret setting by key or the key of an account of a custom provider by account (docs/spec/plugins.md#custom-providers).
    if (Object.hasOwn(item, "key") === Object.hasOwn(item, "account")) throw new Error(`core.session.secrets secrets[${index}] must name a key or an account`);
    if (Object.hasOwn(item, "account")) {
      if (!text(item.plugin) || !text(item.account)) throw new Error(`core.session.secrets secrets[${index}] plugin and account must be non-empty texts`);
    } else if (!text(item.plugin) || !text(item.key)) throw new Error(`core.session.secrets secrets[${index}] plugin and key must be non-empty texts`);
    if (names.has(name)) throw new Error(`core.session.secrets secret ${name} is given twice`);
    names.add(name);
  });
}

/** The entry of a session that may still take variables: open, opened deferred, and not started. */
function unstartedSession(session) {
  const entry = requireSession(session);
  if (!entry.deferred) throw new Error(`session ${session} is not deferred`);
  if (entry.started) throw new Error(`session ${session} has started`);
  return entry;
}

/**
 * core.session.secrets: the consumer of secret settings adds them to the environment of a deferred session that has not started, also of
 * a session that another surface owns (docs/spec/plugins.md#owned-sessions). The refusals come in the order of the form, the session and
 * each setting, before any keychain read; the core then reads each value itself with settings.stored, and a setting without a value sends
 * nothing. The variables go in one env message of the sidecar under the owner surface, and the reply is {}: no reply, event or error holds
 * a value. settings is the secret settings of the page (createSecretSettings of settings-secret.js).
 */
export async function addSessionSecrets({ session, secrets }, surface, settings, accountKeys) {
  checkSecrets(secrets);
  unstartedSession(session);
  // The key of an account is read by its own plugin only, as a secret setting is read by its consumer.
  for (const item of secrets) {
    if (Object.hasOwn(item, "account")) accountKeys.check(item, surface);
    else settings.consumes(item, surface);
  }
  const env = [];
  for (const { name, plugin: id, key, account } of secrets) {
    if (account !== undefined) {
      const value = await accountKeys.stored({ plugin: id, account });
      if (value === null) throw new Error(`account ${id}/${account} has no stored key for variable ${name}`);
      env.push({ name, value });
      continue;
    }
    const value = await settings.stored({ plugin: id, key });
    if (value === null) throw new Error(`secret ${id}.${key} has no stored value for variable ${name}`);
    env.push({ name, value });
  }
  // The reads wait for the keychain, so the session is judged again: a start or an end during the reads sends nothing.
  const entry = unstartedSession(session);
  sessionReply("core.session.secrets", await ownerSend(entry.sidecar, entry.owner, { operation: "env", session, env }), session);
  return {};
}

/**
 * core.session.resize: while no tab shows the session only its owner may resize it; a shown session takes the size of its tab from
 * any surface. The request goes to the sidecar under the owner surface.
 */
export async function resizeOwnedSession({ session, size }, surface) {
  const entry = requireSession(session);
  if (surface === undefined) throw new Error("core.session.resize requires the surface of its caller");
  if (entry.shownBy === null && surface !== entry.owner) throw new Error(`surface ${surface} does not own session ${session}`);
  if (!isSize(size)) throw new Error(SIZE_REFUSAL);
  await sendSize(entry, sizeBody(size));
  return { session, size: entry.size };
}

/**
 * Sends the size of a session to its sidecar under the owner surface, and records it as the size of the session when the sidecar
 * answers with the same size (docs/spec/persistent-services.md#owned-session-messages).
 */
async function sendSize(entry, size) {
  const { session } = entry;
  const reply = sessionReply("core.session.resize", await ownerSend(entry.sidecar, entry.owner, { operation: "resize", session, size }), session);
  if (!sameSize(reply.size, size)) throw new Error(`core.session.resize: the sidecar reply names another size for session ${session}`);
  if (sessions.get(session) === entry) entry.size = size;
}

/**
 * Sizes a session to the frame of its card. A session that already has the size, or a session with a resize of that size pending,
 * sends nothing; any other size sends one resize, and the pending size is cleared when the sidecar answers.
 */
function sizeToCard(entry, card) {
  const size = sizeBody(card);
  if (sameSize(entry.size, size) || sameSize(entry.pending, size)) return;
  entry.pending = size;
  sendSize(entry, size)
    // default: an error that is not an Error object is reported by its value.
    .catch((error) => report(`core.session.resize ${entry.session}: ${error?.message ?? error}`))
    .finally(() => {
      if (entry.pending === size) entry.pending = null;
    });
}

/**
 * The frame of the card of a tab changed: each session that the tab shows takes the new size of the card, in points and at the backing
 * scale of the window. The page calls it for a changed frame only; it does no work for a frame of the same size.
 */
export function cardFrameChanged(tab, card) {
  if (card === null) return;
  if (!isSize(card)) {
    report(`core.session.resize: ${SIZE_REFUSAL}`);
    return;
  }
  for (const entry of sessions.values()) if (entry.shownBy === tab) sizeToCard(entry, card);
}

/**
 * Runs after each redraw of the plane (onCardFrames of plane.js): each tab that shows a session gets the frame of its card from sizeOf,
 * which answers null for a hidden card. The redraw that changes no frame sends nothing.
 */
export function cardFramesRedrawn(sizeOf) {
  for (const tab of new Set([...sessions.values()].map(({ shownBy }) => shownBy))) {
    if (tab !== null) cardFrameChanged(tab, sizeOf(tab));
  }
}

/** Ends the session with the sidecar and removes its entry. The reason is the one that the event names (docs/spec/plugins.md#owned-sessions). */
async function endEntry(entry, reason) {
  const reply = await ownerSend(entry.sidecar, entry.owner, { operation: "end", session: entry.session });
  sessionReply(`core.session.end (${reason})`, reply, entry.session);
  if (reply.ended !== true) throw new Error(`core.session.end (${reason}): the sidecar did not end session ${entry.session}`);
  removeSession(entry);
  emitEvent("info", "workbench.session.end", { session: entry.session, reason });
}

/** core.session.end: only the owner ends its session. */
export async function endOwnedSession({ session }, surface) {
  const entry = requireSession(session);
  if (surface !== entry.owner) throw new Error(`surface ${surface} does not own session ${session}`);
  await endEntry(entry, "ended");
  return null;
}

/** The entry of a session whose owner is the caller; any other caller, and a missing caller, is refused before any sidecar request. */
function requireOwner(command, session, surface) {
  const entry = requireSession(session);
  if (surface === undefined) throw new Error(`${command} requires the surface of its caller`);
  if (surface !== entry.owner) throw new Error(`session ${session} is owned by ${entry.owner}`);
  return entry;
}

/** A request of an owner command: the sidecar reply must name the session, and a failed reply states its error. */
const ownerRequest = (entry, body, where) => ownerSend(entry.sidecar, entry.owner, body).then((reply) => sessionReply(where, reply, entry.session));

/** core.session.input: the owner types text into its session as given. */
export async function inputOwnedSession({ session, text }, surface) {
  const entry = requireOwner("core.session.input", session, surface);
  if (typeof text !== "string") throw new Error("core.session.input text must be a string");
  await ownerRequest(entry, { operation: "input", session, text }, "core.session.input");
  return {};
}

/**
 * Pastes text into the session of the owner and then types the input member of the session as a separate input, so the text holds no
 * line end. A session whose input declares no such member is refused before any request.
 */
async function pasteAndType(command, member, { session, text }, surface) {
  const entry = requireOwner(command, session, surface);
  if (typeof text !== "string") throw new Error(`${command} text must be a string`);
  if (!(member in entry.input)) throw new Error(`session ${session} declares no ${member} input`);
  if (/[\r\n]/.test(text)) throw new Error(`${command} text must not contain CR or LF`);
  await ownerRequest(entry, { operation: "paste", session, text }, command);
  await ownerRequest(entry, { operation: "input", session, text: entry.input[member] }, command);
  return {};
}

/** core.session.send: the owner pastes text into its session and then types the steer input of the session, Enter by default. */
export const sendOwnedSession = (params, surface) => pasteAndType("core.session.send", "steer", params, surface);

/** core.session.sendnow: the owner pastes text into its session and then types the sendNow input that the open of the session declared. */
export const sendNowOwnedSession = (params, surface) => pasteAndType("core.session.sendnow", "sendNow", params, surface);

/**
 * core.session.read: the owner reads the screen of its session, or with from and count those retained rows of it; the sidecar reply
 * is returned unchanged when it states no error. A screen reply must state the absolute line number from of its first row and hold one
 * array of cells for each row of rows.
 */
export async function readOwnedSession(params, surface) {
  const { session } = params;
  const entry = requireOwner("core.session.read", session, surface);
  const body = { operation: "read", session };
  if ("from" in params || "count" in params) {
    const { from, count } = params;
    if (!("from" in params && "count" in params)) throw new Error("core.session.read from and count are required together");
    if (!Number.isSafeInteger(from) || from < 0) throw new Error("core.session.read from must be an integer of 0 or more");
    if (!Number.isSafeInteger(count) || count < 1 || count > 200) throw new Error("core.session.read count must be an integer from 1 to 200");
    Object.assign(body, { from, count });
  }
  const reply = await ownerSend(entry.sidecar, entry.owner, body);
  const failure = ownedReplyFailure("core.session.read", reply);
  if (failure) throw failure;
  if (!("from" in body) && !(Number.isSafeInteger(reply?.from) && reply.from >= 0)) {
    throw new Error("core.session.read: the sidecar reply from must be an integer of 0 or more");
  }
  if (!("from" in body) && !(Array.isArray(reply.cells) && Array.isArray(reply.rows) && reply.cells.length === reply.rows.length &&
    reply.cells.every(Array.isArray))) {
    throw new Error("core.session.read: the sidecar reply cells must hold an array of cells for each row of rows");
  }
  return reply;
}

/**
 * Checks a core.layout.open that names a session: the session is open, belongs to the plugin of the tab, and is not shown by another
 * open tab. The layout operation then opens or selects the tab, and bindShown records the tab that shows the session.
 */
export function checkShowOwnedSession(session, id) {
  const entry = requireSession(session);
  if (entry.plugin !== id) throw new Error(`session ${session} belongs to plugin ${entry.plugin}, not ${id}`);
  return entry;
}

/**
 * Refuses a new tab for a session that another tab shows, before the layout changes: a second tab would fail to attach, because the
 * sidecar attaches a session to one view (docs/spec/plugins.md#owned-sessions).
 */
export function refuseShownSession(session) {
  const entry = sessions.get(session);
  if (entry && entry.shownBy !== null) throw new Error(`session ${session} is shown by tab ${entry.shownBy}`);
}

/**
 * Records that tab shows session and sizes the session to the card of the tab at once. card is the size of the card in points and the
 * scale of the window, or null while the card has no size yet: the first frame of the card then sizes the session (cardFrameChanged).
 */
export function bindShown(session, tab, card = null) {
  const entry = sessions.get(session);
  // A tab that the layout operation did not open or select leaves the session unshown.
  if (entry && (entry.shownBy === null || entry.shownBy === tab)) entry.shownBy = tab;
  else if (entry) throw new Error(`session ${session} is shown by tab ${entry.shownBy}`);
  if (entry && card !== null) {
    if (!isSize(card)) throw new Error(SIZE_REFUSAL);
    sizeToCard(entry, card);
  }
}

/**
 * Listens to the messages of an owner surface while it has an open session, so that its session.ended reaches surfaceMessage
 * (docs/spec/persistent-services.md#owned-sessions). The listener is registered once for each owner. The returned promise ends when the
 * listener is registered or its failure is reported, so a caller that awaits it knows the owner receives its messages.
 */
function listenOwner(owner, port) {
  if (listens.has(owner)) return;
  const entry = { stop: null, dropped: false };
  listens.set(owner, entry);
  return port.on(owner, (body) => {
    if (listens.get(owner) === entry) surfaceMessage(owner, body);
  }).then((stop) => {
    entry.stop = stop;
    if (entry.dropped) stop();
  }, (error) => {
    if (listens.get(owner) === entry) listens.delete(owner);
    // default: an error that is not an Error object is reported by its value.
    report(`core.session.ended: listen ${owner}: ${error?.message ?? error}`);
  });
}

/** Removes the listener of an owner surface whose tab closed. A registration that the host has not answered stops when it is answered. */
function unlistenOwner(owner) {
  const entry = listens.get(owner);
  if (!entry) return;
  listens.delete(owner);
  entry.dropped = true;
  // silent: a registration that the host has not answered has no stop function yet, and it stops when it is answered (entry.dropped).
  entry.stop?.();
}

/**
 * Handles a message of an owner surface. A body whose event is session.ended ends the session it names with reason ended, and any other
 * body is a reply or an event of the plugin. An invalid, unknown or foreign end is reported and changes nothing, so a repeated event is
 * refused as an unknown session (docs/spec/persistent-services.md#owned-sessions).
 */
function surfaceMessage(owner, body) {
  if (body !== null && typeof body === "object" && body.event === "session.program") {
    programMessage(owner, body);
    return;
  }
  if (body !== null && typeof body === "object" && body.event === "session.screen") {
    screenMessage(owner, body);
    return;
  }
  if (body !== null && typeof body === "object" && body.event === "connection") {
    if (body.connected === true) rewatchOwner(owner);
    return;
  }
  if (body === null || typeof body !== "object" || body.event !== "session.ended") return;
  const { session } = body;
  if (typeof session !== "string" || session === "") {
    report("core.session.ended: invalid session.ended body: session");
    return;
  }
  if (body.reason !== "ended") {
    report("core.session.ended: invalid session.ended body: reason");
    return;
  }
  const entry = sessions.get(session);
  if (!entry) {
    report(`core.session.ended ${session}: session ${session} is not open`);
    return;
  }
  if (entry.owner !== owner) {
    report(`core.session.ended ${session}: surface ${owner} does not own session ${session}`);
    return;
  }
  removeSession(entry);
  emitEvent("info", "workbench.session.end", { session, reason: "ended" });
}

/**
 * Handles the event session.program of an owner: it sets the program state of its session, and an invalid, unknown or foreign event is
 * reported and changes nothing (docs/spec/plugins.md#owned-sessions).
 */
function programMessage(owner, body) {
  const { session, state } = body;
  if (typeof session !== "string" || session === "") {
    report("core.session.program: invalid session.program body: session");
    return;
  }
  // The state null is the value of records without a state (docs/spec/terminal-state.md#program-state-value).
  if (!PROGRAM_STATES.includes(state) && state !== null) {
    report("core.session.program: invalid session.program body: state");
    return;
  }
  const entry = sessions.get(session);
  if (!entry) {
    report(`core.session.program ${session}: session ${session} is not open`);
    return;
  }
  if (entry.owner !== owner) {
    report(`core.session.program ${session}: surface ${owner} does not own session ${session}`);
    return;
  }
  // A report of the state that the session already has changes nothing and publishes nothing.
  // default: a session without a program state has the state null.
  if ((entry.program?.state ?? null) === state) return;
  entry.program = state === null ? null : { state };
  emitEvent("info", "workbench.session.program", { session, state });
}

/** The screen watch state of a new entry: the listeners of the views that watch the session, whether the sidecar holds the registration
 * of its connection, and the chain of the watch requests, which sends them one after another. */
const screenState = () => ({ screenListeners: new Set(), screenRegistered: false, screenRequests: Promise.resolve() });

/** Removes the entry of an ended session: its watches end without a watch request (docs/spec/persistent-services.md#owned-session-messages). */
function removeSession(entry) {
  if (sessions.get(entry.session) === entry) sessions.delete(entry.session);
  const listeners = [...entry.screenListeners];
  entry.screenListeners.clear();
  for (const listener of listeners) listener.ended();
}

/**
 * Brings the registration of the screen notifications of the session at the sidecar to whether a view watches it: one watch request at a
 * time, and none when the registration already is as wanted or the session ended. Resolves when the registration is as it was wanted at
 * the call, and rejects with the error of the sidecar reply.
 */
function syncScreenWatch(entry) {
  const request = entry.screenRequests.then(async () => {
    const enabled = entry.screenListeners.size > 0;
    if (sessions.get(entry.session) !== entry || entry.screenRegistered === enabled) return;
    const reply = sessionReply("runtime.session.watch", await ownerSend(entry.sidecar, entry.owner, { operation: "watch", session: entry.session, enabled }), entry.session);
    if (reply.watching !== enabled) throw new Error(`runtime.session.watch: the sidecar reply names another watching for session ${entry.session}`);
    entry.screenRegistered = enabled;
  });
  // silent: the failure of a request goes to its caller through request; the chain holds it as its value, so the next request
  // still runs after it.
  entry.screenRequests = request.catch((error) => error);
  return request;
}

/**
 * runtime.session.watch of a view of the owner: notify() is called for each session.screen of the session, and ended() once when the
 * session ends. Resolves with the off function after the sidecar holds the registration; a refusal or an error reply rejects, and the
 * watch is then not held (docs/spec/plugins.md#owned-sessions).
 */
export async function watchOwnedScreen(session, surface, notify, ended) {
  const entry = requireOwner("runtime.session.watch", session, surface);
  const listener = { notify, ended };
  entry.screenListeners.add(listener);
  try {
    await syncScreenWatch(entry);
  } catch (error) {
    entry.screenListeners.delete(listener);
    throw error;
  }
  if (sessions.get(session) !== entry) throw new Error(`session ${session} is not open`);
  // The off function resolves when the release that it sends is answered; its failure is reported and does not reject.
  return () => {
    if (!entry.screenListeners.delete(listener)) return Promise.resolve();
    // default: an error that is not an Error object is reported by its value.
    return syncScreenWatch(entry).catch((error) => report(`runtime.session.watch ${session}: ${error?.message ?? error}`));
  };
}

/** The connection of the sidecar to the owner was made again: the new connection holds no registration, so each watched session of the
 * owner registers again (docs/spec/persistent-services.md#owned-session-messages). */
function rewatchOwner(owner) {
  for (const entry of sessions.values()) {
    if (entry.owner !== owner) continue;
    entry.screenRegistered = false;
    if (entry.screenListeners.size === 0) continue;
    // default: an error that is not an Error object is reported by its value.
    syncScreenWatch(entry).catch((error) => report(`runtime.session.watch ${entry.session}: ${error?.message ?? error}`));
  }
}

/**
 * Handles the event session.screen of an owner: each view that watches the session is notified, and an invalid, unknown or foreign event
 * is reported and notifies nothing (docs/spec/persistent-services.md#owned-session-messages).
 */
function screenMessage(owner, body) {
  const { session } = body;
  if (typeof session !== "string" || session === "") {
    report("core.session.screen: invalid session.screen body: session");
    return;
  }
  const entry = sessions.get(session);
  if (!entry) {
    report(`core.session.screen ${session}: session ${session} is not open`);
    return;
  }
  if (entry.owner !== owner) {
    report(`core.session.screen ${session}: surface ${owner} does not own session ${session}`);
    return;
  }
  for (const listener of [...entry.screenListeners]) listener.notify();
}

/**
 * A closed tab ends the sessions it owns with reason owner-closed, a session that it shows is no longer shown, and the error of its
 * restored session is withdrawn. A failed end is
 * reported through the error display, and the session stays in the status until the sidecar ends it.
 */
function tabsClosed(ids) {
  for (const id of ids) {
    unlistenOwner(id);
    // The error of a restored tab describes that tab, so its close withdraws it (docs/spec/exposure.md#error-presentation).
    hideError(document, `restored tab ${id}`);
  }
  for (const entry of sessions.values()) if (ids.includes(entry.shownBy)) entry.shownBy = null;
  for (const entry of [...sessions.values()]) {
    if (!ids.includes(entry.owner)) continue;
    // default: an error that is not an Error object is reported by its value.
    endEntry(entry, "owner-closed").catch((error) => report(`core.session.end ${entry.session}: owner-closed: ${error?.message ?? error}`));
  }
}
onTabsClosed(tabsClosed);

/** The tabs of the stored layouts of every project and space, each with its plugin, as the map of tab identifier to plugin. */
function restoredTabs() {
  const tabs = new Map();
  const walk = (node) => {
    if (node === null || node === undefined) return;
    // default: a node with cut is a split of cards, and the other nodes are cards with their tabs.
    if (node.cut !== undefined) for (const kid of node.kids) walk(kid.node);
    // default: a card without a tab list holds no tabs to restore.
    else for (const tab of node.data?.tabs ?? []) tabs.set(tab.id, tab.plugin);
  };
  // default: a project without spaces, or a space without a layout state, holds no tabs to restore.
  for (const project of allProjects()) for (const space of project.spaces ?? []) walk(space.layout?.state?.root);
  return tabs;
}

/** The tabs of the stored layouts whose params name a session, each with its plugin and the session, in the order of the layouts. */
function restoredShownSessions() {
  const shown = [];
  const walk = (node) => {
    if (node === null || node === undefined) return;
    // default: a node with cut is a split of cards, and the other nodes are cards with their tabs.
    if (node.cut !== undefined) for (const kid of node.kids) walk(kid.node);
    // default: a card without a tab list holds no tabs to restore.
    else for (const tab of node.data?.tabs ?? []) {
      if (typeof tab.params?.session === "string") shown.push({ tab: tab.id, title: tab.title, plugin: tab.plugin, session: tab.params.session });
    }
  };
  // default: a project without spaces, or a space without a layout state, holds no tabs to restore.
  for (const project of allProjects()) for (const space of project.spaces ?? []) walk(space.layout?.state?.root);
  return shown;
}

let restoring = null;

/** Starts the restart reconciliation once. The returned promise settles when it ends, and a failure is reported before it settles. */
export function startOwnedSessions() {
  // default: the reconciliation starts once, so its promise is created only while none is held, and an error without a message is reported by its value.
  restoring ??= reconcileOwnedSessions().catch((error) => report(`owned sessions: ${error?.message ?? error}`));
  return restoring;
}

/**
 * The restart of the page: each owned session that the sidecar still holds is adopted as a session of the plugin that its entry names
 * when that plugin declares the sessions of the sidecar and its owner surface is in the restored layout or is the service of a loaded
 * plugin in this window; an entry of any other plugin is ended with reason plugin-absent, and every other one with reason owner-absent,
 * except a session whose owner is the service of another window, which the page leaves to the retain of the host
 * (docs/spec/persistent-services.md#owned-sessions). A sidecar that is not reachable is reported, and the other sidecars are still read.
 */
export async function reconcileOwnedSessions() {
  await waitForInitialProjectContext();
  const tabs = restoredTabs();
  // The service of a loaded plugin in this window restarts with the page and owns its sessions as a restored tab does.
  const window = nameOfWindow();
  const owners = (surface) => tabs.has(surface) || (serviceSurfacePlugin(surface) !== null && surface === serviceSurfaceId(window, serviceSurfacePlugin(surface)));
  const names = [...new Set(plugins().filter((p) => p.sessions).map((p) => p.sessions))];
  const read = new Set();
  const listening = [];
  for (const name of names) {
    try {
      const listed = await sidecarSessions(name);
      // A page without a host has no sidecar sessions.
      if (listed === null) continue;
      for (const item of listed.sessions) {
        // The session belongs to the plugin that opened it, which the entry names; the owner surface may be of a plugin without sessions.
        const declared = hasPlugin(item.plugin) && plugin(item.plugin).sessions === name;
        if (declared && owners(item.surface)) {
          // A program reports its state only when it changes, so the adopted session takes the state that the sidecar kept.
          const program = item.program === null ? null : { state: item.program };
          // default: the service lists input only for a session whose open declared it, so an entry without it has the default input.
          const input = item.input === undefined ? defaultInput() : { ...item.input };
          sessions.set(item.session, { session: item.session, plugin: item.plugin, owner: item.surface, shownBy: null, program, params: item.params, input, sidecar: name, size: sizeBody(item.size), pending: null, deferred: item.deferred, started: item.started, ...screenState() });
          listening.push(listenOwner(item.surface, windowSidecar(name)));
          continue;
        }
        // The service of another window owns its sessions while that window is open, and the retain of the host ends them once it closed.
        if (isServiceSurface(item.surface) && !item.surface.startsWith(`service/${window}/`)) continue;
        const reason = declared ? "owner-absent" : "plugin-absent";
        const reply = await ownerSend(name, item.surface, { operation: "end", session: item.session });
        sessionReply(`core.session.end (${reason})`, reply, item.session);
        emitEvent("info", "workbench.session.end", { session: item.session, reason });
      }
      read.add(name);
    } catch (error) {
      // default: an error that is not an Error object is reported by its value.
      report(`owned sessions of sidecar ${name}: ${error?.message ?? error}`);
    }
  }
  // The restored tabs are shown once every owner they name listens, so the messages of a session reach its owner from the first notice.
  await Promise.all(listening);
  showRestored(read);
}

/**
 * Makes each restored tab whose params name a session show that session when the session is open, and states the error of each
 * such tab whose session did not return, such as a session of a service that ended (docs/spec/plugins.md#owned-sessions). A tab
 * of a sidecar whose sessions could not be read is judged by nothing, because its failure is already reported.
 */
function showRestored(read) {
  for (const { tab, title, plugin: id, session } of restoredShownSessions()) {
    if (!hasPlugin(id) || !read.has(plugin(id).sessions)) continue;
    const entry = sessions.get(session);
    if (entry && entry.plugin === id) bindShown(session, tab);
    else showError(document, `restored tab ${tab}`, `the session ${session} of tab ${JSON.stringify(title)} ended before the restart`);
  }
}
