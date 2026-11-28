// The host refuses a host call from a plugin page (checklist F1227-5-3a). A view of the fixture plugin calls the host command secret_get
// directly; each host refuses it on its side with `host call secret_get is not served to plugins` (packages/host/tauriv2/src/bindings.rs
// and packages/host/go/src/documents.go), so the value of the keychain does not reach the page. The check runs on every application
// with the same expected text, because the host parity includes the errors (docs/spec/host-contract.md).
import assert from "node:assert/strict";
import test from "node:test";

import { APPS, open } from "@soksak/window-check/app.mjs";
import { fresh } from "./fixture.mjs";

const PROBE = "probehost";
const COMMAND = "probehost.secret-get";
const REFUSAL = "host call secret_get is not served to plugins";

for (const app of Object.values(APPS)) {
  test(`${app.name}: a plugin view that calls the host command secret_get is refused and receives no value`, { timeout: 300000 }, async (t) => {
    const s = await open(t, app);

    s.step("prepare the fixture");
    await fresh(s);

    const card = (await s.get("core.grid")).cards.find((item) => item.pane !== null);
    const { tab } = await s.run("core.card.add-tab", { card: card.id, plugin: PROBE });
    s.cleanup(() => s.run("core.tab.close", { tab }));
    await s.until("core.surfaces", (list) => list.some((x) => x.surface === tab), `probe surface ${tab} did not register`);

    s.step("call the host command secret_get from the view");
    const result = await s.run(COMMAND, { plugin: PROBE, key: "secret" }, tab);
    assert.equal(result.refused, REFUSAL, "the host did not refuse the call of secret_get from the plugin view");
    assert.equal(result.value, null, "the plugin view received a value of the keychain");
  });
}
