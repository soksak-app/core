// The account row writes the end of a login, until, in the local time zone as the design does, `2026. 12. 26. 04:24` before its word until: the shared
// cases docs/spec/cases/until-texts.json name an instant, a time zone and its text (docs/spec/plugins.md#accounts). Each case runs
// the process in its zone, so the row reads the zone as it reads the zone of the system.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { JSDOM } from "jsdom";
import { installExposure } from "../exposure.js";
import { accountList } from "../settings-account-list.js";

installExposure(JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")));
const { cases } = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/until-texts.json", import.meta.url), "utf8"));
const COMMANDS = ["core.accounts.add", "core.accounts.remove", "core.accounts.login", "core.accounts.login-cancel", "core.accounts.logout"];

test("an account row writes its until in the time zone of the system as the shared cases do", (t) => {
  const zone = process.env.TZ;
  const dom = new JSDOM("<body></body>");
  t.after(() => {
    dom.window.close();
    if (zone === undefined) delete process.env.TZ;
    else process.env.TZ = zone;
  });
  Object.assign(globalThis, { window: dom.window, document: dom.window.document });
  for (const item of cases) {
    process.env.TZ = item.zone;
    const { rows } = accountList({ plugin: "agents", kinds: [{ value: "claude", label: "Claude Code" }], commands: COMMANDS,
      accounts: [{ id: "work", kind: "claude", login: true, until: item.until, source: null, running: false, usage: [], error: null }],
      params: (account) => ({ plugin: "agents", id: account.id }), draft: { id: "", kind: null } });
    const captions = [...rows[0].querySelectorAll(".set-account__state .set-caption")].map((el) => el.textContent);
    assert.deepEqual(captions, [`${item.text}까지`], `${item.until} in ${item.zone}`);
  }
});
