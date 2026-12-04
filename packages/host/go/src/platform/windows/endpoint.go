//go:build windows

package windows

// The named pipe of the local endpoint and the process entries of the process table of Windows (docs/spec/endpoint.md#transport).
//
// The standard library has no named pipe listener, so the listener is the one of go-winio, which creates the first instance of the
// name with FILE_CREATE, the disposition that fails when the name exists, and every instance with PIPE_REJECT_REMOTE_CLIENTS.

import (
	"errors"
	"fmt"
	"io"
	"net"
	"os"
	"unsafe"

	"github.com/Microsoft/go-winio"
	"github.com/soksak-app/core/packages/host/go/src/platform"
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

// ProcessEntry reads the parent of pid from a toolhelp snapshot of the processes (PROCESSENTRY32W.th32ParentProcessID) and its
// start time from the creation time of GetProcessTimes. A process that is not in the snapshot, or that ended before it was opened,
// is not found.
func (implementation) ProcessEntry(pid int) (platform.ProcessEntry, bool, error) {
	if pid <= 0 || pid > 0xFFFFFFFF {
		return platform.ProcessEntry{}, false, nil
	}
	parent, found, err := snapshotParent(uint32(pid))
	if err != nil || !found {
		return platform.ProcessEntry{}, false, err
	}
	process, err := windows.OpenProcess(windows.PROCESS_QUERY_LIMITED_INFORMATION, false, uint32(pid))
	if errors.Is(err, windows.ERROR_INVALID_PARAMETER) {
		// OpenProcess answers ERROR_INVALID_PARAMETER for a process number that no process has.
		return platform.ProcessEntry{}, false, nil
	}
	if err != nil {
		return platform.ProcessEntry{}, false, fmt.Errorf("cannot read process %d: %w", pid, err)
	}
	defer windows.CloseHandle(process)
	var creation, exit, kernel, user windows.Filetime
	if err := windows.GetProcessTimes(process, &creation, &exit, &kernel, &user); err != nil {
		return platform.ProcessEntry{}, false, fmt.Errorf("cannot read the times of process %d: %w", pid, err)
	}
	started := (int64(creation.HighDateTime)<<32 | int64(creation.LowDateTime) - unixEpoch) / 10000
	return platform.ProcessEntry{Parent: int(parent), Started: started}, true, nil
}

// snapshotParent finds pid in a toolhelp snapshot of the processes and answers its parent.
func snapshotParent(pid uint32) (uint32, bool, error) {
	snapshot, err := windows.CreateToolhelp32Snapshot(windows.TH32CS_SNAPPROCESS, 0)
	if err != nil {
		return 0, false, fmt.Errorf("cannot read the process table: %w", err)
	}
	defer windows.CloseHandle(snapshot)
	entry := windows.ProcessEntry32{Size: uint32(unsafe.Sizeof(windows.ProcessEntry32{}))}
	err = windows.Process32First(snapshot, &entry)
	for err == nil {
		if entry.ProcessID == pid {
			return entry.ParentProcessID, true, nil
		}
		err = windows.Process32Next(snapshot, &entry)
	}
	if errors.Is(err, windows.ERROR_NO_MORE_FILES) {
		return 0, false, nil
	}
	return 0, false, fmt.Errorf("cannot read the process table: %w", err)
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
