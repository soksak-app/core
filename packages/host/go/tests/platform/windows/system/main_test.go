//go:build windows

// Package system_test holds the tests of the Go language host library that hold only on Windows.
package system_test

import (
	"fmt"
	"os"
	"runtime"
	"testing"

	testplatform "github.com/soksak-app/core/packages/host/go/tests/platform"
)

// An init function runs on the main thread, and the lock keeps the main goroutine there, so a child that runs a scenario runs the
// message loop of the main thread, which is the UI thread of the platform, as the host does.
func init() { runtime.LockOSThread() }

// TestMain makes the main thread the UI thread of the platform, as the start of the Windows host does, and runs the stall scenario
// that the environment names, as a child process does, or the tests.
func TestMain(m *testing.M) {
	testplatform.InstallMainThread()
	if scenario := os.Getenv(stallScenarioChild); scenario != "" {
		if err := runStallScenario(scenario); err != nil {
			fmt.Println(err)
			os.Exit(2)
		}
		os.Exit(0)
	}
	os.Exit(m.Run())
}
