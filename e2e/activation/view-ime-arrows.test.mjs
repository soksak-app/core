// Checks that the arrow keys after a composition of the macOS Korean input method in the text field of a view move the caret and
// type no text (F1997). The input method serves only the key window of the active application
// (docs/spec/exposure.md#virtual-key-window), so this check activates the application and selects the Korean input source; the
// text field of the view of the input probe reports its value, its keys, its preedit and its commits (probeinput.field).
// While the application is active the keyboard of a person reaches the field too, so the check holds the application active only
// for the keys of the sequence and compares every key that the field received with the keys that it sent, which the native library
// records as `native.record.info` of `input inject`: a run in which the field received another key, or lost its focus, is void
// (interfered), neither a pass nor a failure of the subject, and the failure says so.
import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import test from "node:test";
import { promisify } from "node:util";

import { APPS, keepCommonSettings, open, recordingSummary } from "@soksak/window-check/app.mjs";
import { currentEventOffsets, readEvents } from "@soksak/window-check/event-log.mjs";
import { fresh } from "../fixture.mjs";
import { fieldPoint, inputProbeTab } from "../input-probe.mjs";
import { activateApplication } from "./image-focus.mjs";

/**
 * The keys of the syllable 한 in the Korean 2-Set layout. The WebKit of every host reports each stage of this composition in a view
 * text field as an input of text without composition events (ㅎ, 하, 한), and the key that ends it commits 한 once more.
 */
const COMPOSITION = ["g", "k", "s"];
const ARROWS = ["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown"];
/** The DOM code of each key that the check sends. */
const CODES = { g: "KeyG", k: "KeyK", s: "KeyS", ArrowLeft: "ArrowLeft", ArrowRight: "ArrowRight", ArrowUp: "ArrowUp",
  ArrowDown: "ArrowDown" };
/** The characters that an arrow key types when its classic character code becomes text: U+001C to U+001F. */
const ARROW_CODES = /[\u001c-\u001f]/u;
const READS = ["native.record.info", "native.input.key_down", "native.window.first_responder", "native.app.activated",
  "native.app.deactivated"];
const run = promisify(execFile);

/** The prefix of the failure of a run that the keyboard or the pointer of a person interfered with. */
const VOID = "VOID (interfered, neither Red nor Green)";

/** The last key sequence of the field, 0 when it holds no key. */
const lastKey = (field) => field.keys.at(-1)?.sequence ?? 0;

/**
 * Why the keys that the field received after the key sequence `after` are not the keys `sent` in their order, or null: a key down or
 * a key up of another code, or more of them than were sent, came from outside the check.
 */
function interference(field, after, sent) {
  const keys = field.keys.filter((item) => item.sequence > after);
  for (const type of ["keydown", "keyup"]) {
    const codes = keys.filter((item) => item.type === type).map((item) => item.code);
    const foreign = codes.findIndex((code, index) => code !== CODES[sent[index]]);
    if (foreign !== -1) {
      return `the field received the ${type} ${JSON.stringify(codes[foreign])} as key ${foreign + 1}, which the check did not send `
        + `(sent ${JSON.stringify(sent)}, received ${JSON.stringify(codes)})`;
    }
  }
  return null;
}

/** Fails the run as void with `reason`, the field and the window. */
async function failVoid(s, reason, field) {
  throw new Error(`${VOID}: ${reason}; the field: ${JSON.stringify(field)}; the window: ${JSON.stringify(windowFacts(
    await s.get("host.window")))}; ${await s.foregroundChanges()}`);
}

const windowFacts = (window) => ({ active: window.active, key: window.key, responder: window.responder });

/**
 * Fails the run when the field received a key that the check did not send (void) or lost its focus: a loss of focus while the
 * window stayed the active key window with the field of `surface` as its responder is a failure of the subject; one in which the
 * application or the responder changed is void.
 */
async function checkField(s, surface, field, after, sent) {
  const reason = interference(field, after, sent);
  if (reason) await failVoid(s, reason, field);
  if (field.focused) return;
  const window = await s.get("host.window");
  if (window.active === true && window.key === true && window.responder?.surface === surface) {
    assert.fail(`the view text field lost its focus while the window kept it: ${JSON.stringify({ field, window: windowFacts(window) })}`);
  }
  await failVoid(s, "the view text field lost its focus and the window no longer holds it", field);
}

/** The bundle identifier of the frontmost application, which takes the front again when the sequence ends. */
async function frontmostBundle() {
  const { stdout: front } = await run("lsappinfo", ["front"]);
  const { stdout } = await run("lsappinfo", ["info", "-only", "bundleid", front.trim()]);
  const bundle = /"CFBundleIdentifier"="([^"]+)"/u.exec(stdout)?.[1];
  if (!bundle) throw new Error(`the frontmost application has no bundle identifier: ${stdout.trim()}`);
  return bundle;
}

/**
 * Returns the application to the background as it left it: LaunchServices activates the application that was frontmost before
 * (`open -b`), as a person chooses it, and the check waits until the window of the session is no longer active.
 */
