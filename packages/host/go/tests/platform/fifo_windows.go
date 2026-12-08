package platform

import (
	"errors"
	"fmt"
	"os"
	"sync"
	"sync/atomic"
	"unsafe"

	"golang.org/x/sys/windows"
)

// fifoBuffer is the size in bytes of the output and the input buffer of the pipe of a FIFO.
const fifoBuffer = 4096

// nextFifo is the number of the last FIFO of this process, which makes the name of its pipe unique.
var nextFifo atomic.Uint64

// MakeFifo fails: Windows has no FIFO path in a folder; NewFifo makes the FIFO of a check.
func MakeFifo(string) error {
	return errors.New("a FIFO path is not supported on windows")
}

// Fifo is a FIFO of the checks: a reader that opens its path is held until the writer that OpenWriter gives closes it. Windows has
// no FIFO in a folder, so the FIFO is a named pipe whose one instance this process holds as its server: a reader or a writer opens
// the path as a client. A read ends with the end of the file when the server closes or disconnects the pipe (ERROR_BROKEN_PIPE,
// which the standard libraries of Go and Rust read as the end of the file). A client that opens the path while the instance serves
// another client answers ERROR_PIPE_BUSY and waits with WaitNamedPipe, as the open of a FIFO waits for its other end.
type Fifo struct {
	path string
	pipe windows.Handle
	// mu guards the state of the writer that Hold keeps, which changed signals.
	mu      sync.Mutex
	changed *sync.Cond
	// held is whether Hold started the writer; queued is the text that Write left for the next reader; listening is whether the
	// writer waits for a reader; closed is whether Close ran; served is closed when the writer has ended and closed the pipe.
	held      bool
	queued    []byte
	listening bool
	closed    bool
	served    chan struct{}
}

// NewFifo makes the FIFO name: the named pipe `\\.\pipe\soksak-test-<pid>-<number>-<name>` with one instance, which refuses the
// clients of other computers. A named pipe lives in the pipe file system and not in a folder, so dir names no part of the path.
func NewFifo(_ string, name string) (*Fifo, error) {
	path := fmt.Sprintf(`\\.\pipe\soksak-test-%d-%d-%s`, os.Getpid(), nextFifo.Add(1), name)
	wide, err := windows.UTF16PtrFromString(path)
	if err != nil {
		return nil, fmt.Errorf("%s: %w", path, err)
	}
	pipe, err := windows.CreateNamedPipe(wide, windows.PIPE_ACCESS_DUPLEX|windows.FILE_FLAG_FIRST_PIPE_INSTANCE,
		windows.PIPE_TYPE_BYTE|windows.PIPE_WAIT|windows.PIPE_REJECT_REMOTE_CLIENTS, 1, fifoBuffer, fifoBuffer, 0, nil)
	if err != nil {
		return nil, fmt.Errorf("%s: %w", path, err)
	}
	f := &Fifo{path: path, pipe: pipe, served: make(chan struct{})}
	f.changed = sync.NewCond(&f.mu)
	return f, nil
}

// Path is the path that a reader opens.
func (f *Fifo) Path() string {
	return f.path
}

// connect waits for a client of the pipe; a client that opened the pipe before the wait answers ERROR_PIPE_CONNECTED.
func (f *Fifo) connect() error {
	if err := windows.ConnectNamedPipe(f.pipe, nil); err != nil && !errors.Is(err, windows.ERROR_PIPE_CONNECTED) {
		return fmt.Errorf("%s: %w", f.path, err)
	}
	return nil
}

// OpenWriter opens the writer of the FIFO. The open returns once a reader opened the path. A failed wait closes the pipe.
func (f *Fifo) OpenWriter() (*os.File, error) {
	if err := f.connect(); err != nil {
		return nil, errors.Join(err, windows.CloseHandle(f.pipe))
	}
	return os.NewFile(uintptr(f.pipe), f.path), nil
}

// Hold starts a writer that the FIFO keeps until Close: from then on a reader waits for a line or for Close, and Write leaves its
// text for the next reader without waiting for one.
func (f *Fifo) Hold() error {
	f.mu.Lock()
	defer f.mu.Unlock()
	if f.held {
		return fmt.Errorf("%s: the FIFO is held", f.path)
	}
	f.held = true
	go f.serve()
	return nil
}

// serve is the writer that Hold starts: it serves one reader after another and writes the queued text to the reader that it
// serves. A reader that has closed answers the write with ERROR_NO_DATA, and the text goes to the next reader. It closes the pipe
// when Close ran.
func (f *Fifo) serve() {
	defer close(f.served)
	defer windows.CloseHandle(f.pipe)
	for {
		f.mu.Lock()
		if f.closed {
			f.mu.Unlock()
			return
		}
		f.listening = true
		f.mu.Unlock()
		err := f.connect()
		f.mu.Lock()
		f.listening = false
		if err != nil || f.closed {
			f.mu.Unlock()
			return
		}
		for {
			for len(f.queued) == 0 && !f.closed {
				f.changed.Wait()
			}
			if f.closed {
				f.mu.Unlock()
				return
			}
			text := f.queued
			f.queued = nil
			f.mu.Unlock()
			var written uint32
			err := windows.WriteFile(f.pipe, text, &written, nil)
			f.mu.Lock()
			if err != nil {
				// default: the reader has closed; the rest of the text waits for the next reader.
				f.queued = append(text[written:], f.queued...)
				break
			}
		}
		f.mu.Unlock()
		// default: a disconnect of a reader that has closed fails nothing that the next connection needs.
		_ = windows.DisconnectNamedPipe(f.pipe)
	}
}

