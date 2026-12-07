// The folder grant end to end (docs/spec/sidecars.md#folder-grant). The grant probe fixture declares the global folder setting
// `grantprobe.folder` and a grant of it to its fixture sidecar, which lists the root of each request. On each host the check
// requires that:
// 1. a request that names the grant lists the granted folder, which lies outside the project of the window, and reports
//    the root `granted` with the names of its files;
// 2. a request without the grant reads the project of the window, and a path that leaves that project is refused by the sidecar
//    with the text `leaves the root` (docs/spec/sidecars.md#refusals), which the status keeps.
import assert from "node:assert/strict";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";

import { APPS, open } from "@soksak/window-check/app.mjs";
import { fresh } from "./fixture.mjs";

const PROBE = "grantprobe";
const LISTING = "grantprobe.listing";
const SETTING = "grantprobe.folder";

for (const app of Object.values(APPS)) {
  test(`${app.name}: a folder grant lists the granted folder outside the project and a request without it stays in the project`, { timeout: 300000 }, async (t) => {
    const s = await open(t, app);
    // The granted folder lies in the temporary folder, outside the project and outside the configuration folder.
    const granted = mkdtempSync(join(tmpdir(), "grant-probe-"));
    s.cleanup(() => rmSync(granted, { recursive: true, force: true }));
    writeFileSync(join(granted, "inside.txt"), "granted\n");

    s.step("prepare the fixture");
    await fresh(s, { settings: { [SETTING]: granted } });
    assert.ok((await s.get("core.plugins")).plugins.find((row) => row.id === PROBE)?.installed,
      `the fixture plugin ${PROBE} is not installed in the check configuration`);

    const card = (await s.get("core.grid")).cards.find((item) => item.pane !== null);
    const { tab } = await s.run("core.card.add-tab", { card: card.id, plugin: PROBE });
    s.cleanup(() => s.run("core.tab.close", { tab }));
    await s.until("core.surfaces", (list) => list.some((x) => x.surface === tab && x.exposes.includes(`status ${LISTING}`)),
      `probe surface ${tab} did not register`);

    s.step("list the granted folder through the grant");
    await s.run(`${PROBE}.list`, { grant: true, path: "." }, tab);
    await s.until(LISTING, (value) => value?.root === "granted" && value.names?.includes("inside.txt") === true,
      `the granted listing did not name inside.txt in ${granted}`, { surface: tab });

    s.step("list the project without the grant and refuse a path that leaves it");
    await s.run(`${PROBE}.list`, { grant: false, path: "." }, tab);
    await s.until(LISTING, (value) => value?.root === "project" && Array.isArray(value.names),
      "the request without the grant did not list the project", { surface: tab });
    // The refusal of the sidecar is the error of the request, which the workbench shows through its error display.
    s.expectError(/grantprobe: path "\.\.\/(\.\.\/)*" leaves the root/, "the check asks for a path that leaves the granted root");
    await s.run(`${PROBE}.list`, { grant: false, path: "../../../../../../../../" }, tab);
    await s.until(LISTING, (value) => typeof value?.error === "string" && value.error.includes("leaves the root"),
      "the request without the grant did not refuse the path that leaves the project", { surface: tab });
  });
}
