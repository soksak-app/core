//go:build windows

package windows

// The named pipe of the local endpoint, the process entries of the process table of Windows and the wait for the end of a service
// process (docs/spec/endpoint.md#transport).
//
// The standard library has no named pipe listener, so the listener is the one of go-winio, which creates the first instance of the
// name with FILE_CREATE, the disposition that fails when the name exists, and every instance with PIPE_REJECT_REMOTE_CLIENTS.

import (
	"context"
	"errors"
	"fmt"
	"io"
	"net"
	"os"
	"os/exec"
	"syscall"
	"unsafe"

	"github.com/Microsoft/go-winio"
	"github.com/soksak-app/core/packages/host/go/src/platform"
	"github.com/soksak-app/core/packages/host/go/src/routine"
	"golang.org/x/sys/windows"
)

// pipeName is the name of the pipe of the endpoint of application in this process, `\\.\pipe\soksak-<application>-<pid>`.
func pipeName(application string) string {
	return fmt.Sprintf(`\\.\pipe\soksak-%s-%d`, application, os.Getpid())
}

// pipeBuffer is the size in bytes of the input and the output buffer of each pipe instance.
const pipeBuffer = 64 * 1024

// currentUserOnly is the security descriptor of the pipe in SDDL: a protected DACL whose one entry grants GENERIC_ALL to the user
// of the token of this process, so no inherited or default entry grants another user.
func currentUserOnly() (string, error) {
	user, err := windows.GetCurrentProcessToken().GetTokenUser()
	if err != nil {
		return "", fmt.Errorf("cannot read the user of the process: %w", err)
	}
	return fmt.Sprintf("D:P(A;;GA;;;%s)", user.User.Sid.String()), nil
}

// Listen creates the named pipe `\\.\pipe\soksak-<application>-<pid>` that only the current user can open. directory is not part
// of the address on Windows: a pipe name is not a path of the file system, and the pipe ends with this process, so no file
// remains for a next host to remove.
func (implementation) Listen(_ string, application string) (net.Listener, platform.Endpoint, error) {
	descriptor, err := currentUserOnly()
	if err != nil {
		return nil, platform.Endpoint{}, err
	}
	name := pipeName(application)
	listener, err := winio.ListenPipe(name, &winio.PipeConfig{
		SecurityDescriptor: descriptor,
		// A buffer of 0 bytes, the default of go-winio, ends each write only when the client reads it, so the bytes that the
		// host writes before it closes a connection would be discarded with the handle.
		InputBufferSize:  pipeBuffer,
		OutputBufferSize: pipeBuffer,
	})
	if err != nil {
		return nil, platform.Endpoint{}, fmt.Errorf("%s: %w", name, err)
	}
	return listener, platform.Endpoint{Transport: "pipe", Address: name}, nil
}

// ConnectService opens the named pipe of a persistent service at address. The open waits while every instance of the pipe serves
// another client (ERROR_PIPE_BUSY) and fails at once when the pipe does not exist.
func (implementation) ConnectService(address string) (net.Conn, error) {
	return winio.DialPipeContext(context.Background(), address)
}

// PeerProcess reads the process of the client of conn with GetNamedPipeClientProcessId, which the pipe file system records when
// the client opens the pipe (docs/spec/sidecars.md#process-identity).
func (implementation) PeerProcess(conn net.Conn) (int, error) {
	pipe, ok := conn.(interface{ Fd() uintptr })
	if !ok {
		return 0, fmt.Errorf("the endpoint connection is a %T, not a named pipe", conn)
	}
	var pid uint32
	if err := windows.GetNamedPipeClientProcessId(windows.Handle(pipe.Fd()), &pid); err != nil {
		return 0, fmt.Errorf("cannot read the peer process of the connection: %w", err)
	}
	return int(pid), nil
}

// unixEpoch is the time of the Unix epoch as a FILETIME, in units of 100 ns since 1601-01-01.
const unixEpoch = 116444736000000000

// ProcessEntry reads the parent and the start time of pid from the process table of the kernel, the list that
// NtQuerySystemInformation answers for SystemProcessInformation: InheritedFromUniqueProcessId is the parent and CreateTime the
// start. The list describes the process of every user without opening it, while OpenProcess refuses a process of another
// account to a process that is not elevated (docs/spec/sidecars.md#process-identity). A process that is not in the list is not
// found.
func (implementation) ProcessEntry(pid int) (platform.ProcessEntry, bool, error) {
	if pid <= 0 || pid > 0xFFFFFFFF {
		return platform.ProcessEntry{}, false, nil
	}
	table, err := processTable()
	if err != nil {
		return platform.ProcessEntry{}, false, err
	}
	for offset := 0; ; {
		entry := (*windows.SYSTEM_PROCESS_INFORMATION)(unsafe.Pointer(&table[offset]))
		if entry.UniqueProcessID == uintptr(pid) {
			return platform.ProcessEntry{
				Parent:  int(entry.InheritedFromUniqueProcessID),
				Started: (entry.CreateTime - unixEpoch) / 10000,
			}, true, nil
		}
		if entry.NextEntryOffset == 0 {
			return platform.ProcessEntry{}, false, nil
		}
		offset += int(entry.NextEntryOffset)
	}
}

