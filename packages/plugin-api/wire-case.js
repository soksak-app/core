// The reader of a wire case that the page-wire reader of the workbench tests and the openView function of the SDK testing module share:
// the check of the form of a case, the matching of the calls of a consumer with the steps of the case, the variables, the held replies
// and the end of the case (docs/spec/cases/page-wire/README.md, docs/spec/cases/view-wire/README.md).
// The module needs no DOM: the page-wire reader runs without jsdom.
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { inspect, isDeepStrictEqual } from "node:util";

const VARIABLE = /^\$[a-z][a-z0-9-]*$/;
// The value of a measured field in a case: the page measures a duration, so the reader matches any non-negative number there.
export const MEASURED = "<measured>";
/** The clock reading that a replay answers for a measured clock: 2026-01-01T00:00:00Z and 1 s of monotonic time. */
export const REPLAY_CLOCK = { ts_us: 1767225600000000, mono_ns: 1000000000 };
// An identifier that the page generates for a run: an operation identifier (`p<uuid>.<sequence>`) or the identity of a document
// (`<uuid>`). The value differs between runs, so a recording names it by a page variable.
const GENERATED_ID = /^(p[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}\.[0-9]+|[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12})$/;
const TYPES = ["string", "number", "integer", "boolean", "object", "array", "null"];
const SOURCES = ["host", "page"];

export const isObject = (value) => value !== null && typeof value === "object" && !Array.isArray(value);

// Collects the variable names that a value uses.
function variablesIn(value, names) {
  if (typeof value === "string" && VARIABLE.test(value)) names.add(value.slice(1));
  else if (Array.isArray(value)) for (const item of value) variablesIn(item, names);
  else if (isObject(value)) for (const item of Object.values(value)) variablesIn(item, names);
  return names;
}

// The declared types of a variable, as a list.
const typesOf = (spec) => (Array.isArray(spec.type) ? spec.type : [spec.type]);

// Reports whether a JSON value has one of the declared types.
function hasType(value, types) {
  return types.some((type) => {
    if (type === "null") return value === null;
    if (type === "array") return Array.isArray(value);
    if (type === "object") return isObject(value);
    if (type === "integer") return Number.isInteger(value);
    return typeof value === type;
  });
}

/**
 * Checks the form of a case; a case that does not have it is an error that names the file. `shape` describes the wire of the reader:
 * `identity` and `params` are the members of a call that name it and hold its argument (`name` and `payload` for the page, `command` and
 * `params` for the view), `callLabel` says what a call names, `kinds` lists the kinds of step in the order that the error names them,
 * `noticeData` the member of a notice that holds its data, `header(kase, fail)` checks the members that only this wire has, and `others[kind](body, where,
 * fail, only)` checks each step kind that this wire has besides call, reply and notice.
 */
function checkCase(kase, name, file, shape) {
  const fail = (reason) => {
    throw new Error(`${file}: ${reason}`);
  };
  if (!isObject(kase)) fail("the case is not an object");
  if (kase.name !== name) fail("name does not match the file name");
  if (typeof kase.description !== "string" || kase.description === "") fail("description must be a non-empty string");
  shape.header(kase, fail);
  if (typeof kase.replay !== "boolean") fail("replay must be true or false");
  if (kase.replay === false && (typeof kase.reason !== "string" || kase.reason === "")) fail("a case with replay false must give its reason");
  // default: a case without variables uses no variable.
  const variables = kase.variables ?? {};
  if (!isObject(variables)) fail("variables must be an object");
  for (const [variable, spec] of Object.entries(variables)) {
    if (!VARIABLE.test(`$${variable}`)) fail(`variable ${variable} must have the form a-z, digits and hyphens`);
    if (!isObject(spec) || !("example" in spec)) fail(`variable ${variable} must have an example`);
    if (!("type" in spec) || !typesOf(spec).every((type) => TYPES.includes(type))) fail(`variable ${variable} must have a type of ${TYPES.join(", ")}`);
    if ("source" in spec && !SOURCES.includes(spec.source)) fail(`variable ${variable} source must be host or page`);
    if (!hasType(spec.example, typesOf(spec))) fail(`variable ${variable} example is not of its type`);
  }
  // default: a variable whose source the case does not state is a value of the host (docs/spec/cases/page-wire/README.md).
  const source = (variable) => variables[variable]?.source ?? "host";
  if (!Array.isArray(kase.steps)) fail("steps must be an array");
  const kindsText = `${shape.kinds.slice(0, -1).join(", ")} and ${shape.kinds.at(-1)}`;
  const used = new Set();
  // A host variable of the shape names the whole result of the reply of one call, the call whose reply key `hostReplies` gives it: the host
  // chose that value, and the same number or text in another place is a value of the test.
  // default: a shape without hostReplies places no host variable.
  const hostReplies = shape.hostReplies ?? {};
  const replyKeyOf = (call) => {
    // default: a call names its reply by the action of its params, and a call whose params hold no action by their kind.
    const discriminator = call[shape.params]?.action ?? call[shape.params]?.kind;
    return discriminator === undefined ? call[shape.identity] : `${call[shape.identity]}:${discriminator}`;
  };
  const placeHostVariables = (body, where, index, kind) => {
    for (const variable of variablesIn(body, new Set())) {
      if (!Object.hasOwn(hostReplies, variable)) continue;
      const call = kind === "reply" ? kase.steps[index - 1]?.call : undefined;
      if (call === undefined || body.result !== `$${variable}` || replyKeyOf(call) !== hostReplies[variable]) {
        fail(`${where} holds the host variable $${variable}, which names only the whole result of the reply of ${hostReplies[variable]}`);
      }
    }
  };
  kase.steps.forEach((step, index) => {
    const where = `step ${index}`;
    const kinds = isObject(step) ? shape.kinds.filter((kind) => kind in step) : [];
    if (kinds.length !== 1 || Object.keys(step).length !== 1) fail(`${where} must have exactly one of ${kindsText}`);
    const [kind] = kinds;
    const body = step[kind];
    if (!isObject(body)) fail(`${where} ${kind} must be an object`);
    const only = (allowed) => {
      for (const key of Object.keys(body)) if (!allowed.includes(key)) fail(`${where} ${kind} has the undeclared field ${key}`);
    };
    if (kind === "call") {
      if (typeof body[shape.identity] !== "string" || body[shape.identity] === "") fail(`${where} call must name ${shape.callLabel}`);
      only([shape.identity, shape.params, "cids"]);
      // A call whose payload the page chooses holds the payload as a page variable of type object, so no literal value of the page is kept.
      const chosen = shape.chosenPayloads?.[body[shape.identity]];
      if (chosen !== undefined) {
        const payload = body[shape.params];
        const named = typeof payload === "string" && VARIABLE.test(payload) ? payload.slice(1) : undefined;
        if (named === undefined || variables[named]?.source !== "page" || variables[named]?.type !== "object") {
          fail(`${where} ${body[shape.identity]} must hold its payload as a page variable of type object, because the ${shape.subject} chooses it`);
        }
      }
      // A page variable of a chosen payload belongs to the one call that chooses that payload: its prefix names the call, so another call cannot hold it.
      const chosenOwners = { ...shape.chosenValues, ...shape.chosenPayloads };
      for (const variable of variablesIn(body, new Set())) {
        const prefix = variable.replace(/-\d+$/, "");
        const owner = Object.keys(chosenOwners).find((name) => chosenOwners[name] === prefix);
        if (owner !== undefined && owner !== body[shape.identity]) {
          fail(`${where} ${body[shape.identity]} uses the page variable $${variable}, which belongs to ${owner}`);
        }
      }
      for (const variable of variablesIn(body, new Set())) {
        if (Object.hasOwn(variables, variable) && source(variable) !== "page") fail(`${where} call uses the host variable $${variable}: a call holds only values that the ${shape.subject} chooses`);
        used.add(variable);
      }
      if (index + 1 >= kase.steps.length || !("reply" in kase.steps[index + 1])) fail(`${where} call must be followed by its reply`);
    } else if (kind === "reply") {
      if (index === 0 || !("call" in kase.steps[index - 1])) fail(`${where} reply must follow its call`);
      const keys = Object.keys(body).filter((key) => key !== "held");
      if (keys.length !== 1 || !["result", "error"].includes(keys[0])) fail(`${where} reply must have exactly one of result and error`);
      if ("held" in body && body.held !== true) fail(`${where} held must be true when it is present`);
      if ("error" in body && (typeof body.error !== "string" || body.error === "")) fail(`${where} error must be a non-empty string`);
      placeHostVariables(body, where, index, kind);
      variablesIn(body, used);
    } else if (kind === "notice") {
      if (typeof body.event !== "string" || body.event === "") fail(`${where} notice must name an event`);
      only(["event", shape.noticeData]);
      placeHostVariables(body, where, index, kind);
      variablesIn(body, used);
    } else {
      shape.others[kind](body, where, fail, only);
      placeHostVariables(body, where, index, kind);
      variablesIn(body, used);
    }
  });
  for (const variable of used) if (!Object.hasOwn(variables, variable)) fail(`variable $${variable} is not declared`);
}

