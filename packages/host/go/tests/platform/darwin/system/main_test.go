//go:build darwin

// Package system_test holds the tests of the Go language host library that hold only on macOS: they read the folders and volumes
// of the system, the answer of Darwin to a signal of a process group, and the main-thread functions, the main run loop, the native
// event ring and the stall watch of the darwin layer.
package system_test

import (
	"fmt"
	"os"
	"runtime"
	"testing"

	testplatform "github.com/soksak-app/core/packages/host/go/tests/platform"
	"github.com/soksak-app/core/packages/host/go/tests/support"
)

// An init function runs on the main thread, and the lock keeps the main goroutine there, so a child that runs the start of the
// host runs it on the main thread as the host does.
func init() { runtime.LockOSThread() }

// TestMain installs the test main-thread function for both functions, because the tests of this package run the darwin layer
// without a framework adapter and a call of a function that is not installed ends the process (main_thread.h).
func TestMain(m *testing.M) {
	// The test binary started with a run ledger is a run that records itself and crashes (crash_report_test.go).
	if runs := os.Getenv(crashRunVariable); runs != "" {
		os.Exit(runCrashingRun(runs))
	}
	testplatform.InstallMainThread()
	if scenario := os.Getenv(stallScenarioChild); scenario != "" {
		if err := runStallScenario(scenario); err != nil {
			fmt.Println(err)
			os.Exit(2)
		}
		os.Exit(0)
	}
	code := m.Run()
	// The sidecar fixture program that a check built ends with the run (tests/support/sidecars.go).
	if err := support.RemoveFixtureProgram(); err != nil {
		fmt.Println(err)
		code = 1
	}
	os.Exit(code)
}
