// Measures the memory of the main page process of a running application at start, after idle, and after reload.
//
// Reads the host.window state (pageProcess) of the window with the sok of the application bundle and runs host.window.reload, so a release build is also
// measured. The memory is the physical footprint of the process, which the process table reads from the kernel (docs/spec/verification.md#process-table). The idle interval is a time that waits for no event, so it is
// set by duration. For each step it prints {phase, elapsedMs, pageProcess, footprint} as one JSON line and makes no judgment. Reload
// opens the document in a new page process (docs/spec/native-host.md), so the last step also records whether the process of the start still exists
// (startProcessAlive). A window whose host.window reports pageProcess null has no main page, which is the window of the mygo host, and the
// measurement fails with "the mygo host has no main page" at its first step. A window that reports occluded true fails the measurement at the
// step that reads it, because a covered window measures another state (requireOcclusion of scripts/measure-app-usage.mjs).
// `make measure-page-memory` runs it.
//
//   node scripts/measure-page-memory.mjs --sok PATH --config-dir DIR [--idle-minutes N] [--reloads N]
import { execFileSync } from "node:child_process";
import { parseArgs } from "node:util";
import { setTimeout as sleep } from "node:timers/promises";
import { processes } from "../packages/window-check/platform/platform.mjs";
import { requireOcclusion } from "./measure-app-usage.mjs";

/**
 * Measures the steps in sequence. status() is the host.window state, reload() is one reload, footprint(pid) is the number of bytes, and wait(ms) is
 * the idle interval. alive(pid) tells whether that process still exists.
 */
export async function measure({ status, reload, footprint, alive, wait, idleMs, reloads, log, now = Date.now }) {
  const started = now();
  const record = async (phase, extra = () => ({})) => {
    const reading = await status();
    requireOcclusion(null, [reading]);
    const { pageProcess } = reading;
    // host.window reports pageProcess null for a window without a main page, which the mygo host draws in native UI.
    if (pageProcess === null) throw new Error("the mygo host has no main page");
    if (!Number.isInteger(pageProcess) || pageProcess <= 0) throw new Error(`${phase}: the window has no page process (${pageProcess})`);
    const entry = { phase, elapsedMs: now() - started, pageProcess, footprint: footprint(pageProcess), ...extra() };
    log(entry);
    return entry;
  };
  const start = await record("start");
  await wait(idleMs);
  await record("idle");
  for (let i = 0; i < reloads; i++) await reload();
  await record("reloads", () => ({ startProcessAlive: alive(start.pageProcess) }));
}

/** The physical footprint of the process pid, in bytes; a process that is not running or whose footprint is not given is an error. */
export function footprintOf(pid) {
  const bytes = processes({ footprintBytes: true }).find((row) => row.pid === pid)?.footprintBytes;
  if (bytes === undefined) throw new Error(`the footprint of pid ${pid} is not readable`);
  return bytes;
}

/** The command line options. */
export function parseOptions(args) {
  const { values } = parseArgs({
    args, strict: true,
    options: { sok: { type: "string" }, "config-dir": { type: "string" }, "idle-minutes": { type: "string", default: "60" }, reloads: { type: "string", default: "20" } },
  });
  const count = (name) => {
    const number = Number(values[name]);
    if (!Number.isInteger(number) || number < 0) throw new Error(`--${name} must be a non-negative integer`);
    return number;
  };
  if (!values.sok || !values["config-dir"]) throw new Error("required options: --sok PATH --config-dir DIR");
  return { idleMinutes: count("idle-minutes"), reloads: count("reloads"), sok: values.sok, configDir: values["config-dir"] };
}

if (import.meta.main) {
  const options = parseOptions(process.argv.slice(2));
  const sok = (...args) => execFileSync(options.sok, [...args, "--config-dir", options.configDir], { encoding: "utf8" });
  const [{ window }] = JSON.parse(sok("windows"));
  await measure({
    status: async () => ({ ...JSON.parse(sok("status", "host.window")), window }),
    reload: async () => { sok("host.window.reload"); },
    footprint: footprintOf,
    alive: (pid) => {
      try {
        process.kill(pid, 0);
        return true;
      } catch (error) {
        if (error.code === "ESRCH") return false;
        throw error;
      }
    },
    wait: (ms) => sleep(ms),
    idleMs: options.idleMinutes * 60_000,
    reloads: options.reloads,
    log: (entry) => console.log(JSON.stringify(entry)),
  });
}
