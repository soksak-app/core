// The errors of the settings tab are keyed by their settings place, with one text each, the same on every host (docs/spec/settings.md,
// the status field `errors`).
import assert from "node:assert/strict";
import test from "node:test";
import { appUpdateError, heldError } from "../settings-error-places.js";

test("a failed core update is the error of the place settings core app with the version and the error", () => {
  assert.deepEqual(appUpdateError({ state: "failed", version: "99.0.0", error: "application update 99.0.0: download failed" }),
    { key: "settings core app", text: "99.0.0 업데이트하지 못했습니다: application update 99.0.0: download failed" });
});

test("the held operation of a plugin is the error of the place settings plugin <id> with the error of the operation", () => {
  assert.deepEqual(heldError({ plugin: "tty", error: "plugin tty 0.2.0: waits" }), { key: "settings plugin tty", text: "plugin tty 0.2.0: waits" });
});
