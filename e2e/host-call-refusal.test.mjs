// The host refuses a host call from a plugin page (checklist F1227-5-3a and F1492). A view of the fixture plugin calls the host commands
// secret_get, secret_set and secret_delete
// directly; each host refuses it on its side with `host call secret_get is not served to plugins` (packages/host/tauriv2/src/bindings.rs
// and packages/host/go/src/documents.go), so the value of the keychain does not reach the page. The check runs on every application
// with the same expected text, because the host parity includes the errors (docs/spec/host-contract.md).
import assert from "node:assert/strict";
import test from "node:test";

import { APPS, open } from "@soksak/window-check/app.mjs";
import { fresh } from "./fixture.mjs";

const PROBE = "probehost";
// The declared status that the view sets after it registers its commands (e2e/fixtures/host-call-probe/probe/plugin.json).
const READY = "probehost.ready";
const COMMAND = "probehost.secret-get";
const REFUSAL = "host call secret_get is not served to plugins";
/** The applications of the Go hosts, which write the refusal of a view call as an error line; the Rust hosts answer it only. */
const GO_HOSTS = ["wailsv3", "mygo"];

for (const app of Object.values(APPS)) {
  test(`${app.name}: a plugin view that calls the host command secret_get is refused and receives no value`, { timeout: 300000 }, async (t) => {
    const s = await open(t, app);

    s.step("prepare the fixture");
    await fresh(s);

    const card = (await s.get("core.grid")).cards.find((item) => item.pane !== null);
    const { tab } = await s.run("core.card.add-tab", { card: card.id, plugin: PROBE });
    s.cleanup(() => s.run("core.tab.close", { tab }));
    await s.until("core.surfaces", (list) => list.some((x) => x.surface === tab), `probe surface ${tab} did not register`);
    await s.until(READY, (value) => value === true, "the probe view did not register its commands", { surface: tab });

    s.step("call the host command secret_get from the view");
    // The Go hosts write the refusal to the application log through the error display path.
    if (GO_HOSTS.includes(app.name)) s.expectError(/host view channel: host call secret_get is not served to plugins/, "the view of the probe calls a host command that is not served to plugins");
    const result = await s.run(COMMAND, { plugin: PROBE, key: "secret" }, tab);
    assert.equal(result.refused, REFUSAL, "the host did not refuse the call of secret_get from the plugin view");
    assert.equal(result.value, null, "the plugin view received a value of the keychain");
  });
}

// A view calls the keychain writes directly. The surface allowlist of each host refuses the name before the call runs, so the refusal
// text is the allowlist text of the name, the same on every host (checklist F1492, docs/spec/host-contract.md#contract-cases).
const KEYCHAIN_WRITES = [
  { command: "probehost.secret-set", name: "secret_set", params: { value: "probe" } },
  { command: "probehost.secret-delete", name: "secret_delete", params: {} },
];

for (const app of Object.values(APPS)) {
  for (const { command, name, params } of KEYCHAIN_WRITES) {
    test(`${app.name}: a plugin view that calls the host command ${name} is refused and writes no keychain item`, { timeout: 300000 }, async (t) => {
      const s = await open(t, app);

      s.step("prepare the fixture");
      await fresh(s);

      const card = (await s.get("core.grid")).cards.find((item) => item.pane !== null);
      const { tab } = await s.run("core.card.add-tab", { card: card.id, plugin: PROBE });
      s.cleanup(() => s.run("core.tab.close", { tab }));
      await s.until("core.surfaces", (list) => list.some((x) => x.surface === tab), `probe surface ${tab} did not register`);
      await s.until(READY, (value) => value === true, "the probe view did not register its commands", { surface: tab });

      s.step(`call the host command ${name} from the view`);
      // The Go hosts write the refusal to the application log through the error display path.
      if (GO_HOSTS.includes(app.name)) s.expectError(new RegExp(`host view channel: host call ${name} is not served to plugins`), "the view of the probe calls a host command that is not served to plugins");
      const result = await s.run(command, { plugin: PROBE, key: "secret", ...params }, tab);
      assert.equal(result.refused, `host call ${name} is not served to plugins`, `the host did not refuse the call of ${name} from the plugin view`);
      assert.equal(result.value, null, `the plugin view received a value from ${name}`);
    });
  }
}
