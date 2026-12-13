// Measures the hosts of one run one after another and gives no result of an application that ended during the run (#F2181). A host that
// is measured first and ends while a later host is measured has rows in a state that nobody can repeat, so its rows do not count either.
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { crashReportOf } from "./platform/platform.js";

/** The process of the application of the configuration folder `config`, which its endpoint.json names. */
export function endpointPid(config) {
  return JSON.parse(readFileSync(join(config, "endpoint.json"), "utf8")).pid;
}

/** Whether the process `pid` runs; a process that this user may not signal runs too. */
export function processRuns(pid) {
  try { process.kill(pid, 0); return true; } catch (error) { return error.code === "EPERM"; }
}

/**
 * Runs `measure` for each target {host, config} in order and returns {measured, errors}, both by host. The application of a target is the
 * process that its endpoint names when the run starts. A target whose measure fails, or whose application does not run at the start or
 * no longer runs after the last target, has an error and no rows; the error of an application that ended names its crash report.
 */
export async function measureHosts(targets, measure, { pidOf = endpointPid, runs = processRuns, report = crashReportOf, now = Date.now } = {}) {
  const since = now();
  const measured = {};
  const errors = {};
  const drop = (host, reason, text) => {
    errors[host] = text;
    measured[host] = { rows: [], missing: {}, failed: reason };
  };
  const started = [];
  for (const { host, config } of targets) {
    try {
      const pid = pidOf(config);
      if (runs(pid)) started.push({ host, pid });
      else drop(host, "application not running", `the application (pid ${pid}) does not run`);
    } catch (error) {
      drop(host, "application not running", `the endpoint names no application: ${error.message}`);
    }
  }
  for (const target of targets.filter(({ host }) => errors[host] === undefined)) {
    try {
      measured[target.host] = await measure(target);
    } catch (error) {
      drop(target.host, "host not measured", error.message);
    }
  }
  for (const { host, pid } of started.filter((each) => !runs(each.pid))) {
    let crash;
    try {
      const file = await report(host, pid, since);
      crash = file === null ? "the system wrote no crash report of it" : `crash report ${file}`;
    } catch (error) {
      crash = `its crash report is not known: ${error.message}`;
    }
    drop(host, "application ended during the run", `the application (pid ${pid}) ended during the run; ${crash}`);
  }
  return { measured, errors };
}
