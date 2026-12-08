//go:build unix

// Package unix holds the tests of the Go language host library that hold only on macOS and Linux and need no window or display.
package unix

import (
	"fmt"
	"os"
	"testing"

	"github.com/soksak-app/core/packages/host/go/tests/support"
)

// endedVariable makes the test binary end at once, the process of endedProcess (endpoint_socket_test.go).
const endedVariable = "SOKSAK_TEST_ENDED"

// TestMain ends at once in the process of endedProcess, and otherwise runs the tests and removes the sidecar fixture program that a
// check built (tests/support/sidecars.go).
func TestMain(m *testing.M) {
	if os.Getenv(endedVariable) != "" {
		os.Exit(0)
	}
	code := m.Run()
	if err := support.RemoveFixtureProgram(); err != nil {
		fmt.Println(err)
		code = 1
	}
	os.Exit(code)
}
