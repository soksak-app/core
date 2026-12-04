//go:build !darwin && !linux

package platform

import (
	"fmt"
	"runtime"
	"testing"
)

// WithFilePermissions answers that file permission bits are not implemented on this operating system; action does not run.
func WithFilePermissions(func()) error {
	return fmt.Errorf("file permission bits are not implemented on %s", runtime.GOOS)
}

// RunBoundByFilePermissions fails the test t: file permission bits are not implemented on this operating system.
func RunBoundByFilePermissions(t *testing.T) bool {
	t.Helper()
	t.Fatalf("file permission bits are not implemented on %s", runtime.GOOS)
	return true
}
