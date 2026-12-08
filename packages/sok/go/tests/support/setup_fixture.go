package support

// The fixture programs of the shared cases: the program of the external commands that the setup operations run
// (docs/spec/cases/setup/fixture.go) and the replay executable (docs/spec/cases/log-contract/replay/engine.go).

import (
	"errors"
	"fmt"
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
// program extension of the system.
func SetupFixture(t testing.TB) string {
	t.Helper()
	program := ExecutablePath(filepath.Join(t.TempDir(), "fixture"))
	if err := BuildCaseProgram("setup", program); err != nil {
		t.Fatal(err)
	}
	return program
}

// BuildCaseProgram builds the fixture program of the folder cases of docs/spec/cases, such as setup or log-contract/replay, to the
// path program. The program is a module of its own outside the workspace of the repository, and the build cache keeps a repeated
// build short.
func BuildCaseProgram(cases, program string) error {
	// The source is found from this file: support, tests, go, sok, packages and the repository root.
	_, here, _, ok := runtime.Caller(0)
	if !ok {
		return errors.New("the source file of the support is unknown")
	}
	if goCommandErr != nil {
		return goCommandErr
	}
	build := exec.Command(goCommand, "build", "-o", program, ".")
	build.Dir = filepath.Join(filepath.Dir(here), "..", "..", "..", "..", "..", "docs", "spec", "cases", filepath.FromSlash(cases))
	build.Env = append(buildEnvironment, "GOWORK=off")
	if output, err := build.CombinedOutput(); err != nil {
		return fmt.Errorf("build the fixture program of %s: %w: %s", cases, err, output)
	}
	return nil
}
