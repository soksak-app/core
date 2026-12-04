//go:build darwin

package darwin

import (
	"os"
	"syscall"

	"github.com/soksak-app/core/packages/sok/go/tests/support/platform"
)

type darwin struct{}

func init() { platform.Register(darwin{}) }

// MakeUnreadable gives the file at path the mode 000.
func (darwin) MakeUnreadable(path string) error { return os.Chmod(path, 0o000) }

// MakeReadable gives the file at path the mode 0600.
func (darwin) MakeReadable(path string) error { return os.Chmod(path, 0o600) }

// DeniedRead is EACCES.
func (darwin) DeniedRead() error { return syscall.EACCES }