// Write writes text to the readers of the FIFO. A FIFO that Hold holds takes the text at once; any other waits for a reader,
// writes the text, waits until the reader has read it and disconnects, as one writer that comes and goes.
func (f *Fifo) Write(text string) error {
	f.mu.Lock()
	if f.held {
		f.queued = append(f.queued, text...)
		f.changed.Broadcast()
		f.mu.Unlock()
		return nil
	}
	f.mu.Unlock()
	if err := f.connect(); err != nil {
		return err
	}
	var written uint32
	err := windows.WriteFile(f.pipe, []byte(text), &written, nil)
	if err == nil {
		err = windows.FlushFileBuffers(f.pipe)
	}
	return errors.Join(err, windows.DisconnectNamedPipe(f.pipe))
}

// ReadAll waits for a writer of the FIFO, reads until that writer closes and disconnects it.
func (f *Fifo) ReadAll() ([]byte, error) {
	if err := f.connect(); err != nil {
		return nil, err
	}
	var data []byte
	buffer := make([]byte, fifoBuffer)
	for {
		var read uint32
		err := windows.ReadFile(f.pipe, buffer, &read, nil)
		data = append(data, buffer[:read]...)
		if errors.Is(err, windows.ERROR_BROKEN_PIPE) {
			break
		}
		if err != nil {
			return data, errors.Join(fmt.Errorf("%s: %w", f.path, err), windows.DisconnectNamedPipe(f.pipe))
		}
	}
	return data, windows.DisconnectNamedPipe(f.pipe)
}

// Close ends the FIFO: the readers read the end of the file, and a later open of its path fails. A writer that Hold started and
// that waits for a reader is woken by an open of the path of its own.
func (f *Fifo) Close() error {
	f.mu.Lock()
	f.closed = true
	f.changed.Broadcast()
	held, listening := f.held, f.listening
	f.mu.Unlock()
	if !held {
		return windows.CloseHandle(f.pipe)
	}
	if listening {
		if wake, err := os.Open(f.path); err == nil {
			defer wake.Close()
		}
	}
	<-f.served
	return nil
}

// ProcessAbsent fails unless no process has the pid: no process opens under the pid, or the process of the pid has exited.
func ProcessAbsent(pid int) error {
	process, err := windows.OpenProcess(windows.SYNCHRONIZE, false, uint32(pid))
	if errors.Is(err, windows.ERROR_INVALID_PARAMETER) {
		return nil
	}
	if err != nil {
		return fmt.Errorf("open the process %d: %w", pid, err)
	}
	defer windows.CloseHandle(process)
	event, err := windows.WaitForSingleObject(process, 0)
	if err != nil {
		return fmt.Errorf("wait for the process %d: %w", pid, err)
	}
	if event != windows.WAIT_OBJECT_0 {
		return fmt.Errorf("the process %d runs", pid)
	}
	return nil
}

// ProcessPresent fails unless a process that has not exited has the pid.
func ProcessPresent(pid int) error {
	process, err := windows.OpenProcess(windows.SYNCHRONIZE, false, uint32(pid))
	if err != nil {
		return fmt.Errorf("open the process %d: %w", pid, err)
	}
	defer windows.CloseHandle(process)
	event, err := windows.WaitForSingleObject(process, 0)
	if err != nil {
		return fmt.Errorf("wait for the process %d: %w", pid, err)
	}
	if event != uint32(windows.WAIT_TIMEOUT) {
		return fmt.Errorf("the process %d has exited", pid)
	}
	return nil
}

var procGetConsoleProcessList = windows.NewLazySystemDLL("kernel32.dll").NewProc("GetConsoleProcessList")

// LeadsOwnSession tells whether the process pid runs in a session of its own: it is not one of the processes of the console of
// the test, which GetConsoleProcessList lists. A test without a console shares it with no process, so the call answers 0
// processes for it.
func LeadsOwnSession(pid int) (bool, error) {
	list := make([]uint32, 64)
	for {
		count, _, err := procGetConsoleProcessList.Call(uintptr(unsafe.Pointer(&list[0])), uintptr(len(list)))
		if count == 0 && !errors.Is(err, windows.ERROR_INVALID_HANDLE) {
			return false, fmt.Errorf("GetConsoleProcessList: %w", err)
		}
		if int(count) <= len(list) {
			for _, member := range list[:count] {
				if member == uint32(pid) {
					return false, nil
				}
			}
			return true, nil
		}
		list = make([]uint32, count)
	}
}

// KillProcess ends the process pid, which is not a child of the test, such as a process that a sidecar started; a process that
// does not exist or has exited needs no end.
func KillProcess(pid int) error {
	process, err := windows.OpenProcess(windows.PROCESS_TERMINATE|windows.SYNCHRONIZE, false, uint32(pid))
	if errors.Is(err, windows.ERROR_INVALID_PARAMETER) {
		return nil
	}
	if err != nil {
		return fmt.Errorf("end the process %d: %w", pid, err)
	}
	defer windows.CloseHandle(process)
	if err := windows.TerminateProcess(process, 1); err != nil {
		// An exited process answers ERROR_ACCESS_DENIED to TerminateProcess.
		if event, waitErr := windows.WaitForSingleObject(process, 0); waitErr == nil && event == windows.WAIT_OBJECT_0 {
			return nil
		}
		return fmt.Errorf("end the process %d: %w", pid, err)
	}
	return nil
}
