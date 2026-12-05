//go:build !windows

package platform

import (
	"os"
	"syscall"

	"golang.org/x/sys/unix"
)

// LibraryWakePipe makes a pipe as the native library makes the wake pipe of its event ring: both ends do not block and close on
// exec, and no file owns the read end, whose descriptor it returns with a file of the write end.
func LibraryWakePipe() (int, *os.File, error) {
	ends := make([]int, 2)
	if err := syscall.Pipe(ends); err != nil {
		return 0, nil, err
	}
	for _, end := range ends {
		if err := syscall.SetNonblock(end, true); err != nil {
			return 0, nil, err
		}
		syscall.CloseOnExec(end)
	}
	return ends[0], os.NewFile(uintptr(ends[1]), "native event wake writer"), nil
}

// DescriptorOpen returns nil when descriptor names an open file of the process, and the error of fcntl(2) otherwise.
func DescriptorOpen(descriptor int) error {
	_, err := unix.FcntlInt(uintptr(descriptor), unix.F_GETFD, 0)
	return err
}
