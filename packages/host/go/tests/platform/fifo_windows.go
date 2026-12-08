package platform

import (
	"errors"
	"fmt"
	"os"
	"sync/atomic"

	"golang.org/x/sys/windows"
)

// fifoBuffer is the size in bytes of the output and the input buffer of the pipe of a FIFO.
const fifoBuffer = 4096

// nextFifo is the number of the last FIFO of this process, which makes the name of its pipe unique.
var nextFifo atomic.Uint64

// MakeFifo fails: Windows, a held platform, has no FIFO path.
func MakeFifo(string) error {
	return errors.New("a FIFO path is not supported on windows")
}

// Fifo is a FIFO of the checks: a reader that opens its path is held until the writer that OpenWriter gives closes it. Windows has
// no FIFO in a folder, so the FIFO is a named pipe whose one instance this process holds as its writer: a reader opens the path as
// a client, and its read ends with the end of the file when the writer closes the pipe (ERROR_BROKEN_PIPE, which the standard
// libraries of Go and Rust read as the end of the file).
type Fifo struct {
	path string
	pipe windows.Handle
}

// NewFifo makes the FIFO name: the named pipe `\.\pipe\soksak-test-<pid>-<number>-<name>` with one instance, which refuses the
// clients of other computers. A named pipe lives in the pipe file system and not in a folder, so dir names no part of the path.
func NewFifo(_ string, name string) (*Fifo, error) {
	path := fmt.Sprintf(`\.\pipe\soksak-test-%d-%d-%s`, os.Getpid(), nextFifo.Add(1), name)
	wide, err := windows.UTF16PtrFromString(path)
	if err != nil {
		return nil, fmt.Errorf("%s: %w", path, err)
	}
	pipe, err := windows.CreateNamedPipe(wide, windows.PIPE_ACCESS_OUTBOUND|windows.FILE_FLAG_FIRST_PIPE_INSTANCE,
		windows.PIPE_TYPE_BYTE|windows.PIPE_WAIT|windows.PIPE_REJECT_REMOTE_CLIENTS, 1, fifoBuffer, fifoBuffer, 0, nil)
	if err != nil {
		return nil, fmt.Errorf("%s: %w", path, err)
	}
	return &Fifo{path: path, pipe: pipe}, nil
}

// Path is the path that a reader opens.
func (f *Fifo) Path() string {
	return f.path
}

// OpenWriter opens the writer of the FIFO. The open returns once a reader opened the path: ConnectNamedPipe waits for the client,
// and a client that opened the pipe before the wait answers ERROR_PIPE_CONNECTED. A failed wait closes the pipe.
func (f *Fifo) OpenWriter() (*os.File, error) {
	if err := windows.ConnectNamedPipe(f.pipe, nil); err != nil && !errors.Is(err, windows.ERROR_PIPE_CONNECTED) {
		return nil, errors.Join(fmt.Errorf("%s: %w", f.path, err), windows.CloseHandle(f.pipe))
	}
	return os.NewFile(uintptr(f.pipe), f.path), nil
}

// ProcessAbsent fails: Windows, a held platform, has no signal check of a process.
func ProcessAbsent(int) error {
	return errors.New("the signal check of a process is not supported on windows")
}

// ProcessPresent fails: Windows, a held platform, has no signal check of a process.
func ProcessPresent(int) error {
	return errors.New("the signal check of a process is not supported on windows")
}

// SessionOf fails: Windows, a held platform, has no session of a process.
func SessionOf(int) (int, error) {
	return 0, errors.New("the session of a process is not supported on windows")
}

// KillProcess fails: Windows, a held platform, has no signal of a process for the checks.
func KillProcess(int) error {
	return errors.New("the end of a process is not supported on windows")
}
