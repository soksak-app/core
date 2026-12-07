// The commands of the tools of macOS that the window checks run: each function returns the program and the arguments of one tool,
// `[program, args]`, and runs nothing. platform/platform.mjs selects this table for the platform `darwin` (systemCommand).

// The services that sample asks while it records and that a loaded machine answers late. For a binary without symbols, as
// /bin/sleep, CoreSymbolication looks for its dSYM with a Spotlight query to mds, which tccd attributes, and the run waits
// for the answer: in the window runs of 2026-11-11 the first reply of mds came 0.4 to 2 s after the query instead of 0.04 s,
// and a sample of one second did not reach "Sampling completed" within 5 s. Without them sample symbolicates every frame
// that it symbolicates with them, from the binaries and the shared cache, and the run ends one second after its start.
const LATE_SERVICES = ["com.apple.metadata.mds", "com.apple.coresymbolicationd"];

/** The sandbox profile of sample: everything else that sample does is allowed. */
const SAMPLE_PROFILE = `(version 1)(allow default)(deny mach-lookup (global-name ${LATE_SERVICES.map((name) => `"${name}"`).join(" ")}))`;

/** Runs `script` as the JavaScript of osascript with `input` as its one argument, in JSON. */
export function automationScript(script, input) {
  return ["osascript", ["-l", "JavaScript", "-e", script, JSON.stringify(input)]];
}

/** Samples the threads of process pid for seconds into file with sample, without the late services. */
export function threadSample(pid, seconds, file) {
  return ["/usr/bin/sandbox-exec", ["-p", SAMPLE_PROFILE, "/usr/bin/sample", String(pid), String(seconds), "-file", file]];
}

/** Prints the launchd domain of process pid, which lists its services, with launchctl. */
export function launchdServices(pid) {
  return ["/bin/launchctl", ["print", `pid/${pid}`]];
}
