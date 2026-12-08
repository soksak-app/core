package support

// The fixture program of the external commands that the setup operations run (docs/spec/cases/setup/fixture.go).

import (
	"os"
	"os/exec"
	"path/filepath"
	"runtime"
	"testing"
)

// The go command and the environment of the test process at its start, before a check changes PATH or the home: the build of
// SetupFixture runs with them, so it uses the build cache of the person.
var (
	goCommand, goCommandErr = exec.LookPath("go")
	buildEnvironment        = os.Environ()
)

// SetupFixture builds the setup fixture program into a temporary folder of the test and returns the path of the program, with the
// program extension of the system. The program is a module of its own outside the workspace of the repository, and the build cache
// keeps a repeated build short.
func SetupFixture(t testing.TB) string {
	t.Helper()
	// The source is found from this file: support, tests, go, sok, packages and the repository root.
	_, here, _, ok := runtime.Caller(0)
	if !ok {
		t.Fatal("the source file of the support is unknown")
	}
	source := filepath.Join(filepath.Dir(here), "..", "..", "..", "..", "..", "docs", "spec", "cases", "setup")
	program := ExecutablePath(filepath.Join(t.TempDir(), "fixture"))
	if goCommandErr != nil {
		t.Fatal(goCommandErr)
	}
	build := exec.Command(goCommand, "build", "-o", program, ".")
	build.Dir = source
	build.Env = append(buildEnvironment, "GOWORK=off")
	if output, err := build.CombinedOutput(); err != nil {
		t.Fatalf("build the setup fixture program: %v: %s", err, output)
	}
	return program
}
