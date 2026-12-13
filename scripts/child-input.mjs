// Runs a child process to its end with a text on its standard input, which the child reads from a file and not from a socket.
// spawnSync of Node writes its `input` through a socket pair of 64 KiB, so a larger input needs a wakeup for each part. On macOS such a
// wakeup was lost: node waited in kevent and the child in its read, with both queues of the pair empty, until a person ended them
// (F2196). A file needs no wakeup.
import { spawnSync } from "node:child_process";
import { closeSync, openSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { temporaryFolder } from "./temporary-folder.mjs";

/** Calls `run` with the descriptor of a file that holds `input`, at its start, and returns its result. The file has no name while `run` runs. */
function withInput(input, run) {
  const folder = temporaryFolder("soksak-child-input-");
  try {
    const path = join(folder.path, "input");
    writeFileSync(path, input, { mode: 0o600 });
    const descriptor = openSync(path, "r");
    try {
      rmSync(path);
      return run(descriptor);
    } finally {
      closeSync(descriptor);
    }
  } finally {
    folder.remove();
  }
}

/** spawnSync of `command` with `input` on its standard input: the same result, with the output and the errors of the child in pipes. */
export function spawnWithInput(command, args, { input = "", ...options }) {
  return withInput(input, (descriptor) => spawnSync(command, args, { ...options, stdio: [descriptor, "pipe", "pipe"] }));
}

/**
 * execFileSync of `command` with `input` on its standard input: the output of the child, or the error of execFileSync. `errors` is what
 * happens to the error output of the child: "inherit", the default as in execFileSync, also writes it to the error output of this
 * process when the child ended, and "pipe" keeps it for the error alone.
 */
export function execWithInput(command, args, { input = "", errors = "inherit", ...options }) {
  return withInput(input, (descriptor) => {
    const result = spawnSync(command, args, { ...options, stdio: [descriptor, "pipe", "pipe"] });
    if (errors === "inherit" && result.stderr?.length > 0) process.stderr.write(result.stderr);
    if (result.error === undefined && result.status === 0) return result.stdout;
    const text = result.stderr?.length > 0 ? `\n${result.stderr}` : "";
    throw Object.assign(result.error ?? new Error(`Command failed: ${[command, ...args].join(" ")}${text}`), result);
  });
}
