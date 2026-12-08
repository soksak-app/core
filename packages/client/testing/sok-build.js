// The command line sok of this repository for the tests that connect through `sok session` (docs/spec/cli.md#session): the Go
// sok, built once for the test process as a diagnostic build, so a check of the harness sends the diagnostic methods that the
// applications of the window checks send.
import { execFileSync } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const SOK_PACKAGE = fileURLToPath(new URL("../../sok/go/", import.meta.url));

// The build runs when this module loads, before any test of the importing file starts, so no check spends its time limit on the
// go build and the first start of sok (F1957). The build output is a folder of the temporary folder that the exit of the process
// removes; the build cache of Go makes a later build of the same source quick.
function build() {
  const folder = mkdtempSync(join(tmpdir(), "soksak-sok-"));
  process.on("exit", () => rmSync(folder, { recursive: true, force: true }));
  // go build -o writes the name that it gets, and Windows runs a file only by an extension of PATHEXT, so the name carries the suffix
  // of executables that Go names for the system: `.exe` on Windows and none on macOS and Linux.
  let program;
  try {
    program = join(folder, `sok${execFileSync("go", ["env", "GOEXE"], { encoding: "utf8" }).trim()}`);
    execFileSync("go", ["build", "-tags", "diagnostics", "-o", program, "./src/cmd/sok"], {
      cwd: SOK_PACKAGE,
      env: { ...process.env, CGO_ENABLED: "0" },
      stdio: ["ignore", "ignore", "pipe"],
      encoding: "utf8",
    });
  } catch (error) {
    throw new Error(`go build of sok failed: ${error.stderr || error.message}`);
  }
  // The first start of a new executable waits for the verification of the operating system, which takes longer than a check
  // with a short time limit has; the build starts it once, so the sok of a check starts as an executable that ran before.
  // The configuration folder of the start is the build folder, so the log of that start is written there and nowhere else.
  execFileSync(program, ["--help", "--config-dir", folder], { stdio: "ignore" });
  return program;
}

const built = build();

/** Returns the path of the sok built for this process. */
export function builtSok() {
  return built;
}
