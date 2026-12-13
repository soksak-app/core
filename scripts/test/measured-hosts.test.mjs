import assert from "node:assert/strict";
import test from "node:test";

import { measureHosts } from "../measured-hosts.mjs";

const targets = [{ host: "gpuikit", config: "/c/g" }, { host: "tauriv2", config: "/c/t" }];
const pidOf = (config) => ({ "/c/g": 11, "/c/t": 22 })[config];

test("an application that ends after its own measure counts no row and names its crash report", async () => {
  const running = new Set([11, 22]);
  const asked = [];
  const { measured, errors } = await measureHosts(targets, async ({ host }) => {
    if (host === "tauriv2") running.delete(11);
    return { rows: [{ key: host }], missing: {} };
  }, { pidOf, runs: (pid) => running.has(pid), now: () => 5, report: async (...args) => { asked.push(args); return "/reports/sok-gpuikit.ips"; } });
  assert.deepEqual(asked, [["gpuikit", 11, 5]]);
  assert.deepEqual(errors, { gpuikit: "the application (pid 11) ended during the run; crash report /reports/sok-gpuikit.ips" });
  assert.deepEqual(measured.gpuikit, { rows: [], missing: {}, failed: "application ended during the run" });
  assert.deepEqual(measured.tauriv2.rows, [{ key: "tauriv2" }]);
});

test("the end of the application replaces the error of the request that it broke, also without a crash report", async () => {
  const running = new Set([11, 22]);
  const { errors } = await measureHosts(targets, async ({ host }) => {
    if (host !== "gpuikit") return { rows: [], missing: {} };
    running.delete(11);
    throw new Error("sok status host.window ended (1)");
  }, { pidOf, runs: (pid) => running.has(pid), report: async () => null });
  assert.deepEqual(errors, { gpuikit: "the application (pid 11) ended during the run; the system wrote no crash report of it" });
});

test("an application that does not run at the start is not measured, and a failed measure keeps its error", async () => {
  const asked = [];
  const { errors } = await measureHosts(targets, async ({ host }) => { asked.push(host); throw new Error("no capture"); },
    { pidOf, runs: (pid) => pid === 22, report: async () => assert.fail("no application ended") });
  assert.deepEqual(asked, ["tauriv2"]);
  assert.deepEqual(errors, { gpuikit: "the application (pid 11) does not run", tauriv2: "no capture" });
});