// processTable reads the list of SystemProcessInformation. The list grows between two calls when processes start, so a buffer
// that the call answers as too small is made as large as the answered length and a quarter more, and the call is made again.
func processTable() ([]byte, error) {
	// The buffer of uint64 values aligns each entry of the list.
	length := uint32(256 << 10)
	for {
		buffer := make([]uint64, length/8)
		err := windows.NtQuerySystemInformation(windows.SystemProcessInformation, unsafe.Pointer(&buffer[0]), length, &length)
		if errors.Is(err, windows.STATUS_INFO_LENGTH_MISMATCH) {
			length += length / 4
			continue
		}
		if err != nil {
			return nil, fmt.Errorf("cannot read the process table: %w", err)
		}
		return unsafe.Slice((*byte)(unsafe.Pointer(&buffer[0])), len(buffer)*8), nil
	}
}

// WaitServiceProcessEnd waits for the handle of the service process pid, which the system signals when the process ends, or for
// stop, which sets an event of the same wait. A process that does not exist has ended; OpenProcess answers
// ERROR_INVALID_PARAMETER for it.
func (implementation) WaitServiceProcessEnd(pid int, stop <-chan struct{}) (ended bool, err error) {
	if pid <= 0 || pid > 0xFFFFFFFF {
		return true, nil
	}
	process, err := windows.OpenProcess(windows.SYNCHRONIZE, false, uint32(pid))
	if errors.Is(err, windows.ERROR_INVALID_PARAMETER) {
		return true, nil
	}
	if err != nil {
		return false, fmt.Errorf("cannot wait for service process %d: %w", pid, err)
	}
	defer closeWaitHandle(&err, pid, "process", process)
	wake, err := windows.CreateEvent(nil, 1, 0, nil)
	if err != nil {
		return false, fmt.Errorf("cannot wait for service process %d: stop event: %w", pid, err)
	}
	defer closeWaitHandle(&err, pid, "stop event", wake)
	// The event is set before it closes: the wait ends the stop goroutine and waits for it. A set that fails leaves the wait to
	// the end of the process, and the wait returns that failure with its answer.
	done, triggered := make(chan struct{}), make(chan error, 1)
	routine.Go("service-process-wait-stop", func() {
		select {
		case <-stop:
			triggered <- windows.SetEvent(wake)
		case <-done:
			triggered <- nil
		}
	})
	event, err := windows.WaitForMultipleObjects([]windows.Handle{process, wake}, false, windows.INFINITE)
	close(done)
	triggerErr := <-triggered
	switch {
	case err != nil:
		err = fmt.Errorf("cannot wait for service process %d: %w", pid, err)
	case event == windows.WAIT_OBJECT_0:
		ended = true
	case event != windows.WAIT_OBJECT_0+1:
		err = fmt.Errorf("cannot wait for service process %d: the wait answered %#x", pid, event)
	}
	if triggerErr != nil && err == nil {
		err = fmt.Errorf("cannot wake the wait for service process %d: %w", pid, triggerErr)
	}
	return ended, err
}

// NewSession makes command start without the console of the host and as the leader of a console process group of its own, so no
// console control event of the host or of its console is delivered to it.
func (implementation) NewSession(command *exec.Cmd) error {
	command.SysProcAttr = &syscall.SysProcAttr{CreationFlags: windows.CREATE_NEW_PROCESS_GROUP | windows.DETACHED_PROCESS}
	return nil
}

// ExitStatus writes the exit code of an ended process as `exit status <code>`: every process of Windows ends with an exit code,
// also one that TerminateProcess or TerminateJobObject ended, which sets the code that it names.
func (implementation) ExitStatus(state *os.ProcessState) (string, error) {
	if !state.Exited() {
		return "", fmt.Errorf("process %d has not ended", state.Pid())
	}
	return fmt.Sprintf("exit status %d", state.ExitCode()), nil
}

// closeWaitHandle closes a handle of the wait for pid and joins a failure to err.
func closeWaitHandle(err *error, pid int, name string, handle windows.Handle) {
	if closeErr := windows.CloseHandle(handle); closeErr != nil {
		*err = errors.Join(*err, fmt.Errorf("cannot wait for service process %d: close the %s: %w", pid, name, closeErr))
	}
}

// peekNamedPipe is PeekNamedPipe of kernel32, which x/sys/windows does not declare.
var peekNamedPipe = windows.NewLazySystemDLL("kernel32.dll").NewProc("PeekNamedPipe")

// ReadAvailable reads what the pipe of file holds now: PeekNamedPipe answers the number of bytes that the pipe holds without
// waiting, and a read of at most that number returns at once. A pipe that holds nothing or whose writers closed it is io.EOF.
func (implementation) ReadAvailable(file *os.File, buffer []byte) (int, error) {
	var available uint32
	if result, _, err := peekNamedPipe.Call(file.Fd(), 0, 0, 0, uintptr(unsafe.Pointer(&available)), 0); result == 0 {
		if errors.Is(err, windows.ERROR_BROKEN_PIPE) {
			return 0, io.EOF
		}
		return 0, fmt.Errorf("cannot read the pipe %s: %w", file.Name(), err)
	}
	if available == 0 || len(buffer) == 0 {
		return 0, io.EOF
	}
	return file.Read(buffer[:min(len(buffer), int(available))])
}
