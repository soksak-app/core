//go:build linux

package linux

import (
	"fmt"
	"syscall"

	"github.com/soksak-app/core/packages/watch/go/src/platform"
)

type implementation struct{}

func init() { platform.Register(implementation{}) }

// RaiseDescriptorLimit sets the soft limit of open descriptors to the hard limit.
func (implementation) RaiseDescriptorLimit() error {
	var limit syscall.Rlimit
	if err := syscall.Getrlimit(syscall.RLIMIT_NOFILE, &limit); err != nil {
		return fmt.Errorf("read the descriptor limit: %w", err)
	}
	want := limit.Max
	if limit.Cur >= want {
		return nil
	}
	limit.Cur = want
	if err := syscall.Setrlimit(syscall.RLIMIT_NOFILE, &limit); err != nil {
		return fmt.Errorf("raise the descriptor limit to %d: %w", want, err)
	}
	return nil
}