/** Reads and checks one case by its name in the directory (a URL). */
/**
 * Whether a field of a call is a measured value: a field of `shape.measuredFields` by its name, or a field that `shape.measuredEventFields`
 * lists for `event`, the name of the event object that holds the field. The count of the events that a window gates depends on the frames
 * that it draws in a run.
 */
function isMeasuredField(shape, event, key) {
  if (shape.measuredFields?.includes(key)) return true;
  return event !== undefined && shape.measuredEventFields?.[event]?.includes(key) === true;
}

export function readCase(directory, name, shape) {
  const file = fileURLToPath(new URL(`${name}.json`, directory));
  let kase;
  try {
    kase = JSON.parse(readFileSync(file, "utf8"));
  } catch (error) {
    throw new Error(`${file} is not a readable case: ${error.message}`);
  }
  checkCase(kase, name, file, shape);
  return kase;
}

/**
 * The state of the reader of one case: the matching of the calls of the consumer with the steps, the variables, the held replies and the
 * end of the case. `shape` is the shape of the reader (as for readCase) with `logName` and `logActions`, the name and the actions of the calls of the log stream (its flush calls), and `measuredFields`, the fields of a call that the page measures.
 *
 * The calls of the log stream are matched in their own order among the log steps of the case, and every other call in its order among the
 * other steps; the page writes the log calls at instants that no other call determines. A value of a call that names a page variable
 * matches any value of the type of the variable; the first value binds the variable, and each later use must equal it.
 */
