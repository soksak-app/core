package support

// The fixtures of the setup checks (docs/spec/cli.md#agents-in-the-application): the program of the external commands that the
// setup operations run, and the user variables of the system, which the checks keep apart from the variables of the person.

import (
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"runtime"
	"strings"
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

// sokProgram is the sok of this module that SokProgram built for this test process, in a folder of its own.
var sokProgram struct {
	once   sync.Once
	folder string
	path   string
	err    error
}

// SokProgram builds the sok of this module once for this test process into a temporary folder and returns the path of the program.
// The build runs with the go command, the environment and the temporary folder of the test process at its start, before a check
// changes the home or the user variables, and RemoveFixtureProgram removes the folder. A failed build fails the test with the
// command, its folder, the output path, the build cache and the temporary folder of the build, and the whole output of go, so a
// failure that a concurrent build caused is told from one of the source. It fails the test on any error.
func SokProgram(t *testing.T) string {
	t.Helper()
	sokProgram.once.Do(func() {
		if goCommandErr != nil {
			sokProgram.err = goCommandErr
			return
		}
		system, err := sokplatform.Current()
		if err != nil {
			sokProgram.err = err
			return
		}
		folder, err := os.MkdirTemp(buildFolder, "sok-")
		if err != nil {
			sokProgram.err = err
			return
		}
		sokProgram.folder = folder
		path := filepath.Join(folder, system.ProgramFile("sok"))
		build := exec.Command(goCommand, "build", "-o", path, "github.com/soksak-app/core/packages/sok/go/src/cmd/sok")
		build.Env = buildEnvironment
		output, err := build.CombinedOutput()
		if err == nil {
			sokProgram.path = path
			return
		}
		if len(output) == 0 {
			output = []byte("(go wrote no output)")
		}
		directory, _ := os.Getwd() // silent: the folder only names where the build ran.
		environment := exec.Command(goCommand, "env", "GOCACHE", "GOTMPDIR")
		environment.Env = buildEnvironment
		cache, cacheErr := environment.CombinedOutput()
		if cacheErr != nil {
			cache = []byte(cacheErr.Error())
		}
		_, outputState := os.Stat(path)
		sokProgram.err = fmt.Errorf("go build sok: %w\ncommand: %s\nfolder: %s\noutput path: %s (%v)\ngo env GOCACHE GOTMPDIR: %s\ntemporary folder: %s\n%s",
			err, strings.Join(build.Args, " "), directory, path, outputState, strings.TrimSpace(string(cache)), buildFolder, output)
	})
	if sokProgram.err != nil {
		t.Fatal(sokProgram.err)
	}
	return sokProgram.path
}
