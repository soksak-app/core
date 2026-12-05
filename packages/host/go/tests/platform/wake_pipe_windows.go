package platform

import (
	"errors"
	"os"
)

// LibraryWakePipe fails: the wake of the native event ring on Windows is not a descriptor pipe, and its test support is the work
// of F1798-90-2-7.
func LibraryWakePipe() (int, *os.File, error) {
	return 0, nil, errors.New("the wake pipe of the native event ring is not implemented on windows")
}

// DescriptorOpen fails: Windows has no descriptor table of fcntl(2).
func DescriptorOpen(int) error {
	return errors.New("the descriptor check is not implemented on windows")
}
