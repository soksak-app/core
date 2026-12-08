// The account row writes the end of a login, until, and the resets of a usage line in the local time zone as the design writes an
// instant, `2026. 12. 26. 04:24`: the shared cases docs/spec/cases/account-times.json name an instant, a time zone and its text
// (docs/spec/plugins.md#accounts). Each case runs the process in its zone, so the row reads the zone as it reads the zone of the system.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { JSDOM } from "jsdom";
import { installExposure } from "../exposure.js";
import { accountList } from "../settings-account-list.js";

installExposure(JSON.parse(readFileSync(new URL("../exposure.json", import.meta.url), "utf8")));
const { cases } = JSON.parse(readFileSync(new URL("../../../docs/spec/cases/account-times.json", import.meta.url), "utf8"));
const COMMANDS = ["core.accounts.add", "core.accounts.remove", "core.accounts.login", "core.accounts.login-cancel", "core.accounts.logout"];

test("an account row writes its until and the resets of its usage in the time zone of the system as the shared cases do", (t) => {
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
      accounts: [{ id: "work", kind: "claude", login: true, until: item.instant, source: null, running: false, usage: [{ label: "5시간", used: 42, resets: item.instant }], error: null }],
      params: (account) => ({ plugin: "agents", id: account.id }), draft: { id: "", kind: null } });
    const captions = [...rows[0].querySelectorAll(".set-account__state .set-caption")].map((el) => el.textContent);
    assert.deepEqual(captions, [`${item.text}까지`, `5시간 42% · ${item.text} 초기화`], `${item.instant} in ${item.zone}`);
  }
});
