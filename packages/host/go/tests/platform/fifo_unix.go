//go:build !windows

package platform

import (
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"syscall"

	"golang.org/x/sys/unix"
)

// MakeFifo makes the FIFO path that only the owner reads and writes, for the checks that hold a fixture process until the
// check ends.
func MakeFifo(path string) error {
	return syscall.Mkfifo(path, 0o600)
}

// Fifo is a FIFO of the checks: a reader that opens its path is held until the writer that OpenWriter gives closes it.
type Fifo struct {
	path string
	// held is the writer that Hold opened, which the FIFO keeps until Close.
	held *os.File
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

// Hold opens a writer that the FIFO keeps until Close: from then on a reader waits for a line or for Close, and Write leaves its
// text in the FIFO without waiting for a reader. A read-write open does not wait for a reader.
func (f *Fifo) Hold() error {
	held, err := os.OpenFile(f.path, os.O_RDWR, 0)
	if err != nil {
		return err
	}
	f.held = held
	return nil
}

// Write writes text to the readers of the FIFO. A FIFO that Hold holds takes the text at once; any other opens a writer, which
// waits for a reader, writes the text and closes, as one writer that comes and goes.
func (f *Fifo) Write(text string) error {
	if f.held != nil {
		_, err := f.held.WriteString(text)
		return err
	}
	writer, err := f.OpenWriter()
	if err != nil {
		return err
	}
	_, err = writer.WriteString(text)
	return errors.Join(err, writer.Close())
}

// ReadAll opens a reader of the FIFO, which waits for a writer, and reads until that writer closes.
func (f *Fifo) ReadAll() ([]byte, error) {
	return os.ReadFile(f.path)
}

// Close closes the writer that Hold opened, which ends the reads of the readers.
func (f *Fifo) Close() error {
	if f.held == nil {
		return nil
	}
	return f.held.Close()
}

// ProcessAbsent fails unless no process has the pid.
func ProcessAbsent(pid int) error {
	if err := syscall.Kill(pid, 0); !errors.Is(err, syscall.ESRCH) {
		return fmt.Errorf("the signal check of the process answered %v", err)
	}
	return nil
}

// ProcessPresent fails unless a process has the pid.
func ProcessPresent(pid int) error {
	if err := syscall.Kill(pid, 0); err != nil {
		return fmt.Errorf("the signal check of the process answered %v", err)
	}
	return nil
}

// LeadsOwnSession tells whether the process pid leads a session of its own: its session is its process id (setsid).
func LeadsOwnSession(pid int) (bool, error) {
	session, err := unix.Getsid(pid)
	if err != nil {
		return false, err
	}
	return session == pid, nil
}

// KillProcess sends SIGKILL to the process pid, which is not a child of the test, such as a process that a sidecar started; a
// process that already ended (ESRCH) needs no signal.
func KillProcess(pid int) error {
	if err := syscall.Kill(pid, syscall.SIGKILL); err != nil && !errors.Is(err, syscall.ESRCH) {
		return fmt.Errorf("end the process %d: %w", pid, err)
	}
	return nil
}