export function createWire(name, kase, shape) {
  const { steps } = kase;
  // default: a case without variables uses no variable. The host variables of the shape are the values that the host chooses (appearance, tab-bytes).
  const variables = { ...(shape.hostVariables ?? {}), ...(kase.variables ?? {}) };
  const { subject, identity, params } = shape;
  const failures = [];
  // The values that the consumer chose for the page variables, by name.
  const bound = new Map();
  // The values of the page variables that the steps of a kept case hold in this run, by variable name.
  const keptValues = new Map();
  // The values that the test seeds (seedVariable): the page receives the seeded value, and a recording writes the value as its variable.
  const seeded = new Map();
  // The replies and registrations that the case holds until the test releases them, in the order of their calls.
  const held = [];
  // The log stream holds the flush calls of the page (shape.logActions of shape.logName): a flush leaves when the timer of the batcher
  // fires, so its place among the other calls is not fixed. The other calls keep the order of the case.
  // A shape without the actions would match every log call in the order of the other calls, so it is refused.
  if (!Array.isArray(shape.logActions) || shape.logActions.length === 0) {
    throw new TypeError(`createWire requires the shape member logActions, the actions of the log stream ${shape.logName}, as a non-empty array, found ${inspect(shape.logActions)}`);
  }
  // The clock request belongs to the page process, not to a test: no case holds it, so it is answered outside the stream (match).
  const isClock = (call) => Boolean(call) && call[identity] === shape.logName && call[params]?.action === "clock";
  const inLogStream = (call) => Boolean(call) && call[identity] === shape.logName && call[params]?.action !== "clock" && shape.logActions.includes(call[params]?.action);
  const isLogCall = (step) => Boolean(step) && "call" in step && inLogStream(step.call);
  const logCalls = steps.flatMap((step, index) => (isLogCall(step) ? [index] : []));
  // The number of the log steps that the consumer played, and the index of the next step that is not a step of the log stream.
  let logPlayed = 0;
  let cursor = 0;
  const skipLog = () => {
    while (isLogCall(steps[cursor])) cursor += 2;
  };
  skipLog();

  const fail = (message) => {
    const text = `${name}: ${message}`;
    failures.push(text);
    return new Error(text);
  };
  // The first refusal of a replay stops the reader: the refusal is kept once, and every later replayed call gets that same refusal, so a
  // page that keeps asking after a refusal gets no new failure per call (F1617).
  let stopped;
  const refuse = (message) => {
    stopped = fail(message);
    return { error: stopped };
  };

  // Replaces each variable with the value the consumer bound for it, or with its example value.
  const substitute = (value) => {
    if (typeof value === "string" && VARIABLE.test(value)) {
      const variable = value.slice(1);
      if (bound.has(variable)) return structuredClone(bound.get(variable));
      return structuredClone(seeded.has(variable) ? seeded.get(variable).example : variables[variable].example);
    }
    if (Array.isArray(value)) return value.map(substitute);
    if (isObject(value)) return Object.fromEntries(Object.entries(value).map(([key, item]) => [key, substitute(item)]));
    return value;
  };

  // Writes each value of the test that is seeded as its variable, so a recording names the root of a seeded project by its variable.
  const nameSeeded = (value) => {
    if (typeof value === "string") {
      for (const [name, { example }] of seeded) if (value === example) return `$${name}`;
      return value;
    }
    if (Array.isArray(value)) return value.map(nameSeeded);
    if (isObject(value)) return Object.fromEntries(Object.entries(value).map(([key, item]) => [key, nameSeeded(item)]));
    return value;
  };

  // Returns the first difference between the value that the case expects and the value that the consumer sent, or null. A page variable
  // matches a value of its type and binds it in binding; the bindings of a call that differs are not kept.
  // The first call step after the next one of the stream of sent that holds sent, with its binding, or null (shape.selectedRun).
  // The log events of a selected run (shape.selectedRun) that were played: the step in logCalls and the event in that step. A batch of the
  // page gathers the events of the tests that ran, so a selected run matches its events, in order, with the events of the case.
  let logEvent = { step: 0, event: 0 };
  const laterEvents = (sent) => {
    const events = sent[params]?.events;
    if (!Array.isArray(events) || events.length === 0) return null;
    const binding = new Map();
    let at = logEvent.step < logPlayed ? { step: logPlayed, event: 0 } : { ...logEvent };
    let last = null;
    for (const event of events) {
      let found = false;
      while (!found && at.step < logCalls.length) {
        const expected = steps[logCalls[at.step]].call[params]?.events ?? []; // default: a log call without events expects an empty event list.
        while (at.event < expected.length) {
          const trial = new Map(binding);
          const mismatch = difference("event", expected[at.event], event, trial);
          at.event += 1;
          if (!mismatch) {
            for (const [variable, value] of trial) binding.set(variable, value);
            found = true;
            last = at.step;
            break;
          }
        }
        if (!found) at = { step: at.step + 1, event: 0 };
      }
      if (!found) return null;
    }
    logEvent = at;
    return { index: logCalls[last], binding, events: true };
  };
  const laterMatch = (sent, isLog) => {
    if (isLog && sent[params]?.action === "batch") return laterEvents(sent);
    const candidates = isLog ? logCalls.slice(logPlayed + 1) : steps.map((_, index) => index).filter((index) => index > cursor && "call" in steps[index] && !isLogCall(steps[index]));
    for (const index of candidates) {
      const binding = new Map();
      if (!difference("call", onTheWire(steps[index].call), sent, binding)) return { index, binding };
    }
    return null;
  };
  const difference = (path, expected, sent, binding, event) => {
    if (typeof expected === "string" && VARIABLE.test(expected) && variables[expected.slice(1)]?.source === "page") {
      const variable = expected.slice(1);
      const spec = variables[variable];
      if (!hasType(sent, typesOf(spec))) return `${path}: ${JSON.stringify(sent)} is not of the type ${JSON.stringify(spec.type)} of $${variable}`;
      const earlier = binding.has(variable) ? binding.get(variable) : bound.get(variable);
      if (earlier !== undefined && !isDeepStrictEqual(earlier, sent)) return `${path}: $${variable} was ${JSON.stringify(earlier)}, the ${subject} sent ${JSON.stringify(sent)}`;
      binding.set(variable, sent);
      return null;
    }
    if (Array.isArray(expected)) {
      if (!Array.isArray(sent) || sent.length !== expected.length) return `${path}: the case expects ${JSON.stringify(expected)}, the ${subject} sent ${JSON.stringify(sent)}`;
      for (let index = 0; index < expected.length; index += 1) {
        const found = difference(`${path}[${index}]`, expected[index], sent[index], binding, event);
        if (found) return found;
      }
      return null;
    }
    if (isObject(expected)) {
      if (!isObject(sent)) return `${path}: the case expects ${JSON.stringify(expected)}, the ${subject} sent ${JSON.stringify(sent)}`;
      const named = typeof expected.event === "string" ? expected.event : event;
      for (const key of new Set([...Object.keys(expected), ...Object.keys(sent)])) {
        if (!Object.hasOwn(sent, key)) return `${path}.${key}: the ${subject} sent no field ${key}`;
        if (!Object.hasOwn(expected, key)) return `${path}.${key}: the ${subject} sent the field ${key}, which the case does not record`;
        if (expected[key] === MEASURED && isMeasuredField(shape, named, key)) {
          if (typeof sent[key] === "number" && Number.isFinite(sent[key]) && sent[key] >= 0) continue;
          return `${path}.${key}: the case expects a measured non-negative number, the ${subject} sent ${JSON.stringify(sent[key])}`;
        }
        const found = difference(`${path}.${key}`, expected[key], sent[key], binding, named);
        if (found) return found;
      }
      return null;
    }
    return isDeepStrictEqual(expected, sent) ? null : `${path}: the case expects ${JSON.stringify(expected)}, the ${subject} sent ${JSON.stringify(sent)}`;
  };

  // The call as the consumer sends it on the wire: JSON values, and an absent argument or absent identifiers are absent fields.
  const onTheWire = (call) => {
    const sent = { [identity]: call[identity] };
    if (call[params] !== undefined) sent[params] = JSON.parse(JSON.stringify(call[params]));
    if (call.cids !== undefined) sent.cids = JSON.parse(JSON.stringify(call.cids));
    return sent;
  };
  // The page reports its clock request in its first batch of the process as the event workbench.log.clock. The report belongs to the page
  // process, so no case holds it: the match and the recording take it out of the batch that they compare or write.
  const CLOCK_REPORT = "workbench.log.clock";
  const withoutClockReport = (sent) => {
    if (sent[identity] !== shape.logName || sent[params]?.action !== "batch" || !Array.isArray(sent[params].events)) return sent;
    return { ...sent, [params]: { ...sent[params], events: sent[params].events.filter((event) => event?.event !== CLOCK_REPORT) } };
  };

  // The environment variable PAGE_WIRE_TRACE=1 (VIEW_WIRE_TRACE=1 for the view) writes each call that the consumer sends, matched or not,
  // so the author of a case reads the order of the consumer.
  const tracing = process.env[`${subject.toUpperCase()}_WIRE_TRACE`] === "1";
  const trace = (text) => {
    if (tracing) process.stderr.write(`${subject}-wire ${name} ${text}\n`);
  };
  // The environment variable PAGE_WIRE_RECORD=<case name> (VIEW_WIRE_RECORD=<case name> for the view) records the call order of the consumer
  // into the case file of that name, one call step and one reply step for each call. Only the case of that name records; every other
  // case of the run replays. A recording answers a call only with a known reply: the reply that the case records for the same call
  // name and action, else the reply of shape.recordReplies. A call without a known reply is refused, and every later call is refused
  // too, so a recorded order never continues past a call whose reply is unknown.
  // The value * records every case that the run opens, which the batch recorder sets; the page recorder reads the same value.
  // default: an unset variable names no case, so no case records and every case replays.
  const target = process.env[`${subject.toUpperCase()}_WIRE_RECORD`] ?? "";
  const recording = target === "*" || target === name;
  // A replay refuses a case that holds a clock request, so a case written before this rule fails in the reader, not in a replay. A recording
  // writes the case again from its own calls, so it reads the stale clock steps of that case without a refusal.
  if (!recording && steps.some((step) => "call" in step && isClock(step.call))) {
    throw new TypeError(`${name}: the case holds a log clock step, which the reader refuses: the clock request belongs to the page process and no case holds it`);
  }
  // The discriminator of a call is its payload action, or its payload kind when the call has no action (workspace calls have a kind).
  // default: a call without an action is discriminated by its kind, and a call with neither has no discriminator.
  const discriminator = (call) => call[params]?.action ?? call[params]?.kind;
  const replyKey = (call) => (discriminator(call) === undefined ? call[identity] : `${call[identity]}:${discriminator(call)}`);
  // A recording names each identifier that the page generates by a page variable, and each measured field by the marker, so the case
  // holds no value of one run.
  const recordedVariables = {};
  const variableOf = new Map();
  // A time that the page sends, named by the prefix of shape.timeFields for its key: the case holds its example as a page variable of type string.
  const timeOf = new Map();
  const nameTime = (key, value) => {
    const prefix = shape.timeFields[key];
    if (!timeOf.has(value)) {
      const count = [...timeOf.values()].filter((name) => name.startsWith(`${prefix}-`)).length + 1;
      const name = `${prefix}-${count}`;
      timeOf.set(value, name);
      recordedVariables[name] = { type: "string", example: value, source: "page" };
    }
    return `$${timeOf.get(value)}`;
  };
  // The literals that the case declares, by the scope of its step (the call name, or notice:<event>) and the key path of the value in its
  // payload. A value that the case holds as a literal at its path is fixture data, so a recording keeps it and names no variable for it.
  const declaredLiterals = new Map();
  const collectLiterals = (scope, value, path) => {
    if (typeof value === "string") {
      if (value.startsWith("$")) return;
      const key = `${scope}\u0000${path}`;
      if (!declaredLiterals.has(key)) declaredLiterals.set(key, new Set());
      declaredLiterals.get(key).add(value);
    } else if (Array.isArray(value)) {
      for (const item of value) collectLiterals(scope, item, path);
    } else if (isObject(value)) {
      for (const [key, item] of Object.entries(value)) collectLiterals(scope, item, path === "" ? key : `${path}.${key}`);
    }
  };
  for (const step of steps) {
    if ("call" in step) collectLiterals(step.call[identity], step.call, "");
    if ("notice" in step) collectLiterals(`notice:${step.notice.event}`, step.notice.payload, "");
  }
  // The page variables that the case uses at each key path, by the same scope and path as the literals. A recording reuses a variable name only
  // at the path where the case declares it, so a name that the case uses for another path never binds a second value.
  const declaredVariables = new Map();
  const collectVariables = (scope, value, path) => {
    if (typeof value === "string") {
      const name = value.startsWith("$") ? value.slice(1) : undefined;
      if (name === undefined || variables[name]?.source !== "page") return;
      const key = `${scope}\u0000${path}`;
      if (!declaredVariables.has(key)) declaredVariables.set(key, new Set());
      declaredVariables.get(key).add(name);
    } else if (Array.isArray(value)) {
      for (const item of value) collectVariables(scope, item, path);
    } else if (isObject(value)) {
      for (const [key, item] of Object.entries(value)) collectVariables(scope, item, path === "" ? key : `${path}.${key}`);
    }
  };
  for (const step of steps) {
    if ("call" in step) collectVariables(step.call[identity], step.call, "");
    if ("notice" in step) collectVariables(`notice:${step.notice.event}`, step.notice.payload, "");
  }
  const isDeclaredLiteral = (scope, path, value) => declaredLiterals.get(`${scope}\u0000${path}`)?.has(value) === true;
  // The declared page variable that each value of a run binds, by scope, path, type and value.
  const declaredOf = new Map();
  // The first page variable that the case declares at the path and that this recording has not bound yet.
  // default: a path where the case declares no page variable has none free.
  const freeDeclared = (scope, path) => [...(declaredVariables.get(`${scope}\u0000${path}`) ?? [])].find((candidate) => recordedVariables[candidate] === undefined);
  // The page variable that names a value of this run at a path where the case declares page variables: the first free declared one, or,
  // when this run already bound each of them, a new variable of the kind of the first declared one (ts-us-2 after ts-us-1), so each value
  // of the place is a variable whose example a producer sends.
  // default: a path where the case declares no page variable has no variable.
  const variableAt = (scope, path) => {
    // default: a path where the case declares no page variable has an empty list.
    const declared = [...(declaredVariables.get(`${scope}\u0000${path}`) ?? [])];
    if (declared.length === 0) return undefined;
    const free = declared.find((candidate) => recordedVariables[candidate] === undefined);
    if (free !== undefined) return free;
    const prefix = declared[0].replace(/-\d+$/, "");
    let index = 1;
    while (variables[`${prefix}-${index}`] !== undefined || recordedVariables[`${prefix}-${index}`] !== undefined) index += 1;
    return `${prefix}-${index}`;
  };
  const nameGenerated = (value, scope, path, event) => {
    if (typeof value === "string" && !isDeclaredLiteral(scope, path, value) && (GENERATED_ID.test(value) || shape.issuedId?.test(value))) {
      if (!variableOf.has(value)) {
        // default: a path with no declared variable has an empty list, so no declared name is free there and the fresh name applies.
        const declaredHere = [...(declaredVariables.get(`${scope}\u0000${path}`) ?? [])].find((candidate) => recordedVariables[candidate] === undefined);
        // A fresh name is one that no variable of the composed case or of this recording uses.
        let index = variableOf.size + 1;
        while (variables[`generated-${index}`] !== undefined || recordedVariables[`generated-${index}`] !== undefined) index += 1;
        // default: when every declared name at the path is taken, the next unused generated name is the contract.
        const name = declaredHere ?? `generated-${index}`;
        variableOf.set(value, name);
        recordedVariables[name] = { type: "string", example: value, source: "page" };
      }
      return `$${variableOf.get(value)}`;
    }
    // A text or a number that the case names by a page variable at this path, such as a place that holds an issued identifier or a measured
    // time, changes with each run, so the recording keeps the declared variable and binds it to the value of the run.
    if ((typeof value === "string" || typeof value === "number") && !isDeclaredLiteral(scope, path, value)) {
      const key = `${scope}\u0000${path}\u0000${typeof value}\u0000${value}`;
      if (!declaredOf.has(key)) {
        const declaredHere = variableAt(scope, path);
        if (declaredHere !== undefined) {
          // default: a new variable after the declared ones of the path takes the kind of the first declared one (variableAt).
          const spec = variables[declaredHere] ?? variables[[...declaredVariables.get(`${scope}\u0000${path}`)][0]];
          declaredOf.set(key, declaredHere);
          recordedVariables[declaredHere] = { ...spec, example: value };
        }
      }
      if (declaredOf.has(key)) return `$${declaredOf.get(key)}`;
    }
    if (Array.isArray(value)) return value.map((item) => nameGenerated(item, scope, path, event));
    if (isObject(value)) {
      const named = typeof value.event === "string" ? value.event : event;
      // A measured field that the case names by a page variable keeps the variable, because a producer replays the case with its example.
      return Object.fromEntries(Object.entries(value).map(([key, item]) => {
        const at = path === "" ? key : `${path}.${key}`;
        if (isMeasuredField(shape, named, key) && typeof item === "number" && variableAt(scope, at) === undefined) return [key, MEASURED];
        return [key, shape.timeFields?.[key] !== undefined && typeof item === "string" ? nameTime(key, item) : nameGenerated(item, scope, at, named)];
      }));
    }
    return value;
  };
  // A call whose payload the page chooses is recorded with the payload as a page variable named by the prefix of shape.chosenPayloads and
  // its number of the case, so the case holds the example of the payload and the reader accepts a payload of the same type.
  const chosenCounts = new Map();
  const recordedCall = (sent) => {
    const call = nameGenerated(sent, sent[identity], "");
    const objectPrefix = shape.chosenPayloads?.[sent[identity]];
    // default: a call whose payload is not chosen as an object is chosen as a value, and a call of neither is recorded as sent.
    const prefix = objectPrefix ?? shape.chosenValues?.[sent[identity]];
    if (prefix === undefined) return call;
    const count = chosenCounts.has(prefix) ? chosenCounts.get(prefix) + 1 : 1;
    chosenCounts.set(prefix, count);
    const name = `${prefix}-${count}`;
    recordedVariables[name] = { type: objectPrefix === undefined ? "string" : "object", example: sent[params], source: "page" };
    return { ...call, [params]: `$${name}` };
  };
  // The replies of the case by reply key, in the order of their calls. A recording answers the n-th call with a key with the n-th reply of
  // the case for that key, and with shape.recordReplies once the case holds no further reply for it.
  // Each entry keeps the call of its step, so a recording binds the page variables of the reply to the values that the page sent.
  // default: a shape without recordReplies gives a replay no fallback replies; only a recording answers from the shape.
  const fallback = shape.recordReplies ?? {};
  // A recording answers from its own state and the known replies of the shape, never from the replies of the case that it writes, so a
  // re-recording takes each reply from the host state of the run (docs/spec/cases/page-wire/README.md).
  const knownReply = (sent) => {
    // A reply that the test declares for the call answers it first (SHAPE.declaredReply).
    // default: a shape without declaredReply declares no reply, and a call with no reply keyed by its action is answered by the reply keyed by its name.
    const declared = shape.declaredReply?.(replyKey(sent)) ?? shape.declaredReply?.(sent[identity]);
    if (declared !== undefined) return { call: undefined, reply: typeof declared === "function" ? declared(sent) : declared };
    // A reply that depends on the state of the recording is a function of the call, which the recording calls for each call.
    // default: a reply recorded for the call name applies to every action of that call that has no reply of its own.
    const found = fallback[replyKey(sent)] ?? fallback[sent[identity]];
    const reply = typeof found === "function" ? found(sent) : found;
    if (reply !== undefined) return { call: undefined, reply };
    // A batch of page log events has no reply of the host: its lines go to the surface log.
    return replyKey(sent) === "log:batch" ? { call: undefined, reply: { result: null } } : undefined;
  };
  // The page receives a clock reading of a <measured> reply as the clock of the answer, since the host answers with its clock readings.
  // A recording answers a measured clock with the live readings, so the page runs on the time of the run. A replay answers it with the
  // one fixed reading REPLAY_CLOCK, so every replay of a case sees the same time.
  const liveClock = (reply) => (reply?.result?.ts_us === MEASURED ? { ...reply, result: { ts_us: Date.now() * 1000, mono_ns: Math.round(performance.now() * 1e6) } } : reply);
  const CLOCK_REPLY = { result: { ts_us: MEASURED, mono_ns: MEASURED } };
  const replayClock = (reply) => (reply?.result?.ts_us === MEASURED ? { ...reply, result: { ...REPLAY_CLOCK } } : reply);
  // The reply that a recording gives for a known entry. The page variables of the entry's call are bound to the values that the page sent
  // when the call matches, so the reply carries the identifiers of the page, and the case keeps its variables (keptSteps). A call that does not
  // match binds nothing and the reply takes the examples.
  const answerOf = (entry, sent) => {
    if (entry.call !== undefined) {
      const binding = new Map();
      if (difference("call", onTheWire(entry.call), sent, binding) === null) for (const [variable, value] of binding) bound.set(variable, value);
    }
    return substitute(entry.reply);
  };
  // The steps that a recording has written, and whether a recording has refused a call.
  const recorded = [];
  // The recorded replies with their call names, in order: a release of the test marks the oldest of those after holdable held (see release).
  const recordedReplies = [];
  // The index of the first recorded reply that a release may mark: a release and a recorded notice end the replies that a test can hold.
  let holdable = 0;
  // The reply keys (the call name, with its discriminator) whose next recorded replies the test holds, one entry for each holdNext.
  const holding = [];
  let refused = false;

  return {
    onTheWire,
    recording,
    /** The steps that a recording has written, in the order of the calls. */
    /** The variables that a recording names its generated identifiers with: the page chooses their values, so they are page variables. */
    get keptValues() {
      return Object.fromEntries(keptValues);
    },
    get recordedVariables() {
      return recordedVariables;
    },
    /** Seeds a value of the test under the name of a variable: the page receives the example, and a recording writes it as the variable. */
    seedVariable(name, { type, example }) {
      if (typeof name !== "string" || !/^[a-z][a-z0-9-]*$/.test(name)) throw fail(`seedVariable: the name ${JSON.stringify(name)} is not a variable name`);
      if (typeof example !== "string" || example === "") throw fail(`seedVariable: ${name} needs a string example`);
      seeded.set(name, { type, example });
      // The page holds the value that the host seeds, and a call may hold only values that the page chooses, so the seeded value is a page variable.
      recordedVariables[name] = { type, example, source: "page" };
    },
    get recorded() {
      return recorded;
    },
    /**
     * The steps that a recording writes from its recorded steps after the first offset. Each value of a recorded step that the case holds
     * at the same place keeps the variable of the case: a call value keeps it when the reader matches the value with the variable (the
     * type of the variable), a reply value keeps it when the variable takes the recorded value by its example. Every other value is
     * written as recorded.
     */
    keptSteps(oldSteps, offset) {
      keptValues.clear();
      const declared = (value) => typeof value === "string" && VARIABLE.test(value) && variables[value.slice(1)] !== undefined;
      // A reply value that equals the example of a host variable of the case, with its type, is the value that the host chose for the
      // variable, so the step names the variable whatever the step held before. A host variable of the shape names only the reply of its
      // call (hostReplies), which the known reply of the recording answers with the variable, so its example names no other value. A call
      // holds no host variable.
      // default: a shape without hostReplies places no host variable.
      const placed = shape.hostReplies ?? {};
      const hostVariableOf = (value) => (typeof value === "string" || typeof value === "number")
        // default: a variable without a source is a host variable.
        ? Object.keys(variables).find((name) => !Object.hasOwn(placed, name) && (variables[name].source ?? "host") === "host" && isDeepStrictEqual(variables[name].example, value) && hasType(value, typesOf(variables[name])))
        : undefined;
      const keep = (old, recordedValue, mode) => {
        if (declared(old)) {
          const spec = variables[old.slice(1)];
          // A call keeps a host variable by its type. A page variable is kept only where this run named the step with the same variable:
          // nameGenerated gives a value the name that the case declares at its path, so a name that the run did not give the step is not
          // kept, and one name never holds two values of a recording (keptValues holds the value that the step sent).
          if (mode === "call" && spec.source !== "page" && hasType(recordedValue, typesOf(spec))) return old;
          // The value that the page sent under the name is the example that this run recorded for the name (recordedCall for a chosen payload,
          // nameGenerated for an identifier), so a kept variable of an object payload holds the object and never the reference to it.
          if (mode === "call" && spec.source === "page" && recordedValue === old) {
            const sent = recordedVariables[old.slice(1)]?.example;
            if (sent === undefined) throw fail(`keptSteps: the page variable ${old.slice(1)} has no value in this recording`);
            keptValues.set(old.slice(1), sent);
            return old;
          }
          // A reply value keeps the variable when it equals the example of the variable, as the comment of keptSteps states.
          if (mode !== "call" && isDeepStrictEqual(spec.example, recordedValue)) return old;
          // A reply value keeps a page variable when it is the value that an earlier call of this run sent under the variable, such as an
          // identifier that the page issued and a reply of the test names.
          if (mode !== "call" && spec.source === "page" && keptValues.has(old.slice(1)) && isDeepStrictEqual(keptValues.get(old.slice(1)), recordedValue)) return old;
        }
        const host = mode === "call" ? undefined : hostVariableOf(recordedValue);
        if (host !== undefined) return `$${host}`;
        if (Array.isArray(old) && Array.isArray(recordedValue) && old.length === recordedValue.length) return recordedValue.map((item, index) => keep(old[index], item, mode));
        if (isObject(old) && isObject(recordedValue)) return Object.fromEntries(Object.entries(recordedValue).map(([key, item]) => [key, keep(old[key], item, mode)]));
        return isDeepStrictEqual(old, recordedValue) ? old : recordedValue;
      };
      // The call and reply pairs of the case by reply key, in the order of the case. The page sends its calls in an order that the case does not
      // fix (the flushes of the log batcher), so a recorded call takes the pair of the next case call with its key, not the step at its index.
      const pairs = new Map();
      oldSteps.forEach((step, index) => {
        const next = oldSteps[index + 1];
        if (!("call" in step) || next === undefined || !("reply" in next)) return;
        const key = replyKey(step.call);
        if (!pairs.has(key)) pairs.set(key, []);
        pairs.get(key).push({ call: step.call, reply: next.reply });
      });
      // The change steps of the case by the state they change, in the order of the case: a recorded change keeps the variables of the next
      // change of the case for the same state, so a project root of a workspace change stays the variable that the case declares for it.
      const changes = new Map();
      for (const step of oldSteps) {
        if (!("change" in step)) continue;
        if (!changes.has(step.change.state)) changes.set(step.change.state, []);
        changes.get(step.change.state).push(step.change);
      }
      // The pair of the recorded call whose reply follows it; a recorded call without a pair keeps its values as recorded.
      let pair;
      return recorded.slice(offset).map((step) => {
        if ("call" in step) {
          const queue = pairs.has(replyKey(step.call)) ? pairs.get(replyKey(step.call)) : [];
          pair = queue.shift();
          // A variable of a call is kept only for the same call name: the variable of a chosen payload belongs to its own call.
          return { call: pair !== undefined && pair.call.name === step.call.name ? keep(pair.call, step.call, "call") : step.call };
        }
        if ("reply" in step && pair !== undefined) {
          const kept = { reply: keep(pair.reply, step.reply, "reply") };
          pair = undefined;
          return kept;
        }
        if ("change" in step) {
          const old = changes.get(step.change.state)?.shift();
          return old === undefined ? step : { change: keep(old, step.change, "reply") };
        }
        return step;
      });
    },
    fail,
    substitute,
    trace,
    /** The index of the next step of the case that is not a step of the log stream, and that step. */
    get cursor() {
      return cursor;
    },
    /**
     * Returns true when the steps before index length are played. The cursor may have moved over log steps that follow them, since the place
     * of a log batch among the calls is not fixed, so those log steps do not count against the length.
     */
    reachesStart(length) {
      if (cursor === length) return true;
      if (cursor < length || (cursor - length) % 2 !== 0) return false;
      for (let index = length; index < cursor; index += 2) if (!isLogCall(steps[index])) return false;
      return true;
    },
    peek: () => steps[cursor],
    /** Moves the cursor past the step that the consumer played, and past the log steps that follow it. */
    advance() {
      cursor += 1;
      skipLog();
    },
    /**
     * Matches the call `sent` (in its wire form) with the next step of its stream. Returns {reply, index} with the reply step and the
     * index of the call step, or {error} with the failure that was kept.
     */
    match(received) {
      const sent = withoutClockReport(received);
      // The clock request takes no step: a recording answers it with the live readings and writes nothing, a replay with the fixed reading.
      if (isClock(sent)) return { reply: recording ? liveClock(CLOCK_REPLY) : replayClock(CLOCK_REPLY), index: -1 };
      const isLog = inLogStream(sent);
      if (recording) {
        const entry = refused ? undefined : knownReply(sent);
        if (entry === undefined) {
          refused = true;
          return { error: fail(`the ${subject} called ${JSON.stringify(sent)}, which the recording has no known reply for; the recording stops here`) };
        }
        // The call is written first, so the identifiers that the page sent are named, and the reply that names them is answered with their values.
        const recordedCallStep = nameSeeded(recordedCall(sent));
        for (const [value, name] of variableOf) if (!bound.has(name)) bound.set(name, value);
        const reply = answerOf(entry, sent);
        // A copy of the reply, so the known reply of the case is not marked; the copy is marked held when the test releases it.
        // A reply of the shape keeps its host variables in the recorded case; a reply of the case keeps the values that it replays.
        // The held flag of a reply of the case belongs to the case it came from, so a recording drops it and marks only the reply that
        // the test declared with holdNext. The page gets the same reply without the flag, since a recording never holds a reply.
        const recordedReply = nameSeeded(structuredClone(entry.call === undefined ? entry.reply : reply));
        delete recordedReply.held;
        const replyStep = { reply: recordedReply };
        recorded.push({ call: recordedCallStep }, replyStep);
        recordedReplies.push({ name: sent[identity], reply: replyStep.reply, pageStart: shape.pageStartCalls?.includes(sent[identity]) === true });
        // A reply that the test declared with holdNext is held as in a replay, so the page waits for the release as it does in the replay.
        const held = holding.indexOf(replyKey(sent));
        if (held >= 0) {
          replyStep.reply.held = true;
          holding.splice(held, 1);
          return { reply: liveClock({ ...reply, held: true }), index: -1 };
        }
        const { held: _held, ...answered } = reply;
        return { reply: liveClock(answered), index: -1 };
      }
      if (stopped !== undefined) return { error: stopped };
      const index = isLog ? logCalls[logPlayed] : cursor;
      trace(`step ${index}: ${JSON.stringify(sent)}`);
      const step = steps[index];
      if (!step) return refuse(`the ${subject} called ${JSON.stringify(sent)} after the last ${isLog ? "log " : ""}step of the case`);
      if (!("call" in step)) return refuse(`the ${subject} called ${JSON.stringify(sent)} where the case has ${JSON.stringify(step)}`);
      let binding = new Map();
      const found = difference("call", onTheWire(step.call), sent, binding);
      let played = index;
      if (found) {
        // A run that selects its tests (shape.selectedRun) did not play the steps of the tests before this one, so its call matches the
        // next step of its stream that holds it: the played steps keep the order of the case, and the steps passed over are not played.
        const later = shape.selectedRun === true ? laterMatch(sent, isLog) : null;
        if (later === null) return refuse(`step ${index}: ${found}`);
        ({ index: played, binding } = later);
        if (isLog) {
          logPlayed = logCalls.indexOf(played);
          // A step whose events the batch matched in part stays open for the next batch.
          if (later.events && logEvent.step === logPlayed && logEvent.event < (steps[played].call[params]?.events ?? []).length) logPlayed -= 1; // default: a log call without events has no remaining event slots.
        } else cursor = played;
      }
      for (const [variable, value] of binding) bound.set(variable, value);
      if (isLog) logPlayed += 1;
      else {
        cursor += 2;
        skipLog();
      }
      return { reply: replayClock(steps[played + 1].reply), index: played };
    },
    /** Writes a notice that the test delivers while recording: its payload is written with its generated identifiers as page variables. */
    recordNotice(notice) {
      if (!recording) throw fail("recordNotice runs only while the case is recorded");
      recorded.push({ notice: { event: notice.event, payload: nameGenerated(notice.payload, `notice:${notice.event}`, "") } });
      holdable = recordedReplies.length;
    },
    /** Writes a change that the test makes while recording: the change is the one the test gives, so the case holds the state it sets. */
    recordChange(change) {
      if (!recording) throw fail("recordChange runs only while the case is recorded");
      recorded.push({ change: structuredClone(change) });
      holdable = recordedReplies.length;
    },
    /** Writes a registration of a listener that the page makes while recording: its listen step, as the case holds it at that position. */
    recordListen(listen) {
      if (!recording) throw fail("recordListen runs only while the case is recorded");
      recorded.push({ listen: structuredClone(listen) });
      holdable = recordedReplies.length;
    },
    /** Writes the close of the view that the test makes while recording. A close step has no member. */
    recordClose() {
      if (!recording) throw fail("recordClose runs only while the case is recorded");
      recorded.push({ close: {} });
      holdable = recordedReplies.length;
    },
    /** Returns the difference between the change step at the cursor and the change that the test makes, or null. */
    changeDiffers(change) {
      return difference(`step ${cursor}: change`, steps[cursor].change, change, new Map());
    },
    /** Returns the first difference between the notice step at the cursor and the notice that the test delivers, or null. */
    noticeDiffers(notice) {
      return difference(`step ${cursor}: notice`, steps[cursor].notice, notice, new Map());
    },
    /** Keeps the settlement of a held reply or registration of the step `index` of the case; `heldName` is the name of its call or event. */
    hold(index, heldName, settle) {
      held.push({ index, name: heldName, settle });
    },
    /**
     * Declares that the test holds the next reply of the call `key`, a call name or a name with its discriminator (`workspace:snapshot`).
     * A recording marks that reply held before the test starts the action that makes the call; a replay ignores the declaration.
     */
    holdNext(key) {
      if (recording) holding.push(key);
    },
    /**
     * Settles a held entry. Without `key` it is the oldest; a number is the index of the step of the case (the call step of a reply, the
     * listen step of a registration) that holds it, and a string is the name of the call or of the event, which settles the oldest
     * entry of that name. An entry that the key does not name is a failure.
     */
    release(key) {
      const position = key === undefined ? (held.length > 0 ? 0 : -1)
        : held.findIndex((entry) => (typeof key === "number" ? entry.index === key : entry.name === key));
      // A recording without a declaration marks the oldest recorded reply of the name as held (the declared replies are held by match).
      if (position < 0 && recording && typeof key !== "number") {
        // A release without a key holds a call of the test: a reply of the page start (shape.pageStartCalls) is never that call.
        const candidate = recordedReplies.slice(holdable).find((entry) => !entry.reply.held && (key === undefined ? !entry.pageStart : entry.name === key));
        if (candidate === undefined) throw fail(key === undefined ? "release found no reply to hold" : `release found no recorded reply of ${JSON.stringify(key)}`);
        candidate.reply.held = true;
        holdable = recordedReplies.length;
        return;
      }
      if (position < 0) throw fail(key === undefined ? "release found no held reply" : `release found no held reply of ${typeof key === "number" ? `step ${key}` : JSON.stringify(key)}`);
      const [entry] = held.splice(position, 1);
      entry.settle();
    },
    /** The failures kept so far, including those of page work that outlived the test that called finish. */
    failed() {
      return [...failures];
    },
    /** Throws when a failure was kept, when a step of the case was not played (of either stream) or when a held reply was not released. */
    finish() {
      // A recording writes the calls that the page makes after the steps of its start case, so the steps that it does not play are not a failure.
      if (recording) {
        if (failures.length > 0) throw new Error(failures.join("\n"));
        return;
      }
      const problems = [...failures];
      // A run that selects its tests (shape.selectedRun) plays only the steps of the tests it runs; the steps it played matched in order.
      if (shape.selectedRun === true) {
        if (held.length > 0) problems.push(`${name}: ${held.length} held replies were not released`);
        if (problems.length > 0) throw new Error(problems.join("\n"));
        return;
      }
      const left = steps.length - cursor;
      if (left > 0) problems.push(`${name}: ${left} steps of the case were not played, starting with ${JSON.stringify(steps[cursor])}`);
      const logLeft = logCalls.length - logPlayed;
      if (logLeft > 0) problems.push(`${name}: ${logLeft} log steps of the case were not played, starting with ${JSON.stringify(steps[logCalls[logPlayed]])}`);
      if (held.length > 0) problems.push(`${name}: ${held.length} held replies were not released`);
      if (problems.length > 0) throw new Error(problems.join("\n"));
    },
  };
}
