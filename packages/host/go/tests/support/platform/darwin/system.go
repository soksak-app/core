//go:build darwin

package darwin

import (
	"os"
	"syscall"
	"testing"

	"github.com/soksak-app/core/packages/host/go/tests/support/platform"
)

type system struct{}

func init() { platform.Register(system{}) }

// IsolateUserEnvironment does nothing: macOS keeps the PATH of the user in the startup files of the login shell, which a check
// writes in a home of its own.
func (system) IsolateUserEnvironment(testing.TB) {}

// UserPath is "": macOS holds no user variable Path apart from the login shell.
func (system) UserPath(testing.TB) string { return "" }

// MakeUnreadable gives the folder at path the mode 0.
func (system) MakeUnreadable(path string) error { return os.Chmod(path, 0) }

// MakeUnwritable gives the folder at path the mode 0500.
func (system) MakeUnwritable(path string) error { return os.Chmod(path, 0o500) }

// MakeAccessible gives the folder at path the mode 0700.
func (system) MakeAccessible(path string) error { return os.Chmod(path, 0o700) }

// DeniedReason is EACCES.
func (system) DeniedReason() error { return syscall.EACCES }
