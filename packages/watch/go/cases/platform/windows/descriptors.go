//go:build windows

package windows

import (
	"syscall"
	"unsafe"

	"github.com/soksak-app/core/packages/watch/go/cases/platform"
)

func init() { platform.Register(descriptors{}) }

var procGetProcessHandleCount = syscall.NewLazyDLL("kernel32.dll").NewProc("GetProcessHandleCount")

type descriptors struct{}

// Count counts the open handles of the process, of every kind, which the cases compare before and after a watch.
func (descriptors) Count() (int, error) {
	process, err := syscall.GetCurrentProcess()
	if err != nil {
		return 0, err
	}
	var count uint32
	if ok, _, err := procGetProcessHandleCount.Call(uintptr(process), uintptr(unsafe.Pointer(&count))); ok == 0 {
		return 0, err
	}
	return int(count), nil
}

// Limit changes nothing: Windows has no soft limit of open handles, so the case runs under the bound of the handle table of the
// process.
func (descriptors) Limit(uint64) (func() error, error) {
	return func() error { return nil }, nil
}