async function returnToBackground(s, bundle) {
  if ((await s.get("host.window")).active !== true) return;
  await run("open", ["-b", bundle]);
  await s.until("host.window", (window) => window.active === false, `the application stayed active after ${bundle} was activated`);
}

/**
 * Gives the native keyboard of the really active key window to the view text field of the probe `surface`: the application is
 * activated as a person chooses it, the window moves away from the pointer, a move over the field makes the window key and a press
 * focuses the field. A loss of the activation on the way makes the run void.
 */
async function focusFieldActive(s, surface) {
  await activateApplication(s);
  await s.keepPointerOutside();
  const point = await fieldPoint(s, surface);
  await s.pointer(point.x, point.y, "move", { activate: true });
  await s.click(point.x, point.y);
  // Another application that takes the front, as a person chooses it, ends the activation of the check: the run is then void.
  const window = await s.until("host.window", (value) => value.active !== true
    || (value.key === true && value.responder?.surface === surface),
  "the view text field did not become the focused view of the active key window");
  if (window.active !== true) {
    await failVoid(s, "another application took the front before the view text field held the keyboard",
      await s.get("probeinput.field", surface));
  }
  await s.until("probeinput.field", (field) => field.focused, "the view text field did not report its focus", { surface });
}

/**
 * Sends `key` and waits until the field received its key up, or until a key that the check did not send or a loss of focus makes the
 * run void. The page handles the key down, the composition that it updates and any text that it types before its key up, so the
 * field that this returns holds the result of the key.
 */
async function pressChecked(s, surface, after, sent, key) {
  sent.push(key);
  await s.press(key);
  const field = await s.until("probeinput.field", (value) => !value.focused || interference(value, after, sent) !== null
    || value.keys.filter((item) => item.sequence > after && item.type === "keyup").length === sent.length,
  `the view text field did not receive the key up of ${key}`, { surface });
  await checkField(s, surface, field, after, sent);
  return field;
}

/** The keys that the native library sent in `events` (`input inject` records of kind key), as `{key, down, ...}`. */
const injectedKeys = (events) => events.filter((event) => event.event === "native.record.info" && event.fields?.where === "input inject")
  .map((event) => JSON.parse(event.fields.text)).filter((input) => input.kind === "key");

for (const app of Object.values(APPS)) {
  test(`${app.name}: arrow keys after a Korean composition in a view field type no control character`, { timeout: 90000 }, async (t) => {
    const s = await open(t, app);
    await fresh(s, { log: { lifecycle: "info", input: "debug" }, reads: READS });
    await keepCommonSettings(s);
    const { surface } = await inputProbeTab(s);
    await s.run("probeinput.clear", {}, surface);
    await s.until("probeinput.field", (field) => field.value === "" && field.keys.length === 0, "the view text field did not clear",
      { surface });
    // The application is active only from here to the end of the key sequence.
    const bundle = await frontmostBundle();
    s.cleanup(() => returnToBackground(s, bundle));
    await focusFieldActive(s, surface);
    // The selection answers once the text input context of the focused field holds the Korean input source.
    await s.selectInputSource("korean");
    const offsets = currentEventOffsets(s.app.configDir);
    const after = lastKey(await s.get("probeinput.field", surface));
    const sent = [];
    const recording = await s.record();
    for (const key of COMPOSITION) await pressChecked(s, surface, after, sent, key);
    for (const key of ARROWS) await pressChecked(s, surface, after, sent, key);
    const stopped = await recording.stop({ after: (await s.presented()).displayed + 100 });
    await returnToBackground(s, bundle);
    const field = await s.get("probeinput.field", surface);
    const reason = interference(field, after, sent);
    if (reason) await failVoid(s, reason, field);
    await s.flushLog();
    const injected = injectedKeys(readEvents(s.app.configDir, offsets).events);
    t.diagnostic(`${app.name}: the field after the arrows: ${JSON.stringify({ value: field.value, caret: field.caret,
      preedit: field.preedit, commits: field.commits, keys: field.keys.filter((item) => item.sequence > after)
        .map(({ type, key, code, composing }) => ({ type, key, code, composing })), injected })}; ${recordingSummary(stopped)}`);
    assert.deepEqual(injected.map(({ key, down }) => ({ key, down })), sent.flatMap((key) => [{ key, down: true }, { key, down: false }]),
      "the native library did not record exactly the keys that the check sent");
    for (const input of injected) {
      assert.equal(input.result, "delivered", `the key ${input.key} was not delivered: ${JSON.stringify(input)}`);
      assert.equal(input.keyWindow, true, `the key ${input.key} did not go to the key window: ${JSON.stringify(input)}`);
    }
    assert.doesNotMatch(field.value, ARROW_CODES, `the arrow keys typed a control character: ${JSON.stringify(field.value)}`);
    for (const commit of field.commits) {
      assert.doesNotMatch(commit.text, ARROW_CODES, `the field committed a control character: ${JSON.stringify(commit)}`);
    }
    assert.equal(field.value, "한", "the field does not hold the composed text alone");
    assert.equal(field.preedit, null, "the arrow keys did not end the composition");
    assert.equal(field.commits.at(-1)?.text, "한", "the field did not commit the composed syllable last");
  });
}
