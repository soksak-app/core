//go:build windows

package platform

import "testing"

// WithFilePermissions runs action on the calling goroutine. The access list of a file binds every process of its user on
// Windows, a process of an administrator too, so the action needs no binding of its own.
func WithFilePermissions(action func()) error {
	action()
	return nil
}

// RunBoundByFilePermissions answers false: the test process is bound by the access lists of the files, as every process of its
// user on Windows is, so the test runs in it.
func RunBoundByFilePermissions(t *testing.T) bool {
	t.Helper()
	return false
}
