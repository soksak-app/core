//go:build !windows

package platform

import (
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"syscall"
)

// MakeFifo makes the FIFO path that only the owner reads and writes, for the checks that hold a fixture process until the
// check ends.
func MakeFifo(path string) error {
	return syscall.Mkfifo(path, 0o600)
}

// Fifo is a FIFO of the checks: a reader that opens its path is held until the writer that OpenWriter gives closes it.
type Fifo struct {
	path string
}

// NewFifo makes the FIFO name in dir, which only the owner reads and writes.
func NewFifo(dir, name string) (*Fifo, error) {
	path := filepath.Join(dir, name)
	if err := MakeFifo(path); err != nil {
		return nil, err
	}
	return &Fifo{path: path}, nil
}

// Path is the path that a reader opens.
func (f *Fifo) Path() string {
	return f.path
}

// OpenWriter opens the writer of the FIFO. The open returns once a reader opened the path.
func (f *Fifo) OpenWriter() (*os.File, error) {
	return os.OpenFile(f.path, os.O_WRONLY, 0)
}

// ProcessAbsent fails unless no process has the pid.
func ProcessAbsent(pid int) error {
	if err := syscall.Kill(pid, 0); !errors.Is(err, syscall.ESRCH) {
		return fmt.Errorf("the signal check of the process answered %v", err)
	}
	return nil
}
