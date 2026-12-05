//go:build darwin

package darwin

import (
	"os"
	"syscall"

	"github.com/soksak-app/core/packages/watch/go/tests/platform"
)

func init() { platform.Register(descriptors{}) }

type descriptors struct{}

// Count counts the entries of /dev/fd; the read holds one descriptor of its own, the same in every count.
func (descriptors) Count() (int, error) {
	entries, err := os.ReadDir("/dev/fd")
	if err != nil {
		return 0, err
	}
	return len(entries), nil
}

func (descriptors) Limit(soft uint64) (func() error, error) {
	var saved syscall.Rlimit
	if err := syscall.Getrlimit(syscall.RLIMIT_NOFILE, &saved); err != nil {
		return nil, err
	}
	lowered := saved
	lowered.Cur = soft
	if err := syscall.Setrlimit(syscall.RLIMIT_NOFILE, &lowered); err != nil {
		return nil, err
	}
	return func() error { return syscall.Setrlimit(syscall.RLIMIT_NOFILE, &saved) }, nil
}
