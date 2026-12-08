package support

// The fixtures of the setup checks (docs/spec/cli.md#agents-in-the-application): the program of the external commands that the
// setup operations run, and the user variables of the system, which the checks keep apart from the variables of the person.

import (
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"runtime"
	"sync"
	"testing"

	"github.com/soksak-app/core/packages/host/go/tests/support/platform"
	_ "github.com/soksak-app/core/packages/host/go/tests/support/platform/darwin"
	_ "github.com/soksak-app/core/packages/host/go/tests/support/platform/linux"
	_ "github.com/soksak-app/core/packages/host/go/tests/support/platform/windows"
	sokplatform "github.com/soksak-app/core/packages/sok/go/src/platform"
)

// setupFixtureProgram is the setup fixture program that SetupFixtureProgram built for this test process, in a folder of its own.
var setupFixtureProgram struct {
	once   sync.Once
	folder string
	path   string
	err    error
}

// SetupFixtureProgram builds the fixture program of the external commands of the setup operations
// (docs/spec/cases/setup/fixture.go) once for this test process into a temporary folder and returns the path of the program.
// RemoveFixtureProgram removes the folder. It fails the test on any error.
func SetupFixtureProgram(t *testing.T) string {
	t.Helper()
	setupFixtureProgram.once.Do(func() {
		// The source is found from this file: support, tests, go, host, packages and the repository root.
		_, here, _, _ := runtime.Caller(0)
		source, err := filepath.Abs(filepath.Join(filepath.Dir(here), "..", "..", "..", "..", "..", "docs", "spec", "cases", "setup"))
		if err != nil {
			setupFixtureProgram.err = err
			return
		}
		system, err := sokplatform.Current()
		if err != nil {
			setupFixtureProgram.err = err
			return
		}
		if goCommandErr != nil {
			setupFixtureProgram.err = goCommandErr
			return
		}
		folder, err := os.MkdirTemp(buildFolder, "setup-fixture-")
		if err != nil {
			setupFixtureProgram.err = err
			return
		}
		setupFixtureProgram.folder = folder
		path := filepath.Join(folder, system.ProgramFile("fixture"))
		// The program is a module of its own outside the workspace of the repository.
		build := exec.Command(goCommand, "build", "-o", path, ".")
		build.Dir = source
		build.Env = append(buildEnvironment, "GOWORK=off")
		if output, err := build.CombinedOutput(); err != nil {
			setupFixtureProgram.err = fmt.Errorf("build the setup fixture program: %w: %s", err, output)
			return
		}
		setupFixtureProgram.path = path
	})
	if setupFixtureProgram.err != nil {
		t.Fatal(setupFixtureProgram.err)
	}
	return setupFixtureProgram.path
}

// system is the registered test support of the operating system; a test binary without one cannot run its checks.
func system() platform.System {
	current, err := platform.Current()
	if err != nil {
		panic(err)
	}
	return current
}

// IsolateUserEnvironment keeps the user variables of the system in a store of the test until the test ends
// (platform.System.IsolateUserEnvironment).
func IsolateUserEnvironment(t testing.TB) { system().IsolateUserEnvironment(t) }

// UserPath is the user variable Path that IsolateUserEnvironment keeps, or "" on a system without it.
func UserPath(t testing.TB) string { return system().UserPath(t) }
