//go:build unix

// Package system_test holds the tests of the Go language host library that hold on macOS and Linux and run the layer of the system:
// the native event ring of the shared native library, which both systems build.
package system_test

import (
	"fmt"
	"os"
	"runtime"
	"testing"

	testplatform "github.com/soksak-app/core/packages/host/go/tests/platform"
	"github.com/soksak-app/core/packages/host/go/tests/support"
)

// An init function runs on the main thread, and the lock keeps the main goroutine there, as the main-thread protocol of the native
// library requires of its caller.
func init() { runtime.LockOSThread() }

// TestMain installs the main-thread functions of the native test interface, because the tests of this package run the layer of the
// system without a framework adapter, and runs the tests.
func TestMain(m *testing.M) {
	testplatform.InstallMainThread()
	code := m.Run()
	// The sidecar fixture program that a check built ends with the run (tests/support/sidecars.go).
	if err := support.RemoveFixtureProgram(); err != nil {
		fmt.Println(err)
		code = 1
	}
	os.Exit(code)
}
