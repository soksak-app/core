// The end of a process that is not a child of the caller, which the operating system reports to `sok process wait`
// (docs/spec/cli.md): the wait ends by the exit event of the process, never by reading the process table again.
import { spawn } from "node:child_process";

/**
 * Resolves when the process pid has ended, as `sok` at the path sok reports it. limitMs bounds a process that does not end, which
 * the caller fails with the returned error of the code ELIMIT; the bound is the only time limit of the wait, because a process that
 * never ends has no event, and at the bound the wait of sok is ended with SIGTERM. A failure of sok rejects with its error.
 */
export async function untilProcessEnd({ sok, pid, limitMs }) {
  if (!sok) throw new Error(`no sok to wait for the end of process ${pid}`);
  if (!Number.isInteger(pid) || pid <= 0) throw new Error(`process ${pid} is not a process ID`);
  if (typeof limitMs !== "number" || !Number.isFinite(limitMs) || limitMs <= 0) throw new Error(`the wait for process ${pid} needs a limit of more than 0 ms, not ${limitMs}`);
  const child = spawn(sok, ["process", "wait", String(pid)], { stdio: ["ignore", "pipe", "pipe"] });
  let stdout = "";
  let stderr = "";
  child.stdout.setEncoding("utf8");
  child.stderr.setEncoding("utf8");
  child.stdout.on("data", (chunk) => { stdout += chunk; });
  child.stderr.on("data", (chunk) => { stderr += chunk; });
  // A rejected wait returns only after sok has closed, so no process of the wait outlives it.
  const closed = new Promise((resolve) => child.once("close", resolve));
  let status;
  try {
    status = await new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        child.kill("SIGTERM");
        reject(Object.assign(new Error(`process ${pid} did not end in ${limitMs / 1000}s`), { code: "ELIMIT" }));
      }, limitMs);
      child.once("error", (error) => {
        clearTimeout(timer);
        reject(new Error(`cannot start ${sok}: ${error.message}`));
      });
      child.once("close", (code, signal) => {
        clearTimeout(timer);
        resolve({ code, signal });
      });
    });
  } catch (error) {
    // silent: a sok that failed to start never closes, so only a started sok is awaited.
    if (child.pid !== undefined) await closed;
    throw error;
  }
  if (status.code !== 0) {
    throw new Error(`sok process wait ${pid} failed with ${status.code ?? status.signal}: ${stderr.trim() || stdout.trim() || "no output"}`);
  }
  let result;
  try {
    result = JSON.parse(stdout);
  } catch (error) {
    throw new Error(`sok process wait ${pid} printed no JSON: ${JSON.stringify(stdout)} (${error.message})`);
  }
  if (result?.pid !== pid || result?.ended !== true) throw new Error(`sok process wait ${pid} printed ${stdout.trim()}`);
}
