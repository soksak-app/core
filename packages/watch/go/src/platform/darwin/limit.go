//go:build darwin

package darwin

import (
	"fmt"
	"syscall"

	"github.com/soksak-app/core/packages/watch/go/src/platform"
)

type implementation struct{}

func init() { platform.Register(implementation{}) }

// RaiseDescriptorLimit sets the soft limit of open descriptors to the hard limit, capped by kern.maxfilesperproc, which setrlimit
// refuses to exceed.
func (implementation) RaiseDescriptorLimit() error {
	var limit syscall.Rlimit
	if err := syscall.Getrlimit(syscall.RLIMIT_NOFILE, &limit); err != nil {
		return fmt.Errorf("read the descriptor limit: %w", err)
	}
	want := limit.Max
	perProcess, err := syscall.SysctlUint32("kern.maxfilesperproc")
	if err != nil {
		return fmt.Errorf("read kern.maxfilesperproc: %w", err)
	}
	want = min(want, uint64(perProcess))
	if limit.Cur >= want {
		return nil
	}
	limit.Cur = want
	if err := syscall.Setrlimit(syscall.RLIMIT_NOFILE, &limit); err != nil {
		return fmt.Errorf("raise the descriptor limit to %d: %w", want, err)
	}
	return nil
}
