//go:build !windows

package platform

import (
	"os"
	"syscall"

	"golang.org/x/sys/unix"
)

// LibraryWake makes the wake of a native event ring as the native library makes it: a pipe whose ends do not block and close on
// exec, and of which no file owns the read end. It returns the descriptor of the read end, the set of the wake, which writes one
// byte to the write end, and the release of the write end.
func LibraryWake() (wake int, set func() error, release func() error, err error) {
	ends := make([]int, 2)
	if err := syscall.Pipe(ends); err != nil {
		return 0, nil, nil, err
	}
	for _, end := range ends {
		if err := syscall.SetNonblock(end, true); err != nil {
			return 0, nil, nil, err
		}
		syscall.CloseOnExec(end)
	}
	writer := os.NewFile(uintptr(ends[1]), "native event wake writer")
	set = func() error {
		_, err := writer.Write([]byte{0})
		return err
	}
	return ends[0], set, writer.Close, nil
}

// WakeOpen returns nil when the wake names an open descriptor of the process, and the error of fcntl(2) otherwise.
func WakeOpen(wake int) error {
	_, err := unix.FcntlInt(uintptr(wake), unix.F_GETFD, 0)
	return err
}
