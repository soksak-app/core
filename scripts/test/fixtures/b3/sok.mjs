#!/usr/bin/env node
// A fixture sok of the B3 run tests: it accepts the installation commands of a run and changes nothing. A session, through which
// the quit step of the run sends its request (docs/spec/cli.md#session), runs the built sok of B3_FIXTURE_SESSION_SOK.
import { spawn } from "node:child_process";

if (process.argv[2] === "session") {
  const sok = process.env.B3_FIXTURE_SESSION_SOK;
  if (!sok) throw new Error("B3_FIXTURE_SESSION_SOK names no sok for the session of the fixture");
  const child = spawn(sok, process.argv.slice(2), { stdio: "inherit" });
  // Ending the fixture ends the session that it relays, as the end of the input of sok does.
  for (const signal of ["SIGINT", "SIGTERM"]) process.on(signal, () => child.kill(signal));
  child.once("close", (code, signal) => {
    process.exitCode = code ?? (signal ? 1 : 0);
  });
} else {
  process.exitCode = 0;
}
