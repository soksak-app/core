//go:build linux

package linux

import (
	"os"
	"syscall"

	"github.com/soksak-app/core/packages/sok/go/tests/support/platform"
)

type linux struct{}

func init() { platform.Register(linux{}) }

// MakeUnreadable gives the file at path the mode 000.
func (linux) MakeUnreadable(path string) error { return os.Chmod(path, 0o000) }

// MakeReadable gives the file at path the mode 0600.
func (linux) MakeReadable(path string) error { return os.Chmod(path, 0o600) }

// DeniedRead is EACCES.
func (linux) DeniedRead() error { return syscall.EACCES }

// SokEnvironment is HOME, under which the sok finds its configuration directory and the folders of the agents.
func (linux) SokEnvironment(home string) ([]string, error) { return []string{"HOME=" + home}, nil }
