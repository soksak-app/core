//go:build linux

// Package system_test holds the tests of the Go language host library that hold only on Linux: they run the stall watch of the
// Linux layer over the default GLib main context, which is the main run loop of a Linux host.
package system_test

import (
	"fmt"
	"os"
	"runtime"
	"testing"

	testplatform "github.com/soksak-app/core/packages/host/go/tests/platform"
	"github.com/soksak-app/core/packages/host/go/tests/support"
)

// An init function runs on the main thread, and the lock keeps the main goroutine there, so a child that runs a scenario runs the
// default main context on the main thread as the host does.
func init() { runtime.LockOSThread() }

// TestMain starts the main-thread protocol of the native library with the test functions of the native test interface, because the
// tests of this package run the Linux layer without a framework adapter, and runs the stall scenario that the environment names, as
// a child process does, or the tests.
func TestMain(m *testing.M) {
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
