//go:build darwin

package platform

import (
	"errors"
	"os"
	"testing"
)

// WithFilePermissions runs action. The file permission bits bind each process of Darwin except one of uid 0, which passes
// them, and Darwin has no capability that a process of uid 0 can remove for an action; so a test that runs as uid 0 gets an
// error and action does not run.
func WithFilePermissions(action func()) error {
	if os.Geteuid() == 0 {
		return errors.New("a process of uid 0 passes the file permission bits on darwin")
	}
	action()
	return nil
}

// RunBoundByFilePermissions answers false, so the test t runs in this process, which the file permission bits bind unless it
// runs as uid 0; a process of uid 0 fails t, because Darwin has no capability that it can remove.
func RunBoundByFilePermissions(t *testing.T) bool {
	t.Helper()
	if os.Geteuid() == 0 {
		t.Fatal("a process of uid 0 passes the file permission bits on darwin")
	}
	return false
}
