//go:build unix

// Package unix holds the tests of the Go language host library that hold only on macOS and Linux and need no window or display.
package unix

import (
	"fmt"
	"os"
	"testing"

	"github.com/soksak-app/core/packages/host/go/tests/support"
)

// TestMain runs the tests and removes the sidecar fixture program that a check built (tests/support/sidecars.go).
func TestMain(m *testing.M) {
	code := m.Run()
	if err := support.RemoveFixtureProgram(); err != nil {
		fmt.Println(err)
		code = 1
	}
	os.Exit(code)
}
