// The start of each application of the run: the application that the run started shows one window, the main window, whose page
// becomes ready, as the status host.windows notifies and the endpoint method windows.list answers (docs/spec/endpoint.md). The run
// starts the applications; this check only reads them.
import assert from "node:assert/strict";
import test from "node:test";

import { APPS, open } from "@soksak/window-check/app.mjs";

for (const app of Object.values(APPS)) {
  test(`${app.name}: the started application lists its main window ready`, { timeout: 60000 }, async (t) => {
    const s = await open(t, app);
    await s.windows(1, "the started application did not show one window whose page became ready");
    const listed = await s.client.request("windows.list", {});
    assert.deepEqual(listed.map(({ window, ready }) => ({ window, ready })), [{ window: "main", ready: true }]);
  });
}
