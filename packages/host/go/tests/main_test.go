package host_test

import (
	"fmt"
	"os"
	"path/filepath"
	"runtime"
	"testing"

	testplatform "github.com/soksak-app/core/packages/host/go/tests/platform"
	"github.com/soksak-app/core/packages/host/go/tests/support"
	sokplatform "github.com/soksak-app/core/packages/sok/go/src/platform"
)

// An init function runs on the main thread, and the lock keeps the main goroutine there, so a child that runs the start of the
// host runs it on the main thread as the host does.
func init() { runtime.LockOSThread() }

// TestMain installs the test main-thread function for both functions, because the tests of this package run the darwin layer
// without a framework adapter and a call of a function that is not installed ends the process (main_thread.h).
func TestMain(m *testing.M) {
	// The test binary started with a process child role is a process of the process sidecar (process_identity_test.go), also when it
	// runs from the link of the sidecar.
	if role := os.Getenv(processChildRole); role != "" {
		os.Exit(runProcessChild(role))
	}
	// The test binary started from its link under the name of the process sidecar is that sidecar (process_identity_test.go). The
	// file of the program names it: the first argument of a process on Windows is the text of its command line, not that file.
	self, err := os.Executable()
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(2)
	}
	if system, err := sokplatform.Current(); err == nil && filepath.Base(self) == system.ProgramFile(processSidecarName) {
		os.Exit(runProcessSidecar())
	}
	// The test binary started with a run ledger is a run that records itself and crashes (crash_report_test.go).
	if runs := os.Getenv(crashRunVariable); runs != "" {
		os.Exit(runCrashingRun(runs))
	}
	testplatform.InstallMainThread()
	// The child that starts the host runs the main loop of the system on the main thread and its tests on other threads, as a host
	// runs its start (event_native_activity_test.go).
	if os.Getenv(activityObserversChild) != "" {
		code, err := testplatform.RunHostStart(m.Run)
		if err != nil {
			fmt.Fprintln(os.Stderr, err)
			os.Exit(1)
		}
		os.Exit(code)
	}
	// The child that runs the start of the host and then the termination signal runs the main loop of the system as well, because
	// the start opens the application (termination_test.go).
	if directory := os.Getenv(terminationStart); directory != "" {
		if _, err := testplatform.RunHostStart(func() int { quitAfterTheStart(directory); return 0 }); err != nil {
			fmt.Println(err)
			os.Exit(2)
		}
		return
	}
	if name := os.Getenv(printVariableRole); name != "" {
		printVariable(name)
		return
	}
	if directory := os.Getenv(agentVariablesStart); directory != "" {
		environmentAfterTheStart(directory)
		return
	}
	if scenario := os.Getenv(memoryPressureChild); scenario != "" {
		if err := runMemoryPressureChild(scenario); err != nil {
			fmt.Println(err)
			os.Exit(2)
		}
		os.Exit(0)
	}
	code := m.Run()
	// The sidecar fixture program that the tests built is removed with its folder.
	if err := support.RemoveFixtureProgram(); err != nil {
		fmt.Fprintln(os.Stderr, err)
		code = 1
	}
	os.Exit(code)
}
