// mainPageApps of the window-check module lists the applications that have a main page on the platform of the run. An
// application has a main page only when its environment.json names the runtime that serves the page, and on macOS every such
// application has one; a gpuikit window on Linux holds the composition window of the native library instead
// (docs/spec/hosts.md#gpuikit-host). The window checks of the main page and of modal web views iterate mainPageApps()
// (docs/operations/examples.md#window-checks), so a list that differs from the applications leaves a main page unchecked or checks
// a page that an application does not have.
import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import test from "node:test";

const ROOT = new URL("../../", import.meta.url);

test("mainPageApps lists the applications whose environment.json names a runtime and whose window holds a page on the platform", async () => {
  // Without SOKSAK_APP the session holds the default applications, so mainPageApps() is complete for them.
  delete process.env.SOKSAK_APP;
  const { APP_NAMES, APPS, mainPageApps } = await import("@soksak/window-check/app.mjs");
  const { mainPageApplications } = await import("@soksak/window-check/platform/platform.mjs");
  const environment = (name) => new URL(`apps/${name}/environment.json`, ROOT);
  const withRuntime = APP_NAMES.filter((name) => Object.hasOwn(APPS, name))
    .filter((name) => existsSync(environment(name)) && Object.hasOwn(JSON.parse(readFileSync(environment(name), "utf8")), "runtime"));
  assert.deepEqual(await mainPageApplications({ platform: "darwin" }), withRuntime);
  for (const platform of ["darwin", "linux", "win32"]) {
    const named = await mainPageApplications({ platform });
    assert.deepEqual(named.filter((name) => !withRuntime.includes(name)), [], `${platform}: an application without a runtime has a main page`);
  }
  const onPlatform = await mainPageApplications();
  assert.deepEqual((await mainPageApps()).map((app) => app.name), withRuntime.filter((name) => onPlatform.includes(name)));
});
